use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

pub type ArtemisResult<T> = Result<T, ArtemisError>;

#[derive(Debug, Clone, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "error_type")]
pub enum ArtemisError {
    #[error("Product not found: {id}")]
    ProductNotFound { id: String },

    #[error("Product already exists: {name}")]
    ProductAlreadyExists { name: String },

    #[error("Artifact not found: {id}")]
    ArtifactNotFound { id: String },

    #[error("Artifact already exists: {name} v{version} for product {product_id}")]
    ArtifactAlreadyExists {
        product_id: String,
        name: String,
        version: String,
    },

    #[error("Invalid lifecycle transition from '{from}' to '{to}'")]
    InvalidLifecycleTransition { from: String, to: String },

    #[error("Validation error: {message}")]
    ValidationError { message: String },

    #[error("File too large: {size} bytes exceeds limit of {limit} bytes")]
    FileTooLarge { size: u64, limit: u64 },

    #[error("Insufficient permissions: {required}")]
    InsufficientPermissions { required: String },

    #[error("Consent required for license '{license_slug}' on artifact {artifact_id}")]
    ConsentRequired {
        license_slug: String,
        artifact_id: String,
    },

    #[error("Database error: {message}")]
    DatabaseError { message: String },

    #[error("Storage error: {message}")]
    StorageError { message: String },

    #[error("Internal error: {message}")]
    Internal { message: String },
}

impl ArtemisError {
    pub fn status_code(&self) -> StatusCode {
        match self {
            ArtemisError::ProductNotFound { .. } => StatusCode::NOT_FOUND,
            ArtemisError::ArtifactNotFound { .. } => StatusCode::NOT_FOUND,
            ArtemisError::ProductAlreadyExists { .. } => StatusCode::CONFLICT,
            ArtemisError::ArtifactAlreadyExists { .. } => StatusCode::CONFLICT,
            ArtemisError::InvalidLifecycleTransition { .. } => StatusCode::BAD_REQUEST,
            ArtemisError::ValidationError { .. } => StatusCode::BAD_REQUEST,
            ArtemisError::FileTooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
            ArtemisError::InsufficientPermissions { .. } => StatusCode::FORBIDDEN,
            ArtemisError::ConsentRequired { .. } => StatusCode::UNAVAILABLE_FOR_LEGAL_REASONS,
            ArtemisError::DatabaseError { .. } => StatusCode::INTERNAL_SERVER_ERROR,
            ArtemisError::StorageError { .. } => StatusCode::INTERNAL_SERVER_ERROR,
            ArtemisError::Internal { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn is_retriable(&self) -> bool {
        matches!(
            self,
            ArtemisError::DatabaseError { .. } | ArtemisError::StorageError { .. }
        )
    }

    pub fn is_client_error(&self) -> bool {
        self.status_code().is_client_error()
    }
}

impl IntoResponse for ArtemisError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let body = serde_json::json!({
            "error": self.to_string(),
            "status": status.as_u16(),
        });
        (status, axum::Json(body)).into_response()
    }
}

impl From<anyhow::Error> for ArtemisError {
    fn from(err: anyhow::Error) -> Self {
        ArtemisError::Internal {
            message: err.to_string(),
        }
    }
}

impl From<serde_json::Error> for ArtemisError {
    fn from(err: serde_json::Error) -> Self {
        ArtemisError::Internal {
            message: format!("Serialization error: {}", err),
        }
    }
}

impl From<sqlx::Error> for ArtemisError {
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::RowNotFound => ArtemisError::ArtifactNotFound {
                id: "unknown".to_string(),
            },
            _ => ArtemisError::DatabaseError {
                message: err.to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_codes() {
        assert_eq!(
            ArtemisError::ProductNotFound { id: "x".into() }.status_code(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ArtemisError::ArtifactNotFound { id: "x".into() }.status_code(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ArtemisError::ProductAlreadyExists { name: "x".into() }.status_code(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            ArtemisError::ArtifactAlreadyExists {
                product_id: "p".into(),
                name: "n".into(),
                version: "v".into(),
            }
            .status_code(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            ArtemisError::InvalidLifecycleTransition {
                from: "beta".into(),
                to: "early_access".into(),
            }
            .status_code(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ArtemisError::ValidationError {
                message: "x".into()
            }
            .status_code(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ArtemisError::FileTooLarge {
                size: 100,
                limit: 50
            }
            .status_code(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(
            ArtemisError::InsufficientPermissions {
                required: "x".into()
            }
            .status_code(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            ArtemisError::ConsentRequired {
                license_slug: "eula".into(),
                artifact_id: "x".into()
            }
            .status_code(),
            StatusCode::UNAVAILABLE_FOR_LEGAL_REASONS
        );
        assert_eq!(
            ArtemisError::DatabaseError {
                message: "x".into()
            }
            .status_code(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            ArtemisError::StorageError {
                message: "x".into()
            }
            .status_code(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            ArtemisError::Internal {
                message: "x".into()
            }
            .status_code(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[test]
    fn test_is_retriable() {
        assert!(
            ArtemisError::DatabaseError {
                message: "x".into()
            }
            .is_retriable()
        );
        assert!(
            ArtemisError::StorageError {
                message: "x".into()
            }
            .is_retriable()
        );
        assert!(
            !ArtemisError::Internal {
                message: "x".into()
            }
            .is_retriable()
        );
        assert!(!ArtemisError::ProductNotFound { id: "x".into() }.is_retriable());
        assert!(!ArtemisError::ArtifactNotFound { id: "x".into() }.is_retriable());
        assert!(
            !ArtemisError::ValidationError {
                message: "x".into()
            }
            .is_retriable()
        );
        assert!(
            !ArtemisError::FileTooLarge {
                size: 100,
                limit: 50
            }
            .is_retriable()
        );
    }

    #[test]
    fn test_is_client_error() {
        assert!(ArtemisError::ProductNotFound { id: "x".into() }.is_client_error());
        assert!(ArtemisError::ArtifactNotFound { id: "x".into() }.is_client_error());
        assert!(ArtemisError::ProductAlreadyExists { name: "x".into() }.is_client_error());
        assert!(
            ArtemisError::ArtifactAlreadyExists {
                product_id: "p".into(),
                name: "n".into(),
                version: "v".into(),
            }
            .is_client_error()
        );
        assert!(
            ArtemisError::InvalidLifecycleTransition {
                from: "a".into(),
                to: "b".into(),
            }
            .is_client_error()
        );
        assert!(
            ArtemisError::ValidationError {
                message: "x".into()
            }
            .is_client_error()
        );
        assert!(
            ArtemisError::FileTooLarge {
                size: 100,
                limit: 50
            }
            .is_client_error()
        );
        assert!(
            ArtemisError::InsufficientPermissions {
                required: "x".into()
            }
            .is_client_error()
        );
        assert!(
            ArtemisError::ConsentRequired {
                license_slug: "x".into(),
                artifact_id: "y".into()
            }
            .is_client_error()
        );
        assert!(
            !ArtemisError::DatabaseError {
                message: "x".into()
            }
            .is_client_error()
        );
        assert!(
            !ArtemisError::StorageError {
                message: "x".into()
            }
            .is_client_error()
        );
        assert!(
            !ArtemisError::Internal {
                message: "x".into()
            }
            .is_client_error()
        );
    }

    #[test]
    fn test_from_anyhow() {
        let err: ArtemisError = anyhow::anyhow!("boom").into();
        assert!(matches!(err, ArtemisError::Internal { .. }));
        assert!(err.to_string().contains("boom"));
    }

    #[test]
    fn test_from_serde_json() {
        let json_err = serde_json::from_str::<String>("not-json").unwrap_err();
        let err: ArtemisError = json_err.into();
        assert!(matches!(err, ArtemisError::Internal { .. }));
        assert!(err.to_string().contains("Serialization error"));
    }

    #[test]
    fn test_display_product_not_found() {
        assert_eq!(
            ArtemisError::ProductNotFound {
                id: "abc-123".into()
            }
            .to_string(),
            "Product not found: abc-123"
        );
    }

    #[test]
    fn test_display_product_already_exists() {
        assert_eq!(
            ArtemisError::ProductAlreadyExists {
                name: "Firmware".into()
            }
            .to_string(),
            "Product already exists: Firmware"
        );
    }

    #[test]
    fn test_display_artifact_not_found() {
        assert_eq!(
            ArtemisError::ArtifactNotFound {
                id: "def-456".into()
            }
            .to_string(),
            "Artifact not found: def-456"
        );
    }

    #[test]
    fn test_display_artifact_already_exists() {
        assert_eq!(
            ArtemisError::ArtifactAlreadyExists {
                product_id: "p1".into(),
                name: "firmware".into(),
                version: "1.0.0".into(),
            }
            .to_string(),
            "Artifact already exists: firmware v1.0.0 for product p1"
        );
    }

    #[test]
    fn test_display_invalid_lifecycle_transition() {
        assert_eq!(
            ArtemisError::InvalidLifecycleTransition {
                from: "stable".into(),
                to: "early_access".into(),
            }
            .to_string(),
            "Invalid lifecycle transition from 'stable' to 'early_access'"
        );
    }

    #[test]
    fn test_display_consent_required() {
        assert_eq!(
            ArtemisError::ConsentRequired {
                license_slug: "eula".into(),
                artifact_id: "abc".into()
            }
            .to_string(),
            "Consent required for license 'eula' on artifact abc"
        );
    }

    #[test]
    fn test_display_file_too_large() {
        assert_eq!(
            ArtemisError::FileTooLarge {
                size: 100,
                limit: 50
            }
            .to_string(),
            "File too large: 100 bytes exceeds limit of 50 bytes"
        );
    }

    #[test]
    fn test_display_validation_error() {
        assert_eq!(
            ArtemisError::ValidationError {
                message: "name is required".into()
            }
            .to_string(),
            "Validation error: name is required"
        );
    }

    #[test]
    fn test_display_insufficient_permissions() {
        assert_eq!(
            ArtemisError::InsufficientPermissions {
                required: "artifact:write".into()
            }
            .to_string(),
            "Insufficient permissions: artifact:write"
        );
    }

    #[test]
    fn test_display_database_error() {
        assert_eq!(
            ArtemisError::DatabaseError {
                message: "connection refused".into()
            }
            .to_string(),
            "Database error: connection refused"
        );
    }

    #[test]
    fn test_display_storage_error() {
        assert_eq!(
            ArtemisError::StorageError {
                message: "bucket not found".into()
            }
            .to_string(),
            "Storage error: bucket not found"
        );
    }

    #[test]
    fn test_display_internal() {
        assert_eq!(
            ArtemisError::Internal {
                message: "unexpected".into()
            }
            .to_string(),
            "Internal error: unexpected"
        );
    }

    #[test]
    fn test_serde_tagged_enum() {
        let err = ArtemisError::ProductNotFound { id: "abc".into() };
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json["error_type"], "ProductNotFound");
        assert_eq!(json["id"], "abc");
    }

    #[test]
    fn test_serde_roundtrip_all_variants() {
        let variants: Vec<ArtemisError> = vec![
            ArtemisError::ProductNotFound { id: "p1".into() },
            ArtemisError::ProductAlreadyExists { name: "Fw".into() },
            ArtemisError::ArtifactNotFound { id: "a1".into() },
            ArtemisError::ArtifactAlreadyExists {
                product_id: "p1".into(),
                name: "fw".into(),
                version: "1.0".into(),
            },
            ArtemisError::InvalidLifecycleTransition {
                from: "beta".into(),
                to: "early_access".into(),
            },
            ArtemisError::ValidationError {
                message: "bad".into(),
            },
            ArtemisError::FileTooLarge {
                size: 100,
                limit: 50,
            },
            ArtemisError::InsufficientPermissions {
                required: "admin".into(),
            },
            ArtemisError::ConsentRequired {
                license_slug: "eula".into(),
                artifact_id: "a1".into(),
            },
            ArtemisError::DatabaseError {
                message: "conn".into(),
            },
            ArtemisError::StorageError {
                message: "disk".into(),
            },
            ArtemisError::Internal {
                message: "oops".into(),
            },
        ];
        for variant in &variants {
            let json = serde_json::to_string(variant).unwrap();
            let deserialized: ArtemisError = serde_json::from_str(&json).unwrap();
            assert_eq!(variant.status_code(), deserialized.status_code());
        }
    }
}
