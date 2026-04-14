use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub nats: NatsConfig,
    pub keto: KetoConfig,
    pub rate_limiting: RateLimitConfig,
    pub observability: ObservabilityConfig,
    pub storage: StorageConfig,
    pub upload: UploadConfig,
    pub pactum: PactumConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub timeout_seconds: u64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 3002,
            timeout_seconds: 30,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub run_migrations: bool,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: "postgresql://artemis:password@localhost:5432/artemis".to_string(),
            max_connections: 20,
            min_connections: 5,
            run_migrations: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NatsConfig {
    pub url: Option<String>,
    pub stream_name: String,
    pub max_age_days: u64,
}

impl Default for NatsConfig {
    fn default() -> Self {
        Self {
            url: None,
            stream_name: "ARTEMIS_EVENTS".to_string(),
            max_age_days: 30,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KetoConfig {
    pub read_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub enabled: bool,
    pub global_limit: u32,
    pub per_user_limit: u32,
    pub per_ip_limit: u32,
    pub burst_size: u32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            global_limit: 10000,
            per_user_limit: 1000,
            per_ip_limit: 100,
            burst_size: 10,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ObservabilityConfig {
    pub logging: LoggingConfig,
    pub tracing: TracingConfig,
    pub metrics: MetricsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub format: String,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            format: "pretty".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracingConfig {
    pub enabled: bool,
    pub otlp_endpoint: String,
    pub sampling_ratio: f64,
}

impl Default for TracingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            otlp_endpoint: "http://localhost:4317".to_string(),
            sampling_ratio: 0.1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsConfig {
    pub enabled: bool,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub backend: String,
    pub signed_url_expiry_seconds: u64,
    pub s3: Option<S3Config>,
    pub azure: Option<AzureConfig>,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            backend: "s3".to_string(),
            signed_url_expiry_seconds: 3600,
            s3: Some(S3Config::default()),
            azure: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3Config {
    pub endpoint: Option<String>,
    pub region: String,
    pub bucket: String,
    pub access_key_id: Option<String>,
    pub secret_access_key: Option<String>,
}

impl Default for S3Config {
    fn default() -> Self {
        Self {
            endpoint: None,
            region: "us-east-1".to_string(),
            bucket: "artemis-artifacts".to_string(),
            access_key_id: None,
            secret_access_key: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureConfig {
    pub account_name: String,
    pub container_name: String,
    pub account_key: Option<String>,
    pub connection_string: Option<String>,
}

impl Default for AzureConfig {
    fn default() -> Self {
        Self {
            account_name: "artemisartifacts".to_string(),
            container_name: "artifacts".to_string(),
            account_key: None,
            connection_string: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadConfig {
    pub max_file_size: u64,
}

impl Default for UploadConfig {
    fn default() -> Self {
        Self {
            max_file_size: 5_368_709_120,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PactumConfig {
    pub graphql_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_config_default() {
        let config = ServerConfig::default();
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 3002);
        assert_eq!(config.timeout_seconds, 30);
    }

    #[test]
    fn test_database_config_default() {
        let config = DatabaseConfig::default();
        assert!(config.url.contains("artemis"));
        assert_eq!(
            config.url,
            "postgresql://artemis:password@localhost:5432/artemis"
        );
        assert_eq!(config.max_connections, 20);
        assert_eq!(config.min_connections, 5);
        assert!(config.run_migrations);
    }

    #[test]
    fn test_nats_config_default() {
        let config = NatsConfig::default();
        assert!(config.url.is_none());
        assert_eq!(config.stream_name, "ARTEMIS_EVENTS");
        assert_eq!(config.max_age_days, 30);
    }

    #[test]
    fn test_keto_config_default() {
        let config = KetoConfig::default();
        assert!(config.read_url.is_none());
    }

    #[test]
    fn test_rate_limit_config_default() {
        let config = RateLimitConfig::default();
        assert!(config.enabled);
        assert_eq!(config.global_limit, 10000);
        assert_eq!(config.per_user_limit, 1000);
        assert_eq!(config.per_ip_limit, 100);
        assert_eq!(config.burst_size, 10);
    }

    #[test]
    fn test_observability_config_default() {
        let config = ObservabilityConfig::default();
        assert_eq!(config.logging.level, "info");
        assert_eq!(config.logging.format, "pretty");
        assert!(!config.tracing.enabled);
        assert!(config.metrics.enabled);
    }

    #[test]
    fn test_storage_config_default() {
        let config = StorageConfig::default();
        assert_eq!(config.backend, "s3");
        assert_eq!(config.signed_url_expiry_seconds, 3600);
        assert!(config.s3.is_some());
        assert!(config.azure.is_none());
    }

    #[test]
    fn test_s3_config_default() {
        let config = S3Config::default();
        assert_eq!(config.region, "us-east-1");
        assert_eq!(config.bucket, "artemis-artifacts");
        assert!(config.endpoint.is_none());
        assert!(config.access_key_id.is_none());
        assert!(config.secret_access_key.is_none());
    }

    #[test]
    fn test_azure_config_default() {
        let config = AzureConfig::default();
        assert_eq!(config.account_name, "artemisartifacts");
        assert_eq!(config.container_name, "artifacts");
        assert!(config.account_key.is_none());
        assert!(config.connection_string.is_none());
    }

    #[test]
    fn test_upload_config_default() {
        let config = UploadConfig::default();
        assert_eq!(config.max_file_size, 5_368_709_120);
    }

    #[test]
    fn test_pactum_config_default() {
        let config = PactumConfig::default();
        assert!(config.graphql_url.is_none());
    }

    #[test]
    fn test_logging_config_default() {
        let config = LoggingConfig::default();
        assert_eq!(config.level, "info");
        assert_eq!(config.format, "pretty");
    }

    #[test]
    fn test_tracing_config_default() {
        let config = TracingConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.otlp_endpoint, "http://localhost:4317");
        assert!((config.sampling_ratio - 0.1).abs() < f64::EPSILON);
    }

    #[test]
    fn test_metrics_config_default() {
        let config = MetricsConfig::default();
        assert!(config.enabled);
    }

    #[test]
    fn test_config_serde_roundtrip() {
        let config = AppConfig {
            server: ServerConfig::default(),
            database: DatabaseConfig::default(),
            nats: NatsConfig::default(),
            keto: KetoConfig::default(),
            rate_limiting: RateLimitConfig::default(),
            observability: ObservabilityConfig::default(),
            storage: StorageConfig::default(),
            upload: UploadConfig::default(),
            pactum: PactumConfig::default(),
        };
        let json = serde_json::to_string(&config).unwrap();
        let deserialized: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.server.port, 3002);
        assert_eq!(deserialized.nats.stream_name, "ARTEMIS_EVENTS");
        assert_eq!(deserialized.storage.backend, "s3");
        assert_eq!(deserialized.upload.max_file_size, 5_368_709_120);
        assert!(deserialized.database.url.contains("artemis"));
    }

    #[test]
    fn test_config_serde_roundtrip_with_overrides() {
        let config = AppConfig {
            server: ServerConfig {
                host: "127.0.0.1".to_string(),
                port: 8080,
                timeout_seconds: 60,
            },
            database: DatabaseConfig {
                url: "postgresql://admin:secret@db.prod:5432/artemis_prod".to_string(),
                max_connections: 50,
                min_connections: 10,
                run_migrations: false,
            },
            nats: NatsConfig {
                url: Some("nats://nats.prod:4222".to_string()),
                stream_name: "ARTEMIS_PROD_EVENTS".to_string(),
                max_age_days: 90,
            },
            keto: KetoConfig {
                read_url: Some("http://keto:4466".to_string()),
            },
            rate_limiting: RateLimitConfig {
                enabled: false,
                global_limit: 50000,
                per_user_limit: 5000,
                per_ip_limit: 500,
                burst_size: 50,
            },
            observability: ObservabilityConfig {
                logging: LoggingConfig {
                    level: "debug".to_string(),
                    format: "json".to_string(),
                },
                tracing: TracingConfig {
                    enabled: true,
                    otlp_endpoint: "http://jaeger:4317".to_string(),
                    sampling_ratio: 1.0,
                },
                metrics: MetricsConfig { enabled: false },
            },
            storage: StorageConfig {
                backend: "azure".to_string(),
                signed_url_expiry_seconds: 7200,
                s3: None,
                azure: Some(AzureConfig {
                    account_name: "prodartifacts".to_string(),
                    container_name: "artifacts-prod".to_string(),
                    account_key: Some("secret-key".to_string()),
                    connection_string: None,
                }),
            },
            upload: UploadConfig {
                max_file_size: 10_737_418_240,
            },
            pactum: PactumConfig {
                graphql_url: Some("http://pactum:4000/graphql".to_string()),
            },
        };
        let json = serde_json::to_string(&config).unwrap();
        let deserialized: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.server.port, 8080);
        assert_eq!(deserialized.server.host, "127.0.0.1");
        assert_eq!(deserialized.nats.stream_name, "ARTEMIS_PROD_EVENTS");
        assert_eq!(
            deserialized.nats.url.as_deref(),
            Some("nats://nats.prod:4222")
        );
        assert!(!deserialized.rate_limiting.enabled);
        assert_eq!(deserialized.storage.backend, "azure");
        assert!(deserialized.storage.s3.is_none());
        assert!(deserialized.storage.azure.is_some());
        assert_eq!(deserialized.upload.max_file_size, 10_737_418_240);
        assert!(deserialized.pactum.graphql_url.is_some());
    }
}
