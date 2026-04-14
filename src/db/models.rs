use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct ProductRow {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ProductRow> for crate::models::Product {
    fn from(row: ProductRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            description: row.description,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct ArtifactRow {
    pub id: Uuid,
    pub product_id: Uuid,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub lifecycle: String,
    pub file_name: String,
    pub file_size: i64,
    pub file_hash: String,
    pub content_type: String,
    pub storage_bucket: String,
    pub storage_key: String,
    pub release_date: DateTime<Utc>,
    pub end_of_support_date: Option<DateTime<Utc>>,
    pub release_notes_url: Option<String>,
    pub metadata: serde_json::Value,
    pub license_slug: Option<String>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ArtifactRow> for crate::models::Artifact {
    fn from(row: ArtifactRow) -> Self {
        Self {
            id: row.id,
            product_id: row.product_id,
            name: row.name,
            version: row.version,
            description: row.description,
            lifecycle: row.lifecycle,
            file_name: row.file_name,
            file_size: row.file_size,
            file_hash: row.file_hash,
            content_type: row.content_type,
            storage_bucket: row.storage_bucket,
            storage_key: row.storage_key,
            release_date: row.release_date,
            end_of_support_date: row.end_of_support_date,
            release_notes_url: row.release_notes_url,
            metadata: row.metadata,
            license_slug: row.license_slug,
            created_by: row.created_by,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct AuditLogRow {
    pub id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub action: String,
    pub user_id: String,
    pub changes: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

impl From<AuditLogRow> for crate::models::AuditLog {
    fn from(row: AuditLogRow) -> Self {
        Self {
            id: row.id,
            entity_type: row.entity_type,
            entity_id: row.entity_id,
            action: row.action,
            user_id: row.user_id,
            changes: row.changes,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct MetricRow {
    pub id: Uuid,
    pub artifact_id: Option<Uuid>,
    pub product_id: Uuid,
    pub user_id: String,
    pub action: String,
    pub file_size: Option<i64>,
    pub timestamp: DateTime<Utc>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

impl From<MetricRow> for crate::models::MetricRecord {
    fn from(row: MetricRow) -> Self {
        Self {
            id: row.id,
            artifact_id: row.artifact_id,
            product_id: row.product_id,
            user_id: row.user_id,
            action: row.action,
            file_size: row.file_size,
            timestamp: row.timestamp,
            ip_address: row.ip_address,
            user_agent: row.user_agent,
        }
    }
}
