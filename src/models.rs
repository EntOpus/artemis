use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artifact {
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLog {
    pub id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub action: String,
    pub user_id: String,
    pub changes: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricRecord {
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemMetrics {
    pub total_downloads: i64,
    pub total_uploads: i64,
    pub total_storage_bytes: i64,
    pub active_artifacts: i64,
    pub products_total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductMetrics {
    pub product_id: Uuid,
    pub product_name: String,
    pub total_downloads: i64,
    pub total_uploads: i64,
    pub total_bytes_uploaded: i64,
    pub unique_users: i64,
    pub downloaded_artifacts: i64,
    pub last_activity: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactDownloadCount {
    pub artifact_id: Uuid,
    pub name: String,
    pub version: String,
    pub product_name: String,
    pub download_count: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_product_serde_roundtrip() {
        let product = Product {
            id: Uuid::new_v4(),
            name: "Industrial Controller".to_string(),
            description: Some("PLC firmware and configuration tools".to_string()),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let json = serde_json::to_string(&product).unwrap();
        let deserialized: Product = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, product.id);
        assert_eq!(deserialized.name, product.name);
        assert_eq!(deserialized.description, product.description);
    }

    #[test]
    fn test_product_serde_null_description() {
        let product = Product {
            id: Uuid::new_v4(),
            name: "Sensor Module".to_string(),
            description: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let json = serde_json::to_string(&product).unwrap();
        let deserialized: Product = serde_json::from_str(&json).unwrap();
        assert!(deserialized.description.is_none());
    }

    #[test]
    fn test_artifact_serde_roundtrip() {
        let artifact = Artifact {
            id: Uuid::new_v4(),
            product_id: Uuid::new_v4(),
            name: "controller-firmware".to_string(),
            version: "2.1.0".to_string(),
            description: Some("Stable release with bugfixes".to_string()),
            lifecycle: "stable".to_string(),
            file_name: "controller-firmware-2.1.0.bin".to_string(),
            file_size: 8_388_608,
            file_hash: "a".repeat(64),
            content_type: "application/octet-stream".to_string(),
            storage_bucket: "artemis-artifacts".to_string(),
            storage_key: "products/ctrl/controller-firmware/2.1.0/controller-firmware-2.1.0.bin"
                .to_string(),
            release_date: Utc::now(),
            end_of_support_date: None,
            release_notes_url: Some("https://docs.example.com/releases/2.1.0".to_string()),
            metadata: serde_json::json!({"architecture": "arm64", "min_hw_revision": "3.0"}),
            license_slug: Some("firmware-eula".to_string()),
            created_by: "engineer-42".to_string(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let json = serde_json::to_string(&artifact).unwrap();
        let deserialized: Artifact = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, artifact.id);
        assert_eq!(deserialized.product_id, artifact.product_id);
        assert_eq!(deserialized.name, artifact.name);
        assert_eq!(deserialized.version, artifact.version);
        assert_eq!(deserialized.lifecycle, artifact.lifecycle);
        assert_eq!(deserialized.file_name, artifact.file_name);
        assert_eq!(deserialized.file_size, artifact.file_size);
        assert_eq!(deserialized.file_hash, artifact.file_hash);
        assert_eq!(deserialized.content_type, artifact.content_type);
        assert_eq!(deserialized.storage_bucket, artifact.storage_bucket);
        assert_eq!(deserialized.storage_key, artifact.storage_key);
        assert_eq!(deserialized.license_slug, artifact.license_slug);
        assert_eq!(deserialized.created_by, artifact.created_by);
    }

    #[test]
    fn test_artifact_serde_minimal_optionals() {
        let artifact = Artifact {
            id: Uuid::new_v4(),
            product_id: Uuid::new_v4(),
            name: "diagnostics-tool".to_string(),
            version: "0.1.0-alpha".to_string(),
            description: None,
            lifecycle: "early_access".to_string(),
            file_name: "diagnostics-tool-0.1.0.zip".to_string(),
            file_size: 1024,
            file_hash: "b".repeat(64),
            content_type: "application/zip".to_string(),
            storage_bucket: "artemis-artifacts".to_string(),
            storage_key: "products/diag/0.1.0/diagnostics-tool-0.1.0.zip".to_string(),
            release_date: Utc::now(),
            end_of_support_date: None,
            release_notes_url: None,
            metadata: serde_json::json!({}),
            license_slug: None,
            created_by: "dev-1".to_string(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let json = serde_json::to_string(&artifact).unwrap();
        let deserialized: Artifact = serde_json::from_str(&json).unwrap();
        assert!(deserialized.description.is_none());
        assert!(deserialized.end_of_support_date.is_none());
        assert!(deserialized.release_notes_url.is_none());
        assert!(deserialized.license_slug.is_none());
    }

    #[test]
    fn test_audit_log_serde_roundtrip() {
        let log = AuditLog {
            id: Uuid::new_v4(),
            entity_type: "artifact".to_string(),
            entity_id: Uuid::new_v4(),
            action: "artifact_uploaded".to_string(),
            user_id: "user-123".to_string(),
            changes: serde_json::json!({"file_name": "firmware-v2.bin", "file_size": 4096}),
            created_at: Utc::now(),
        };
        let json = serde_json::to_string(&log).unwrap();
        let deserialized: AuditLog = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, log.id);
        assert_eq!(deserialized.entity_type, log.entity_type);
        assert_eq!(deserialized.entity_id, log.entity_id);
        assert_eq!(deserialized.action, log.action);
        assert_eq!(deserialized.user_id, log.user_id);
    }

    #[test]
    fn test_metric_record_serde_roundtrip() {
        let record = MetricRecord {
            id: Uuid::new_v4(),
            artifact_id: Some(Uuid::new_v4()),
            product_id: Uuid::new_v4(),
            user_id: "user-456".to_string(),
            action: "artifact_downloaded".to_string(),
            file_size: Some(2_097_152),
            timestamp: Utc::now(),
            ip_address: Some("192.168.1.100".to_string()),
            user_agent: Some("Mozilla/5.0".to_string()),
        };
        let json = serde_json::to_string(&record).unwrap();
        let deserialized: MetricRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, record.id);
        assert_eq!(deserialized.artifact_id, record.artifact_id);
        assert_eq!(deserialized.product_id, record.product_id);
        assert_eq!(deserialized.user_id, record.user_id);
        assert_eq!(deserialized.action, record.action);
        assert_eq!(deserialized.file_size, record.file_size);
        assert_eq!(deserialized.ip_address, record.ip_address);
        assert_eq!(deserialized.user_agent, record.user_agent);
    }

    #[test]
    fn test_metric_record_serde_minimal_optionals() {
        let record = MetricRecord {
            id: Uuid::new_v4(),
            artifact_id: None,
            product_id: Uuid::new_v4(),
            user_id: "user-789".to_string(),
            action: "product_created".to_string(),
            file_size: None,
            timestamp: Utc::now(),
            ip_address: None,
            user_agent: None,
        };
        let json = serde_json::to_string(&record).unwrap();
        let deserialized: MetricRecord = serde_json::from_str(&json).unwrap();
        assert!(deserialized.artifact_id.is_none());
        assert!(deserialized.file_size.is_none());
        assert!(deserialized.ip_address.is_none());
        assert!(deserialized.user_agent.is_none());
    }

    #[test]
    fn test_system_metrics_serde_roundtrip() {
        let metrics = SystemMetrics {
            total_downloads: 15_432,
            total_uploads: 283,
            total_storage_bytes: 107_374_182_400,
            active_artifacts: 156,
            products_total: 12,
        };
        let json = serde_json::to_string(&metrics).unwrap();
        let deserialized: SystemMetrics = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.total_downloads, 15_432);
        assert_eq!(deserialized.total_uploads, 283);
        assert_eq!(deserialized.total_storage_bytes, 107_374_182_400);
        assert_eq!(deserialized.active_artifacts, 156);
        assert_eq!(deserialized.products_total, 12);
    }

    #[test]
    fn test_product_metrics_serde_roundtrip() {
        let metrics = ProductMetrics {
            product_id: Uuid::new_v4(),
            product_name: "Industrial Controller".to_string(),
            total_downloads: 5_210,
            total_uploads: 47,
            total_bytes_uploaded: 3_221_225_472,
            unique_users: 312,
            downloaded_artifacts: 38,
            last_activity: Some(Utc::now()),
        };
        let json = serde_json::to_string(&metrics).unwrap();
        let deserialized: ProductMetrics = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.product_id, metrics.product_id);
        assert_eq!(deserialized.product_name, metrics.product_name);
        assert_eq!(deserialized.total_downloads, 5_210);
        assert_eq!(deserialized.total_uploads, 47);
        assert_eq!(deserialized.total_bytes_uploaded, 3_221_225_472);
        assert_eq!(deserialized.unique_users, 312);
        assert_eq!(deserialized.downloaded_artifacts, 38);
        assert!(deserialized.last_activity.is_some());
    }

    #[test]
    fn test_product_metrics_serde_null_last_activity() {
        let metrics = ProductMetrics {
            product_id: Uuid::new_v4(),
            product_name: "New Product".to_string(),
            total_downloads: 0,
            total_uploads: 0,
            total_bytes_uploaded: 0,
            unique_users: 0,
            downloaded_artifacts: 0,
            last_activity: None,
        };
        let json = serde_json::to_string(&metrics).unwrap();
        let deserialized: ProductMetrics = serde_json::from_str(&json).unwrap();
        assert!(deserialized.last_activity.is_none());
        assert_eq!(deserialized.total_downloads, 0);
    }

    #[test]
    fn test_artifact_download_count_serde_roundtrip() {
        let count = ArtifactDownloadCount {
            artifact_id: Uuid::new_v4(),
            name: "controller-firmware".to_string(),
            version: "2.1.0".to_string(),
            product_name: "Industrial Controller".to_string(),
            download_count: 1_247,
        };
        let json = serde_json::to_string(&count).unwrap();
        let deserialized: ArtifactDownloadCount = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.artifact_id, count.artifact_id);
        assert_eq!(deserialized.name, count.name);
        assert_eq!(deserialized.version, count.version);
        assert_eq!(deserialized.product_name, count.product_name);
        assert_eq!(deserialized.download_count, 1_247);
    }
}
