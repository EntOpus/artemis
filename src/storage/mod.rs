pub mod azure;
pub mod s3;

use async_trait::async_trait;
use std::sync::Arc;
use std::time::Duration;
use tracing::{info, warn};

use crate::config::StorageConfig;
use crate::error::ArtemisResult;

#[async_trait]
pub trait StorageBackend: Send + Sync {
    async fn upload(&self, key: &str, data: Vec<u8>, content_type: &str) -> ArtemisResult<()>;
    async fn download(&self, key: &str) -> ArtemisResult<Vec<u8>>;
    async fn delete(&self, key: &str) -> ArtemisResult<()>;
    async fn generate_signed_url(&self, key: &str, expiry: Duration) -> ArtemisResult<String>;
    async fn health_check(&self) -> bool;
}

#[derive(Clone)]
pub struct StorageClient {
    backend: Option<Arc<dyn StorageBackend>>,
    signed_url_expiry: Duration,
}

impl StorageClient {
    pub async fn new(config: &StorageConfig) -> Self {
        let backend: Option<Arc<dyn StorageBackend>> = match config.backend.as_str() {
            "s3" => {
                if let Some(ref s3_config) = config.s3 {
                    match s3::S3Backend::new(s3_config).await {
                        Ok(backend) => {
                            info!("S3 storage backend initialized");
                            Some(Arc::new(backend))
                        }
                        Err(e) => {
                            warn!(
                                "Failed to initialize S3 backend: {e} — operating in degraded mode"
                            );
                            None
                        }
                    }
                } else {
                    warn!("S3 backend selected but no S3 config provided");
                    None
                }
            }
            "azure" => {
                if let Some(ref azure_config) = config.azure {
                    match azure::AzureBackend::new(azure_config) {
                        Ok(backend) => {
                            info!("Azure Blob Storage backend initialized");
                            Some(Arc::new(backend))
                        }
                        Err(e) => {
                            warn!(
                                "Failed to initialize Azure backend: {e} — operating in degraded mode"
                            );
                            None
                        }
                    }
                } else {
                    warn!("Azure backend selected but no Azure config provided");
                    None
                }
            }
            other => {
                warn!("Unknown storage backend: {other} — operating in degraded mode");
                None
            }
        };

        Self {
            backend,
            signed_url_expiry: Duration::from_secs(config.signed_url_expiry_seconds),
        }
    }

    pub async fn upload(&self, key: &str, data: Vec<u8>, content_type: &str) -> ArtemisResult<()> {
        let backend =
            self.backend
                .as_ref()
                .ok_or_else(|| crate::error::ArtemisError::StorageError {
                    message: "Storage backend not configured".to_string(),
                })?;
        backend.upload(key, data, content_type).await
    }

    pub async fn download(&self, key: &str) -> ArtemisResult<Vec<u8>> {
        let backend =
            self.backend
                .as_ref()
                .ok_or_else(|| crate::error::ArtemisError::StorageError {
                    message: "Storage backend not configured".to_string(),
                })?;
        backend.download(key).await
    }

    pub async fn delete(&self, key: &str) -> ArtemisResult<()> {
        let backend =
            self.backend
                .as_ref()
                .ok_or_else(|| crate::error::ArtemisError::StorageError {
                    message: "Storage backend not configured".to_string(),
                })?;
        backend.delete(key).await
    }

    pub async fn generate_signed_url(&self, key: &str) -> ArtemisResult<String> {
        let backend =
            self.backend
                .as_ref()
                .ok_or_else(|| crate::error::ArtemisError::StorageError {
                    message: "Storage backend not configured".to_string(),
                })?;
        backend
            .generate_signed_url(key, self.signed_url_expiry)
            .await
    }

    pub async fn health_check(&self) -> bool {
        match &self.backend {
            Some(b) => b.health_check().await,
            None => false,
        }
    }

    pub fn is_configured(&self) -> bool {
        self.backend.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_unconfigured_storage_client() {
        let config = StorageConfig {
            backend: "none".to_string(),
            signed_url_expiry_seconds: 3600,
            s3: None,
            azure: None,
        };
        let client = StorageClient::new(&config).await;
        assert!(!client.is_configured());
        assert!(!client.health_check().await);
    }

    #[tokio::test]
    async fn test_unconfigured_upload_fails() {
        let config = StorageConfig {
            backend: "none".to_string(),
            signed_url_expiry_seconds: 3600,
            s3: None,
            azure: None,
        };
        let client = StorageClient::new(&config).await;
        let result = client.upload("key", vec![], "text/plain").await;
        assert!(result.is_err());
    }
}
