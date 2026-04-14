use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactLifecycle {
    EarlyAccess,
    Beta,
    Stable,
    Deprecated,
}

impl std::fmt::Display for ArtifactLifecycle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArtifactLifecycle::EarlyAccess => write!(f, "early_access"),
            ArtifactLifecycle::Beta => write!(f, "beta"),
            ArtifactLifecycle::Stable => write!(f, "stable"),
            ArtifactLifecycle::Deprecated => write!(f, "deprecated"),
        }
    }
}

impl std::str::FromStr for ArtifactLifecycle {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "early_access" => Ok(ArtifactLifecycle::EarlyAccess),
            "beta" => Ok(ArtifactLifecycle::Beta),
            "stable" => Ok(ArtifactLifecycle::Stable),
            "deprecated" => Ok(ArtifactLifecycle::Deprecated),
            _ => Err(format!("unknown artifact lifecycle: {s}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditAction {
    ArtifactUploaded,
    ArtifactDownloaded,
    ArtifactDeleted,
    ArtifactUpdated,
    ArtifactLifecycleChanged,
    ProductCreated,
    ProductUpdated,
    ProductDeleted,
}

impl std::fmt::Display for AuditAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuditAction::ArtifactUploaded => write!(f, "artifact_uploaded"),
            AuditAction::ArtifactDownloaded => write!(f, "artifact_downloaded"),
            AuditAction::ArtifactDeleted => write!(f, "artifact_deleted"),
            AuditAction::ArtifactUpdated => write!(f, "artifact_updated"),
            AuditAction::ArtifactLifecycleChanged => write!(f, "artifact_lifecycle_changed"),
            AuditAction::ProductCreated => write!(f, "product_created"),
            AuditAction::ProductUpdated => write!(f, "product_updated"),
            AuditAction::ProductDeleted => write!(f, "product_deleted"),
        }
    }
}

impl std::str::FromStr for AuditAction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "artifact_uploaded" => Ok(AuditAction::ArtifactUploaded),
            "artifact_downloaded" => Ok(AuditAction::ArtifactDownloaded),
            "artifact_deleted" => Ok(AuditAction::ArtifactDeleted),
            "artifact_updated" => Ok(AuditAction::ArtifactUpdated),
            "artifact_lifecycle_changed" => Ok(AuditAction::ArtifactLifecycleChanged),
            "product_created" => Ok(AuditAction::ProductCreated),
            "product_updated" => Ok(AuditAction::ProductUpdated),
            "product_deleted" => Ok(AuditAction::ProductDeleted),
            _ => Err(format!("unknown audit action: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pagination {
    pub limit: i32,
    pub offset: i32,
}

impl Default for Pagination {
    fn default() -> Self {
        Self {
            limit: 50,
            offset: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaginatedResponse<T> {
    pub items: Vec<T>,
    pub total_count: i64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ArtifactFilter {
    pub product_id: Option<Uuid>,
    pub lifecycle: Option<String>,
    pub name_contains: Option<String>,
    pub version_contains: Option<String>,
    pub created_after: Option<DateTime<Utc>>,
    pub created_before: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_artifact_lifecycle_display_and_parse() {
        let variants = [
            ArtifactLifecycle::EarlyAccess,
            ArtifactLifecycle::Beta,
            ArtifactLifecycle::Stable,
            ArtifactLifecycle::Deprecated,
        ];
        for variant in &variants {
            let s = variant.to_string();
            assert_eq!(&s.parse::<ArtifactLifecycle>().unwrap(), variant);
        }
    }

    #[test]
    fn test_artifact_lifecycle_display_values() {
        assert_eq!(ArtifactLifecycle::EarlyAccess.to_string(), "early_access");
        assert_eq!(ArtifactLifecycle::Beta.to_string(), "beta");
        assert_eq!(ArtifactLifecycle::Stable.to_string(), "stable");
        assert_eq!(ArtifactLifecycle::Deprecated.to_string(), "deprecated");
    }

    #[test]
    fn test_artifact_lifecycle_parse_invalid() {
        assert!("unknown".parse::<ArtifactLifecycle>().is_err());
        assert!("STABLE".parse::<ArtifactLifecycle>().is_err());
        assert!("".parse::<ArtifactLifecycle>().is_err());
    }

    #[test]
    fn test_artifact_lifecycle_serde_roundtrip() {
        let lifecycle = ArtifactLifecycle::EarlyAccess;
        let json = serde_json::to_string(&lifecycle).unwrap();
        assert_eq!(json, "\"early_access\"");
        let deserialized: ArtifactLifecycle = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, lifecycle);
    }

    #[test]
    fn test_artifact_lifecycle_serde_all_variants() {
        let variants = [
            (ArtifactLifecycle::EarlyAccess, "\"early_access\""),
            (ArtifactLifecycle::Beta, "\"beta\""),
            (ArtifactLifecycle::Stable, "\"stable\""),
            (ArtifactLifecycle::Deprecated, "\"deprecated\""),
        ];
        for (variant, expected_json) in &variants {
            let json = serde_json::to_string(variant).unwrap();
            assert_eq!(&json, expected_json);
            let deserialized: ArtifactLifecycle = serde_json::from_str(&json).unwrap();
            assert_eq!(&deserialized, variant);
        }
    }

    #[test]
    fn test_audit_action_display() {
        assert_eq!(
            AuditAction::ArtifactUploaded.to_string(),
            "artifact_uploaded"
        );
        assert_eq!(
            AuditAction::ArtifactDownloaded.to_string(),
            "artifact_downloaded"
        );
        assert_eq!(AuditAction::ArtifactDeleted.to_string(), "artifact_deleted");
        assert_eq!(AuditAction::ArtifactUpdated.to_string(), "artifact_updated");
        assert_eq!(
            AuditAction::ArtifactLifecycleChanged.to_string(),
            "artifact_lifecycle_changed"
        );
        assert_eq!(AuditAction::ProductCreated.to_string(), "product_created");
        assert_eq!(AuditAction::ProductUpdated.to_string(), "product_updated");
        assert_eq!(AuditAction::ProductDeleted.to_string(), "product_deleted");
    }

    #[test]
    fn test_audit_action_display_and_parse() {
        let variants = [
            AuditAction::ArtifactUploaded,
            AuditAction::ArtifactDownloaded,
            AuditAction::ArtifactDeleted,
            AuditAction::ArtifactUpdated,
            AuditAction::ArtifactLifecycleChanged,
            AuditAction::ProductCreated,
            AuditAction::ProductUpdated,
            AuditAction::ProductDeleted,
        ];
        for variant in &variants {
            let s = variant.to_string();
            assert_eq!(&s.parse::<AuditAction>().unwrap(), variant);
        }
    }

    #[test]
    fn test_audit_action_parse_invalid() {
        assert!("unknown".parse::<AuditAction>().is_err());
        assert!("ARTIFACT_UPLOADED".parse::<AuditAction>().is_err());
    }

    #[test]
    fn test_audit_action_serde_roundtrip() {
        let action = AuditAction::ArtifactLifecycleChanged;
        let json = serde_json::to_string(&action).unwrap();
        assert_eq!(json, "\"artifact_lifecycle_changed\"");
        let deserialized: AuditAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_pagination_default() {
        let p = Pagination::default();
        assert_eq!(p.limit, 50);
        assert_eq!(p.offset, 0);
    }

    #[test]
    fn test_pagination_serde_roundtrip() {
        let p = Pagination {
            limit: 25,
            offset: 100,
        };
        let json = serde_json::to_string(&p).unwrap();
        let deserialized: Pagination = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.limit, 25);
        assert_eq!(deserialized.offset, 100);
    }

    #[test]
    fn test_paginated_response() {
        let resp = PaginatedResponse {
            items: vec![1, 2, 3],
            total_count: 10,
            has_more: true,
        };
        assert_eq!(resp.items.len(), 3);
        assert_eq!(resp.total_count, 10);
        assert!(resp.has_more);
    }

    #[test]
    fn test_paginated_response_serde_roundtrip() {
        let resp = PaginatedResponse {
            items: vec!["alpha".to_string(), "beta".to_string()],
            total_count: 42,
            has_more: false,
        };
        let json = serde_json::to_string(&resp).unwrap();
        let deserialized: PaginatedResponse<String> = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.items, vec!["alpha", "beta"]);
        assert_eq!(deserialized.total_count, 42);
        assert!(!deserialized.has_more);
    }

    #[test]
    fn test_artifact_filter_default() {
        let filter = ArtifactFilter::default();
        assert!(filter.product_id.is_none());
        assert!(filter.lifecycle.is_none());
        assert!(filter.name_contains.is_none());
        assert!(filter.version_contains.is_none());
        assert!(filter.created_after.is_none());
        assert!(filter.created_before.is_none());
    }

    #[test]
    fn test_artifact_filter_serde_roundtrip() {
        let filter = ArtifactFilter {
            product_id: Some(Uuid::new_v4()),
            lifecycle: Some("stable".to_string()),
            name_contains: Some("firmware".to_string()),
            version_contains: Some("2.0".to_string()),
            created_after: Some(Utc::now()),
            created_before: None,
        };
        let json = serde_json::to_string(&filter).unwrap();
        let deserialized: ArtifactFilter = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.product_id, filter.product_id);
        assert_eq!(deserialized.lifecycle, filter.lifecycle);
        assert_eq!(deserialized.name_contains, filter.name_contains);
        assert_eq!(deserialized.version_contains, filter.version_contains);
        assert!(deserialized.created_after.is_some());
        assert!(deserialized.created_before.is_none());
    }

    #[test]
    fn test_artifact_filter_partial_json() {
        let json = r#"{"lifecycle": "beta"}"#;
        let filter: ArtifactFilter = serde_json::from_str(json).unwrap();
        assert!(filter.product_id.is_none());
        assert_eq!(filter.lifecycle.as_deref(), Some("beta"));
        assert!(filter.name_contains.is_none());
    }
}
