# Artemis -- Software Artifact Distribution

Artemis is a backend service for distributing software artifacts (firmware binaries, installers, update packages) with enterprise-grade security, pluggable cloud storage, and comprehensive audit trails. It is built in Rust (2024 edition) as a single-crate binary and deployed as a statically linked executable from a `scratch` container image.

Artemis is part of a larger enterprise platform alongside Adeptus (technical documentation), Sparta (spare parts tracking), and Genesis (unit lifecycle and traceability). Each service operates independently with its own database and API, but they compose together behind a shared Dioxus frontend and a common Ory-based authentication infrastructure. Genesis references Artemis to resolve as-shipped software versions and available updates for individual units.

Artemis does **not** store personally identifiable information (PII). Identity is delegated entirely to the external Ory ecosystem; audit logs reference opaque subject identifiers, never names or contact details.

---

## Table of Contents

- [Architecture](#architecture)
- [Features](#features)
- [Domain Model](#domain-model)
- [Artifact Lifecycle](#artifact-lifecycle)
- [API Reference](#api-reference)
- [Database Schema](#database-schema)
- [Storage Backends](#storage-backends)
- [Authentication and Authorization](#authentication-and-authorization)
- [Configuration](#configuration)
- [Platform Integration](#platform-integration)
- [Project Structure](#project-structure)
- [Development](#development)
- [Deployment](#deployment)

---

## Architecture

Artemis is a single Rust crate compiled to one binary. The source tree uses a flat module layout under `src/` with sub-modules for database repositories, GraphQL resolvers, HTTP handlers, middleware, and storage backends.

### Data Flow

```
Client
  |
  |  HTTP (Bearer JWT)
  v
Ory Oathkeeper (API Gateway) -- validates JWT, extracts subject ID
  |
  |  X-Subject-Id header
  v
Axum Server (artemis)
  |
  +---> /health, /ready, /live       Health endpoints
  +---> /metrics                     Prometheus metrics
  +---> /upload                      Multipart artifact upload
  +---> /download/{artifact_id}      Signed URL redirect (302)
  +---> /graphql                     GraphQL API + playground
  |
  +--- Ory Keto            Fine-grained permission checks
  +--- Pactum              Consent/license gating
  +--- sqlx PostgreSQL     Metadata, audit logs, metrics
  +--- S3 / Azure Blob     Binary artifact storage
  +--- NATS JetStream      Platform event publishing
```

### Application State

All shared state is held in a single `AppState` struct passed to every handler:

```rust
pub struct AppState {
    pub db: DatabaseManager,
    pub repos: RepositoryManager,
    pub config: AppConfig,
    pub events: EventPublisher,
    pub keto: KetoClient,
    pub storage: StorageClient,
    pub pactum: PactumClient,
}
```

---

## Features

- **Artifact lifecycle management** -- Controlled progression through Early Access, Beta, Stable, and Deprecated stages with database-enforced transition validation.
- **Product organisation** -- Artifacts are grouped by product. Products have unique names and cascade-delete their artifacts.
- **Multipart upload** -- Direct file upload via `POST /upload` with multipart form data. File data is streamed, hashed (BLAKE3), stored in the configured cloud backend, and recorded in PostgreSQL in a single request.
- **Pluggable storage backends** -- S3-compatible storage (AWS S3, MinIO, LocalStack) and Azure Blob Storage implement a common `StorageBackend` trait. The active backend is selected via configuration.
- **Pre-signed download URLs** -- Time-limited signed URLs for secure, direct-from-storage downloads. The download endpoint returns a `302 Redirect` to the signed URL, avoiding binary data proxying.
- **Consent gating via Pactum** -- Artifacts with a `license_slug` require active consent from the Pactum service before download is permitted.
- **Fine-grained authorization via Ory Keto** -- Zanzibar-style relation tuple checks for upload, download, edit, manage, and create permissions on artifacts and products.
- **Comprehensive audit logging** -- Every mutation is logged with opaque subject ID, action, entity reference, and JSONB change details. No PII is stored.
- **Download and upload metrics** -- Per-artifact and per-product metrics with a materialised view (`metrics_summary`) for aggregate statistics. Database functions for download counts and top-downloaded artifact rankings.
- **Health monitoring** -- Three-tier health endpoint (`/health`) reporting database, NATS, and storage status. Separate `/ready` (database reachable) and `/live` (always healthy) probes for Kubernetes.
- **GraphQL API** -- Complete query and mutation API using async-graphql 7.2 with Axum integration, including an interactive playground at `GET /graphql`.
- **NATS JetStream event publishing** -- Platform events published on every significant action (uploads, downloads, lifecycle changes, deletions) to the `ARTEMIS_EVENTS` stream.
- **OpenTelemetry observability** -- Distributed tracing via OTLP (gRPC/Tonic), Prometheus metrics endpoint, structured logging via `tracing` and `tracing-subscriber` with JSON or pretty output.
- **BLAKE3 content integrity** -- File hashes computed on upload and stored alongside artifact metadata for verification.
- **API rate limiting** -- Powered by the `governor` crate with configurable global, per-user, and per-IP limits and burst allowance.
- **Graceful shutdown** -- Handles SIGTERM and Ctrl+C for clean connection draining.

---

## Domain Model

All domain types are defined in `src/models.rs` and `src/types.rs`.

### Core Entities

| Type | Description |
|------|-------------|
| `Product` | Groups artifacts. Fields: `id` (UUID), `name` (unique), `description`, `created_at`, `updated_at`. |
| `Artifact` | A versioned software artifact. Fields: `id`, `product_id`, `name`, `version`, `description`, `lifecycle`, `file_name`, `file_size`, `file_hash` (BLAKE3), `content_type`, `storage_bucket`, `storage_key`, `release_date`, `end_of_support_date`, `release_notes_url`, `metadata` (JSONB), `license_slug`, `created_by`, `created_at`, `updated_at`. Unique constraint on `(product_id, name, version)`. |
| `AuditLog` | Immutable record of an operation. Fields: `id`, `entity_type`, `entity_id`, `action`, `user_id` (opaque subject ID), `changes` (JSONB), `created_at`. |
| `MetricRecord` | Per-action tracking record. Fields: `id`, `artifact_id`, `product_id`, `user_id`, `action`, `file_size`, `timestamp`, `ip_address`, `user_agent`. |
| `SystemMetrics` | System-wide counters: `total_downloads`, `total_uploads`, `total_storage_bytes`, `active_artifacts`, `products_total`. |
| `ProductMetrics` | Per-product counters: `product_id`, `product_name`, `total_downloads`, `total_uploads`, `total_bytes_uploaded`, `unique_users`, `downloaded_artifacts`, `last_activity`. |

### Value Objects

| Type | Description |
|------|-------------|
| `ArtifactLifecycle` | Enum: `EarlyAccess`, `Beta`, `Stable`, `Deprecated`. Serialises as `snake_case`. |
| `AuditAction` | Enum: `ArtifactUploaded`, `ArtifactDownloaded`, `ArtifactDeleted`, `ArtifactUpdated`, `ArtifactLifecycleChanged`, `ProductCreated`, `ProductUpdated`, `ProductDeleted`. |
| `Pagination` | `limit` (default 50), `offset` (default 0). |
| `PaginatedResponse<T>` | `items`, `total_count`, `has_more`. |
| `ArtifactFilter` | Optional filters: `product_id`, `lifecycle`, `name_contains`, `version_contains`, `created_after`, `created_before`. |
| `SubjectContext` | Extracted from request headers: `subject_id` (from `X-Subject-Id`), `ip_address` (from `X-Forwarded-For`), `user_agent`. |
| `PlatformEvent` | NATS event envelope: `event_id`, `event_type`, `source`, `timestamp`, `subject_id`, `resource`, `metadata`, `access`. |

### Error Types

`ArtemisError` (in `src/error.rs`) is a comprehensive error enum with:

- **HTTP status mapping** via `status_code()` -- 400 (`ValidationError`, `InvalidLifecycleTransition`), 404 (`ProductNotFound`, `ArtifactNotFound`), 403 (`InsufficientPermissions`), 409 (`ProductAlreadyExists`, `ArtifactAlreadyExists`), 413 (`FileTooLarge`), 451 (`ConsentRequired`), 500 (`DatabaseError`, `StorageError`, `Internal`).
- **Retriable classification** via `is_retriable()` -- `DatabaseError`, `StorageError`.
- **Client/server classification** via `is_client_error()` and `is_server_error()`.
- Serialisable as tagged JSON (`#[serde(tag = "error_type")]`) for structured error responses.

---

## Artifact Lifecycle

Artifacts progress through four lifecycle stages. Transitions are validated by a PostgreSQL trigger (`validate_lifecycle_transition`) that rejects invalid state changes.

```
Early Access ---> Beta ---> Stable ---> Deprecated
      |                       |
      +-----> Stable ---------+
```

**Valid transitions:**

| From | Allowed transitions |
|------|-------------------|
| `early_access` | `beta`, `stable` |
| `beta` | `stable`, `deprecated` |
| `stable` | `deprecated` |
| `deprecated` | (none -- terminal state) |

Attempting an invalid transition (for example, `deprecated` to `beta`) raises a PostgreSQL exception and the update is rejected.

---

## API Reference

### REST Endpoints

| Method | Path | Auth | Description | Response |
|--------|------|------|-------------|----------|
| `GET` | `/health` | None | Detailed component health check | JSON: overall status, version, timestamp, per-component (database, NATS, storage) health |
| `GET` | `/ready` | None | Readiness probe | `200 OK` if database is accessible, `503 Service Unavailable` otherwise |
| `GET` | `/live` | None | Liveness probe | Always `200 OK` |
| `GET` | `/metrics` | None | Prometheus metrics | `text/plain` Prometheus exposition format |
| `POST` | `/upload` | `X-Subject-Id` required | Multipart artifact upload | JSON: `artifact_id`, `file_hash`, `file_size` |
| `GET` | `/download/{artifact_id}` | `X-Subject-Id` optional | Signed URL redirect | `302 Found` redirect to signed storage URL |
| `POST` | `/graphql` | `X-Subject-Id` for mutations | GraphQL API | JSON GraphQL response |
| `GET` | `/graphql` | None | GraphQL Playground | HTML interactive playground |

#### Health Response Example

```json
{
  "status": "healthy",
  "version": "0.1.0",
  "timestamp": "2025-01-15T10:30:00Z",
  "components": {
    "database": "healthy",
    "nats": "healthy",
    "storage": "healthy"
  }
}
```

#### Upload Request Example

```bash
curl -X POST http://localhost:3002/upload \
  -H "X-Subject-Id: user-abc123" \
  -F "file=@firmware-v2.1.bin" \
  -F "product_id=550e8400-e29b-41d4-a716-446655440000" \
  -F "name=firmware" \
  -F "version=2.1.0" \
  -F "lifecycle=early_access" \
  -F "description=Firmware update for Model X" \
  -F 'metadata={"board_rev": "C", "min_bootloader": "1.0"}'
```

### GraphQL API

#### Queries

| Query | Arguments | Returns | Description |
|-------|-----------|---------|-------------|
| `product` | `id: UUID` | `Product?` | Get a single product by ID |
| `productByName` | `name: String` | `Product?` | Get a single product by name |
| `products` | `pagination: PaginationInput?` | `ProductConnection` | List products with pagination |
| `artifact` | `id: UUID` | `Artifact?` | Get a single artifact by ID |
| `artifacts` | `filter: ArtifactFilterInput?`, `pagination: PaginationInput?` | `ArtifactConnection` | List artifacts with optional filtering and pagination |
| `artifactsByProduct` | `productId: UUID`, `pagination: PaginationInput?` | `ArtifactConnection` | List artifacts belonging to a specific product |
| `downloadUrl` | `artifactId: UUID` | `DownloadUrlResult` | Get a signed download URL (checks Pactum consent and Keto permissions) |
| `systemMetrics` | -- | `SystemMetrics` | Get system-wide metrics |
| `productMetrics` | `productId: UUID` | `ProductMetrics?` | Get metrics for a specific product |
| `topDownloadedArtifacts` | `limit: Int = 10` | `[ArtifactDownloadCount]` | Get the most downloaded artifacts |
| `auditLogs` | `entityType: String?`, `entityId: UUID?`, `pagination: PaginationInput?` | `AuditLogConnection` | Query audit logs (requires `artifact:*#manage` permission) |

#### Mutations

| Mutation | Input | Returns | Permission |
|----------|-------|---------|------------|
| `createProduct` | `CreateProductInput { name, description? }` | `Product` | `product:*#create` |
| `updateProduct` | `UpdateProductInput { id, name?, description? }` | `Product` | `product:{id}#edit` |
| `deleteProduct` | `id: UUID` | `Boolean` | `product:{id}#manage` |
| `updateArtifactLifecycle` | `UpdateArtifactLifecycleInput { id, lifecycle }` | `Artifact` | `artifact:{id}#edit` |
| `updateArtifactMetadata` | `UpdateArtifactMetadataInput { id, metadata }` | `Artifact` | `artifact:{id}#edit` |
| `updateArtifactDescription` | `UpdateArtifactDescriptionInput { id, description? }` | `Artifact` | `artifact:{id}#edit` |
| `setArtifactLicenseSlug` | `SetArtifactLicenseSlugInput { id, licenseSlug? }` | `Artifact` | `artifact:{id}#edit` |
| `deleteArtifact` | `id: UUID` | `Boolean` | `artifact:{id}#manage` |

All mutations publish a `PlatformEvent` to NATS and write an audit log entry.

#### Pagination and Filtering

```graphql
input PaginationInput {
  limit: Int = 50
  offset: Int = 0
}

input ArtifactFilterInput {
  productId: UUID
  lifecycle: String
  nameContains: String
  versionContains: String
  createdAfter: DateTime
  createdBefore: DateTime
}
```

---

## Database Schema

Artemis uses **PostgreSQL** with **sqlx 0.8** (runtime-tokio-rustls, compile-time query checking). The connection pool is configured with 5--20 connections, 30-second acquire timeout, and health checks before acquire.

### Migrations

Located in `migrations/`, applied in order by sqlx on startup when `database.run_migrations = true`.

| File | Description |
|------|-------------|
| `001_initial_setup.sql` | Initial database setup and extensions |
| `002_create_products.sql` | Products table with unique name constraint |
| `003_create_artifacts.sql` | Artifacts table with lifecycle check, composite indexes, `validate_lifecycle_transition` trigger |
| `004_create_audit_logs.sql` | Audit logs table with partial index on recent records |
| `005_create_metrics.sql` | Metrics table, `metrics_summary` materialised view, database functions |

#### Products

```sql
CREATE TABLE products (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name            VARCHAR(255) NOT NULL UNIQUE,
    description     TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

Auto-updates `updated_at` via trigger. Indexed on `name`.

#### Artifacts

```sql
CREATE TABLE artifacts (
    id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id           UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    name                 VARCHAR(255) NOT NULL,
    version              VARCHAR(100) NOT NULL,
    description          TEXT,
    lifecycle            VARCHAR(50) NOT NULL
                         CHECK (lifecycle IN ('early_access','beta','stable','deprecated')),
    file_name            VARCHAR(255) NOT NULL,
    file_size            BIGINT NOT NULL CHECK (file_size > 0),
    file_hash            VARCHAR(64) NOT NULL,   -- BLAKE3
    content_type         VARCHAR(100) NOT NULL,
    storage_bucket       VARCHAR(255) NOT NULL,
    storage_key          VARCHAR(500) NOT NULL UNIQUE,
    release_date         TIMESTAMPTZ NOT NULL,
    end_of_support_date  TIMESTAMPTZ,
    release_notes_url    TEXT,
    metadata             JSONB DEFAULT '{}',
    license_slug         VARCHAR(255),
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by           VARCHAR(255) NOT NULL,

    UNIQUE(product_id, name, version)
);
```

Indexed on: `product_id`, `lifecycle`, `name`, `version`, `created_at`, `release_date`, `file_hash`, `storage_key`, `created_by`. GIN index on `metadata` JSONB. Composite indexes on `(product_id, lifecycle)`, `(product_id, name)`, `(lifecycle, created_at DESC)`.

Includes a `validate_lifecycle_transition` trigger that enforces the lifecycle state machine described above.

#### Audit Logs

```sql
CREATE TABLE audit_logs (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    entity_type     VARCHAR(100) NOT NULL,
    entity_id       UUID NOT NULL,
    action          VARCHAR(100) NOT NULL,
    user_id         VARCHAR(255) NOT NULL,
    changes         JSONB,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

Indexed on `(entity_type, entity_id)`, `(user_id, created_at DESC)`, `(action, created_at DESC)`. Partial index on `created_at DESC` for records within the last 30 days.

#### Metrics

```sql
CREATE TABLE metrics (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    artifact_id     UUID REFERENCES artifacts(id) ON DELETE CASCADE,
    product_id      UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    user_id         VARCHAR(255) NOT NULL,
    action          VARCHAR(50) NOT NULL CHECK (action IN ('download', 'upload')),
    file_size       BIGINT,
    timestamp       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    ip_address      INET,
    user_agent      TEXT
);
```

**Materialised view** `metrics_summary` aggregates per-product download counts, upload counts, total bytes, unique users, and last activity. Refreshed via `refresh_metrics_summary()`.

**Database functions:**
- `get_artifact_download_count(artifact_uuid UUID)` -- Returns download count for a specific artifact.
- `get_top_downloaded_artifacts(result_limit INTEGER DEFAULT 10)` -- Returns the most downloaded artifacts with counts.
- `cleanup_old_metrics(retention_days INTEGER DEFAULT 730)` -- Deletes metrics older than the retention period.

---

## Storage Backends

### StorageClient

`StorageClient` (in `src/storage/mod.rs`) wraps a single active `StorageBackend` implementation selected at startup based on the `storage.backend` configuration key. If the configured backend fails to initialise, the service starts in degraded mode (storage operations return errors).

The `StorageBackend` trait defines:

```rust
pub trait StorageBackend: Send + Sync {
    async fn upload(&self, key: &str, data: Vec<u8>, content_type: &str) -> ArtemisResult<()>;
    async fn download(&self, key: &str) -> ArtemisResult<Vec<u8>>;
    async fn delete(&self, key: &str) -> ArtemisResult<()>;
    async fn generate_signed_url(&self, key: &str, expiry: Duration) -> ArtemisResult<String>;
    async fn health_check(&self) -> bool;
}
```

### S3-Compatible Storage

`S3Backend` (in `src/storage/s3.rs`) supports AWS S3 and any S3-compatible object store (MinIO, LocalStack, etc.).

- Configured via `storage.s3.*` keys: `endpoint` (optional, for S3-compatible), `region`, `bucket`, `access_key_id`, `secret_access_key`.
- Pre-signed URL generation for downloads with configurable expiry.
- Storage keys follow the pattern `artifacts/{product_id}/{name}/{version}/{file_name}`.

### Azure Blob Storage

`AzureBackend` (in `src/storage/azure.rs`) supports Azure Blob Storage.

- Configured via `storage.azure.*` keys: `account_name`, `container_name`, `account_key`, `connection_string`.
- Pre-signed URL generation for downloads with configurable expiry.

### Signed URL Expiry

The `signed_url_expiry_seconds` configuration (default: 3600 seconds / 1 hour) controls how long generated download URLs remain valid. This applies uniformly to both S3 and Azure backends.

---

## Authentication and Authorization

Authentication and authorisation operate in three layers. Artemis does **not** validate JWTs or manage identity directly.

### Layer 1: Ory Oathkeeper (Edge Authentication)

[Ory Oathkeeper](https://www.ory.sh/oathkeeper/) sits in front of Artemis as a zero-trust API gateway. It validates JWTs, extracts the subject identifier, and forwards it to Artemis via the `X-Subject-Id` HTTP header.

Artemis extracts identity information from request headers in the `extract_subject` middleware:

| Header | Extracted as | Description |
|--------|-------------|-------------|
| `X-Subject-Id` | `SubjectContext.subject_id` | Opaque subject identifier set by Oathkeeper |
| `X-Forwarded-For` | `SubjectContext.ip_address` | First IP from the forwarded chain |
| `User-Agent` | `SubjectContext.user_agent` | Client user agent string |

If `X-Subject-Id` is absent, no `SubjectContext` is inserted and the request proceeds as anonymous. Mutations that require authentication will reject unauthenticated requests.

### Layer 2: Ory Keto (Fine-Grained Permissions)

[Ory Keto](https://www.ory.sh/keto/) provides Zanzibar-style relation tuple checks for resource-level access control. The `KetoClient` (in `src/keto.rs`) queries Keto's `/relation-tuples/check` endpoint.

**Permission tuples** used by Artemis:

| Namespace | Object | Relation | Example |
|-----------|--------|----------|---------|
| `artifact` | `*` | `upload` | `artifact:*#upload@user:abc123` -- user can upload artifacts |
| `artifact` | `{artifact_id}` | `download` | `artifact:550e8400...#download@user:abc123` -- user can download this artifact |
| `artifact` | `{artifact_id}` | `edit` | Edit artifact metadata, lifecycle, description, license |
| `artifact` | `{artifact_id}` | `manage` | Delete artifact, view audit logs |
| `product` | `*` | `create` | `product:*#create@user:abc123` -- user can create products |
| `product` | `{product_id}` | `edit` | Update product name or description |
| `product` | `{product_id}` | `manage` | Delete product |

When Keto is not configured (`keto.read_url` unset), all permission checks pass automatically (development mode).

### Layer 3: Pactum Consent Gating

[Pactum](../pactum/) is a consent management service. When an artifact has a `license_slug` set, Artemis queries Pactum's GraphQL API to verify the requesting user has active consent for that license before allowing download.

Consent states:

| State | Result |
|-------|--------|
| `Active` | Download permitted |
| `NotGiven` | Download denied -- user must accept the license |
| `Withdrawn` | Download denied -- user has revoked consent |

When Pactum is not configured (`pactum.graphql_url` unset), consent checks are skipped and all assets are accessible (fail-open).

---

## Configuration

Configuration is loaded by the `config` crate with layered sources (later sources override earlier ones):

1. `config/default.toml` -- Defaults shipped with the project.
2. `config/local.toml` -- Local overrides (gitignored).
3. Environment variables with prefix `ARTEMIS__` and double-underscore separator for nesting.
4. `.env` file (loaded via `dotenvy`).

### AppConfig Structure

The `AppConfig` struct (in `src/config.rs`) contains nine sub-configurations:

### Server

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `server.host` | `ARTEMIS__SERVER__HOST` | `0.0.0.0` | Bind address |
| `server.port` | `ARTEMIS__SERVER__PORT` | `3002` | Bind port |
| `server.timeout_seconds` | `ARTEMIS__SERVER__TIMEOUT_SECONDS` | `30` | Request timeout (applied via `tower-http TimeoutLayer`) |

### Database

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `database.url` | `ARTEMIS__DATABASE__URL` | `postgresql://artemis:password@localhost:5432/artemis` | PostgreSQL connection URL |
| `database.max_connections` | `ARTEMIS__DATABASE__MAX_CONNECTIONS` | `20` | Connection pool maximum |
| `database.min_connections` | `ARTEMIS__DATABASE__MIN_CONNECTIONS` | `5` | Connection pool minimum |
| `database.run_migrations` | `ARTEMIS__DATABASE__RUN_MIGRATIONS` | `true` | Run sqlx migrations on startup |

### NATS

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `nats.url` | `ARTEMIS__NATS__URL` | (unset) | NATS server URL. Event publishing is disabled if unset. |
| `nats.stream_name` | `ARTEMIS__NATS__STREAM_NAME` | `ARTEMIS_EVENTS` | JetStream stream name |
| `nats.max_age_days` | `ARTEMIS__NATS__MAX_AGE_DAYS` | `30` | Message retention in days |

### Keto

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `keto.read_url` | `ARTEMIS__KETO__READ_URL` | (unset) | Ory Keto read API URL. All permissions allowed if unset. |

### Rate Limiting

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `rate_limiting.enabled` | `ARTEMIS__RATE_LIMITING__ENABLED` | `true` | Enable rate limiting |
| `rate_limiting.global_limit` | `ARTEMIS__RATE_LIMITING__GLOBAL_LIMIT` | `10000` | Global requests per window |
| `rate_limiting.per_user_limit` | `ARTEMIS__RATE_LIMITING__PER_USER_LIMIT` | `1000` | Per-user requests per window |
| `rate_limiting.per_ip_limit` | `ARTEMIS__RATE_LIMITING__PER_IP_LIMIT` | `100` | Per-IP requests per window |
| `rate_limiting.burst_size` | `ARTEMIS__RATE_LIMITING__BURST_SIZE` | `10` | Burst allowance |

### Observability

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `observability.logging.level` | `ARTEMIS__OBSERVABILITY__LOGGING__LEVEL` | `info` | Log level (`trace`, `debug`, `info`, `warn`, `error`) |
| `observability.logging.format` | `ARTEMIS__OBSERVABILITY__LOGGING__FORMAT` | `pretty` | Log format: `pretty` or `json` |
| `observability.tracing.enabled` | `ARTEMIS__OBSERVABILITY__TRACING__ENABLED` | `false` | Enable OpenTelemetry distributed tracing |
| `observability.tracing.otlp_endpoint` | `ARTEMIS__OBSERVABILITY__TRACING__OTLP_ENDPOINT` | `http://localhost:4317` | OTLP gRPC endpoint |
| `observability.tracing.sampling_ratio` | `ARTEMIS__OBSERVABILITY__TRACING__SAMPLING_RATIO` | `0.1` | Trace sampling ratio (0.0--1.0) |
| `observability.metrics.enabled` | `ARTEMIS__OBSERVABILITY__METRICS__ENABLED` | `true` | Enable Prometheus metrics at `/metrics` |

### Storage

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `storage.backend` | `ARTEMIS__STORAGE__BACKEND` | `s3` | Backend type: `s3` or `azure` |
| `storage.signed_url_expiry_seconds` | `ARTEMIS__STORAGE__SIGNED_URL_EXPIRY_SECONDS` | `3600` | Signed URL lifetime in seconds |

**S3 backend:**

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `storage.s3.endpoint` | `ARTEMIS__STORAGE__S3__ENDPOINT` | (unset) | Custom endpoint for S3-compatible stores (MinIO, LocalStack) |
| `storage.s3.region` | `ARTEMIS__STORAGE__S3__REGION` | `us-east-1` | AWS region |
| `storage.s3.bucket` | `ARTEMIS__STORAGE__S3__BUCKET` | `artemis-artifacts` | S3 bucket name |
| `storage.s3.access_key_id` | `ARTEMIS__STORAGE__S3__ACCESS_KEY_ID` | (unset) | AWS access key (falls back to SDK credential chain) |
| `storage.s3.secret_access_key` | `ARTEMIS__STORAGE__S3__SECRET_ACCESS_KEY` | (unset) | AWS secret key |

**Azure backend:**

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `storage.azure.account_name` | `ARTEMIS__STORAGE__AZURE__ACCOUNT_NAME` | `artemisartifacts` | Azure Storage account name |
| `storage.azure.container_name` | `ARTEMIS__STORAGE__AZURE__CONTAINER_NAME` | `artifacts` | Blob container name |
| `storage.azure.account_key` | `ARTEMIS__STORAGE__AZURE__ACCOUNT_KEY` | (unset) | Shared access key |
| `storage.azure.connection_string` | `ARTEMIS__STORAGE__AZURE__CONNECTION_STRING` | (unset) | Full Azure connection string |

### Upload

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `upload.max_file_size` | `ARTEMIS__UPLOAD__MAX_FILE_SIZE` | `5368709120` (5 GB) | Maximum file size in bytes |

### Pactum

| Key | Env | Default | Description |
|-----|-----|---------|-------------|
| `pactum.graphql_url` | `ARTEMIS__PACTUM__GRAPHQL_URL` | (unset) | Pactum GraphQL endpoint. Consent checks disabled if unset. |

### Environment Variables

All configuration keys can be overridden with environment variables using the `ARTEMIS__` prefix. See `.env.example` for a complete template:

```bash
ARTEMIS__DATABASE__URL=postgresql://artemis:password@localhost:5432/artemis
ARTEMIS__SERVER__PORT=3002
ARTEMIS__NATS__URL=nats://localhost:4222
ARTEMIS__KETO__READ_URL=http://localhost:4466
ARTEMIS__STORAGE__BACKEND=s3
ARTEMIS__STORAGE__S3__ENDPOINT=http://localhost:9000
ARTEMIS__PACTUM__GRAPHQL_URL=http://localhost:3004/graphql
```

---

## Platform Integration

### NATS JetStream Events

Artemis publishes structured `PlatformEvent` messages to the `ARTEMIS_EVENTS` JetStream stream. Events use the `artemis.>` subject wildcard and are retained for the configured `max_age_days` (default 30).

**Published event subjects:**

| Subject | Trigger |
|---------|---------|
| `artemis.artifact.uploaded` | Artifact upload completed |
| `artemis.artifact.downloaded` | Artifact download initiated |
| `artemis.artifact.deleted` | Artifact deleted |
| `artemis.artifact.lifecycle_changed` | Artifact lifecycle updated |
| `artemis.artifact.metadata_updated` | Artifact metadata JSON updated |
| `artemis.artifact.description_updated` | Artifact description updated |
| `artemis.artifact.license_set` | Artifact license slug set or cleared |
| `artemis.product.created` | Product created |
| `artemis.product.updated` | Product updated |
| `artemis.product.deleted` | Product deleted |

**Event envelope:**

```json
{
  "event_id": "550e8400-e29b-41d4-a716-446655440000",
  "event_type": "artemis.artifact.uploaded",
  "source": "artemis",
  "timestamp": "2025-01-15T10:30:00Z",
  "subject_id": "user-abc123",
  "resource": {
    "resource_type": "artifact",
    "resource_id": "...",
    "resource_name": "firmware v2.1.0",
    "resource_url": null
  },
  "metadata": { ... },
  "access": null
}
```

When NATS is not configured, events are silently dropped (logged at `debug` level).

### With Genesis (Unit Lifecycle and Traceability)

Genesis stores artifact IDs, versions, and installation dates for each produced unit. When a customer looks up their unit, Genesis resolves the currently installed software and available updates by querying Artemis. Artemis provides the download links, changelogs, and lifecycle status.

### With Adeptus (Technical Documentation)

Adeptus manages release notes, manuals, and service bulletins. While Adeptus and Artemis do not directly depend on each other at runtime, they are often referenced together. A firmware artifact in Artemis may have a corresponding release note document in Adeptus, linked via the `release_notes_url` field on the artifact.

### With Sparta (Spare Parts Tracking)

Sparta tracks spare parts and their compatibility with product models and hardware revisions. Software version requirement constraints in Sparta may reference artifact versions managed by Artemis.

### Shared Infrastructure

| Concern | Shared approach |
|---------|----------------|
| **Identity** | Ory Kratos for login/registration, Ory Hydra for OAuth2 tokens |
| **Permissions** | Ory Keto Zanzibar-style relation tuples (e.g., `artifact:firmware-v2.1.0#download@user:abc123`) |
| **API gateway** | Ory Oathkeeper validates JWTs at the edge before requests reach any service |
| **Observability** | OpenTelemetry for distributed tracing across services; Prometheus for metrics; structured JSON logging |
| **No PII** | All services reference opaque subject identifiers; no user tables, emails, or personal data in any service database |
| **Frontend** | Shared Dioxus-based web frontend queries whichever backends are deployed |

---

## Project Structure

```
artemis/
|
+-- Cargo.toml                 Single crate manifest (edition 2024)
+-- .env.example               Environment variable template
+-- README.md                  This file
+-- Dockerfile                 Multi-stage build (Alpine builder -> scratch runtime)
|
+-- config/
|   +-- default.toml           Default configuration
|
+-- migrations/
|   +-- 001_initial_setup.sql
|   +-- 002_create_products.sql
|   +-- 003_create_artifacts.sql
|   +-- 004_create_audit_logs.sql
|   +-- 005_create_metrics.sql
|
+-- src/
    +-- main.rs                CLI (clap), config loading, Axum router, server startup,
    |                          graceful shutdown, Prometheus metrics handler
    +-- lib.rs                 Module declarations, re-exports, AppState struct
    +-- config.rs              AppConfig and all sub-config structs with defaults
    +-- error.rs               ArtemisError enum with HTTP status mapping, IntoResponse
    +-- models.rs              Domain models (Product, Artifact, AuditLog, MetricRecord,
    |                          SystemMetrics, ProductMetrics, ArtifactDownloadCount)
    +-- types.rs               Enums (ArtifactLifecycle, AuditAction), Pagination,
    |                          PaginatedResponse, ArtifactFilter
    +-- platform_events.rs     PlatformEvent, EventResource, EventAccess structs
    +-- events.rs              EventPublisher (NATS JetStream client, stream setup)
    +-- keto.rs                KetoClient (Ory Keto permission checks via reqwest)
    +-- pactum_client.rs       PactumClient (consent checking via Pactum GraphQL)
    +-- observability.rs       OpenTelemetry + Prometheus + tracing-subscriber init
    |
    +-- db/
    |   +-- mod.rs             DatabaseManager (PgPool, health check, migrations)
    |   +-- models.rs          Database row types with From conversions
    |   +-- repositories/
    |       +-- mod.rs         RepositoryManager (all repos from single PgPool)
    |       +-- artifact.rs    ArtifactRepository (CRUD, filtering, pagination)
    |       +-- product.rs     ProductRepository (CRUD, name lookup)
    |       +-- audit.rs       AuditRepository (log creation, querying)
    |       +-- metrics.rs     MetricsRepository (record, aggregate, top downloads)
    |
    +-- graphql/
    |   +-- mod.rs             Module declarations
    |   +-- schema.rs          Schema builder, Axum handlers, playground
    |   +-- query.rs           QueryRoot (12 query resolvers, GQL output types)
    |   +-- mutation.rs        MutationRoot (8 mutation resolvers, input types)
    |
    +-- handlers/
    |   +-- mod.rs             Module declarations
    |   +-- health.rs          /health, /ready, /live handlers
    |   +-- upload.rs          POST /upload multipart handler
    |   +-- download.rs        GET /download/{artifact_id} signed URL redirect
    |
    +-- middleware/
    |   +-- mod.rs             Module declarations
    |   +-- auth.rs            SubjectContext extraction from X-Subject-Id header
    |   +-- rate_limit.rs      Governor-based rate limiting middleware
    |
    +-- storage/
        +-- mod.rs             StorageBackend trait, StorageClient (backend dispatch)
        +-- s3.rs              S3Backend (aws-sdk-s3, signed URLs)
        +-- azure.rs           AzureBackend (azure_storage_blobs, signed URLs)
```

32 source files. 93 unit tests.

---

## Development

### Prerequisites

- **Rust** -- 2024 edition (stable toolchain, Rust 1.85+)
- **PostgreSQL 17+**
- **sqlx-cli** -- For migration management (`cargo install sqlx-cli --features postgres`)
- Optional: NATS server (or events are silently disabled)
- Optional: MinIO or LocalStack for local S3-compatible storage
- Optional: Ory Keto for permission checks (all permissions pass if unconfigured)

### Setup

```bash
cd artemis

# Copy and edit environment configuration
cp .env.example .env
# Edit .env with your database URL and other settings
```

### Database Setup

```bash
# Start PostgreSQL (e.g., via container)
podman run --name artemis-postgres \
  -e POSTGRES_DB=artemis \
  -e POSTGRES_USER=artemis \
  -e POSTGRES_PASSWORD=password \
  -p 5432:5432 -d postgres:17

# Migrations run automatically on server startup (database.run_migrations = true)
# Or run manually:
sqlx migrate run --source migrations --database-url "postgresql://artemis:password@localhost:5432/artemis"
```

### Building

```bash
# Build
cargo build

# Build optimised release (LTO enabled, single codegen unit, panic = abort)
cargo build --release

# Check without building
cargo check
```

**Toolbox note:** If building on a host without `gcc` or `musl-dev` (e.g., Fedora Silverblue/Kinoite), compile inside a toolbox container:

```bash
toolbox run -c artemis-dev cargo build
```

### Running

```bash
# Run the server (loads .env automatically)
cargo run -- serve

# Run with debug logging
RUST_LOG=debug cargo run -- serve

# Run with trace-level logging for a specific module
RUST_LOG=artemis::storage=trace cargo run -- serve
```

The server starts on `http://0.0.0.0:3002` by default. Verify with:

```bash
curl http://localhost:3002/live    # 200 OK (always)
curl http://localhost:3002/ready   # 200 OK if database is up
curl http://localhost:3002/health  # JSON health report
curl http://localhost:3002/metrics # Prometheus metrics
```

### Testing

```bash
# Run all 93 tests
cargo test

# Run with output
cargo test -- --nocapture

# Run tests matching a pattern
cargo test keto
cargo test storage
cargo test lifecycle
```

### Code Quality

```bash
cargo fmt           # Format
cargo clippy        # Lint
```

---

## Deployment

### Container Image

The `Dockerfile` uses a two-stage build producing a minimal `scratch` image:

```dockerfile
FROM docker.io/rust:1.93-alpine3.23 AS builder
# ... musl static build with RUSTFLAGS="-C target-feature=+crt-static"
# ... dependency caching via dummy source files

FROM scratch
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=builder /app/target/release/artemis /artemis
COPY --from=builder /app/config/ /config/
USER 65534:65534
EXPOSE 3002
ENTRYPOINT ["/artemis"]
```

The resulting image contains only the statically linked binary, CA certificates, and default configuration. It runs as the `nobody` user (UID 65534).

Build:

```bash
podman build -t artemis:latest .
podman run --rm -p 3002:3002 --env-file .env artemis:latest serve
```

### Kubernetes

Artemis is designed as a stateless application that scales horizontally.

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: artemis
spec:
  replicas: 3
  selector:
    matchLabels:
      app: artemis
  template:
    metadata:
      labels:
        app: artemis
    spec:
      containers:
      - name: artemis
        image: artemis:latest
        args: ["serve"]
        ports:
        - containerPort: 3002
        env:
        - name: ARTEMIS__DATABASE__URL
          valueFrom:
            secretKeyRef:
              name: artemis-secrets
              key: database-url
        - name: ARTEMIS__NATS__URL
          value: "nats://nats.platform:4222"
        - name: ARTEMIS__KETO__READ_URL
          value: "http://keto.platform:4466"
        - name: ARTEMIS__STORAGE__BACKEND
          value: "s3"
        - name: ARTEMIS__STORAGE__S3__BUCKET
          value: "artemis-artifacts"
        livenessProbe:
          httpGet:
            path: /live
            port: 3002
          initialDelaySeconds: 5
          periodSeconds: 10
        readinessProbe:
          httpGet:
            path: /ready
            port: 3002
          initialDelaySeconds: 10
          periodSeconds: 5
        resources:
          requests:
            cpu: 100m
            memory: 128Mi
          limits:
            cpu: 500m
            memory: 512Mi
```

### Environment Checklist

Before deploying to production, ensure the following are configured:

- [ ] `ARTEMIS__DATABASE__URL` pointing to a PostgreSQL 17+ instance
- [ ] Storage backend credentials (S3 bucket or Azure container)
- [ ] `ARTEMIS__NATS__URL` for platform event publishing
- [ ] `ARTEMIS__KETO__READ_URL` for fine-grained permission checks
- [ ] `ARTEMIS__PACTUM__GRAPHQL_URL` for consent gating (if using license slugs)
- [ ] Ory Oathkeeper configured to set `X-Subject-Id` header
- [ ] OTLP endpoint if distributed tracing is enabled
- [ ] TLS termination at the load balancer or ingress controller

### Observability

| Signal | Technology | Configuration |
|--------|-----------|---------------|
| **Distributed tracing** | OpenTelemetry OTLP (gRPC/Tonic) | `observability.tracing.*` |
| **Metrics** | Prometheus via `/metrics` endpoint | `observability.metrics.enabled` |
| **Structured logging** | `tracing` + `tracing-subscriber` | `observability.logging.*`, `RUST_LOG` env var |
| **Health probes** | Built-in HTTP endpoints | `/health`, `/ready`, `/live` |

### Dependencies

Key dependencies:

| Dependency | Version | Purpose |
|-----------|---------|---------|
| `tokio` | 1.49 (full) | Async runtime |
| `axum` | 0.8 | Web framework |
| `async-graphql` | 7.2 | GraphQL server |
| `async-graphql-axum` | 7.2 | Axum integration for GraphQL |
| `sqlx` | 0.8 | PostgreSQL (async, compile-time checked, rustls) |
| `async-nats` | 0.40 | NATS JetStream client |
| `aws-sdk-s3` | 1 | S3-compatible object storage |
| `azure_storage_blobs` | 0.21 | Azure Blob Storage |
| `reqwest` | 0.13 | HTTP client (Keto, Pactum) |
| `governor` | 0.10 | Rate limiting |
| `opentelemetry` | 0.28 | Observability API |
| `opentelemetry-otlp` | 0.28 | OTLP trace exporter |
| `opentelemetry-prometheus` | 0.28 | Prometheus metrics bridge |
| `tracing` | 0.1 | Structured logging |
| `blake3` | 1.8 | Content hashing |
| `serde` | 1.0 | Serialisation |
| `uuid` | 1.20 | UUID generation |
| `chrono` | 0.4 | Date/time |
| `thiserror` | 2.0 | Error derive macros |
| `clap` | 4 | CLI argument parsing |
| `config` | 0.15 | Layered configuration |
| `dotenvy` | 0.15 | `.env` file loading |
