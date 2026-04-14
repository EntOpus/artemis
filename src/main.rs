use anyhow::Result;
use axum::{
    Router,
    http::StatusCode,
    middleware as axum_middleware,
    routing::{get, post},
};
use clap::{Parser, Subcommand};
use config::{Config, Environment, File};
use std::{net::SocketAddr, time::Duration};
use tokio::signal;
use tower_http::{
    cors::CorsLayer,
    timeout::TimeoutLayer,
    trace::{DefaultMakeSpan, TraceLayer},
};
use tracing::{error, info};

use artemis::AppState;
use artemis::config::AppConfig;
use artemis::db::DatabaseManager;
use artemis::db::repositories::RepositoryManager;
use artemis::events::EventPublisher;
use artemis::graphql::schema::{build_schema, graphql_handler, graphql_playground};
use artemis::handlers::{download, health, upload};
use artemis::keto::KetoClient;
use artemis::middleware::{auth, rate_limit};
use artemis::observability;
use artemis::pactum_client::PactumClient;
use artemis::storage::StorageClient;

#[derive(Parser)]
#[command(name = "artemis", about = "Artemis Software Artifact Distribution")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the API server
    Serve,
}

fn load_config() -> Result<AppConfig> {
    let config = Config::builder()
        .add_source(File::with_name("config/default").required(false))
        .add_source(File::with_name("config/local").required(false))
        .add_source(Environment::with_prefix("ARTEMIS").separator("__"))
        .set_default("server.host", "0.0.0.0")?
        .set_default("server.port", 3002)?
        .set_default("server.timeout_seconds", 30)?
        .set_default("database.max_connections", 20)?
        .set_default("database.min_connections", 5)?
        .set_default("database.run_migrations", true)?
        .set_default("nats.stream_name", "ARTEMIS_EVENTS")?
        .set_default("nats.max_age_days", 30_i64)?
        .set_default("rate_limiting.enabled", true)?
        .set_default("rate_limiting.global_limit", 10000)?
        .set_default("rate_limiting.per_user_limit", 1000)?
        .set_default("rate_limiting.per_ip_limit", 100)?
        .set_default("rate_limiting.burst_size", 10)?
        .set_default("observability.logging.level", "info")?
        .set_default("observability.logging.format", "pretty")?
        .set_default("observability.tracing.enabled", false)?
        .set_default(
            "observability.tracing.otlp_endpoint",
            "http://localhost:4317",
        )?
        .set_default("observability.tracing.sampling_ratio", 0.1)?
        .set_default("observability.metrics.enabled", true)?
        .set_default("storage.backend", "s3")?
        .set_default("storage.signed_url_expiry_seconds", 3600)?
        .set_default("upload.max_file_size", 5_368_709_120_i64)?
        .build()?;

    let app_config: AppConfig = config.try_deserialize()?;
    Ok(app_config)
}

async fn init_server(config: AppConfig) -> Result<AppState> {
    info!("Initializing Artemis API server");

    let db = DatabaseManager::new(
        &config.database.url,
        config.database.max_connections,
        config.database.min_connections,
    )
    .await?;

    if config.database.run_migrations {
        info!("Running database migrations");
        db.run_migrations().await?;
        info!("Database migrations completed");
    }

    let repos = RepositoryManager::new(db.pool().clone());
    let events = EventPublisher::new(
        config.nats.url.as_deref(),
        config.nats.stream_name.clone(),
        config.nats.max_age_days,
    )
    .await?;
    let keto = KetoClient::new(config.keto.read_url.clone());
    let storage = StorageClient::new(&config.storage).await;
    let pactum = PactumClient::new(&config.pactum);

    Ok(AppState {
        db,
        repos,
        config,
        events,
        keto,
        storage,
        pactum,
    })
}

fn create_router(state: AppState, prometheus_registry: prometheus::Registry) -> Router {
    let schema = build_schema(state.clone());
    let rate_limit_state = rate_limit::RateLimitState::new(&state.config.rate_limiting);
    let timeout_seconds = state.config.server.timeout_seconds;

    let health_routes = Router::new()
        .route("/health", get(health::health_check))
        .route("/ready", get(health::readiness_check))
        .route("/live", get(health::liveness_check))
        .with_state(state.clone());

    let graphql_routes = Router::new()
        .route("/graphql", get(graphql_playground).post(graphql_handler))
        .with_state(schema);

    let artifact_routes = Router::new()
        .route("/upload", post(upload::upload_handler))
        .route("/download/{artifact_id}", get(download::download_handler))
        .with_state(state);

    let metrics_routes = Router::new()
        .route("/metrics", get(metrics_handler))
        .with_state(prometheus_registry);

    health_routes
        .merge(graphql_routes)
        .merge(artifact_routes)
        .merge(metrics_routes)
        .layer(axum_middleware::from_fn_with_state(
            rate_limit_state,
            rate_limit::rate_limit_middleware,
        ))
        .layer(axum_middleware::from_fn(auth::extract_subject))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(timeout_seconds),
        ))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http().make_span_with(DefaultMakeSpan::default()))
}

async fn metrics_handler(
    axum::extract::State(registry): axum::extract::State<prometheus::Registry>,
) -> Result<String, StatusCode> {
    use prometheus::Encoder;
    let encoder = prometheus::TextEncoder::new();
    let metric_families = registry.gather();
    let mut buffer = Vec::new();
    encoder
        .encode(&metric_families, &mut buffer)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    String::from_utf8(buffer).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn run_server(config: AppConfig) -> Result<()> {
    let obs = observability::init(&config.observability)?;

    info!("Starting Artemis v{}", env!("CARGO_PKG_VERSION"));

    let state = match init_server(config).await {
        Ok(state) => state,
        Err(e) => {
            error!("Failed to initialize application: {}", e);
            std::process::exit(1);
        }
    };

    let addr = SocketAddr::new(state.config.server.host.parse()?, state.config.server.port);
    let app = create_router(state, obs.prometheus_registry.clone());

    info!("Server starting on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| {
            error!("Server error: {}", e);
            e
        })?;

    observability::shutdown(&obs);
    info!("Server shutdown complete");

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    info!("Shutdown signal received");
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    let cli = Cli::parse();
    let config = load_config()?;

    match cli.command {
        Commands::Serve => run_server(config).await,
    }
}
