use async_trait::async_trait;
use azure_storage::StorageCredentials;
use azure_storage_blobs::prelude::*;
use std::time::Duration;
use tracing::error;

use crate::config::AzureConfig;
use crate::error::{ArtemisError, ArtemisResult};
use crate::storage::StorageBackend;

pub struct AzureBackend {
    container_client: ContainerClient,
}

impl AzureBackend {
    pub fn new(config: &AzureConfig) -> ArtemisResult<Self> {
        let credentials = if let Some(ref key) = config.account_key {
            StorageCredentials::access_key(&config.account_name, key.clone())
        } else {
            return Err(ArtemisError::StorageError {
                message: "Azure storage requires account_key".to_string(),
            });
        };

        let container_client = BlobServiceClient::new(&config.account_name, credentials)
            .container_client(&config.container_name);

        Ok(Self { container_client })
    }
}

#[async_trait]
impl StorageBackend for AzureBackend {
    async fn upload(&self, key: &str, data: Vec<u8>, content_type: &str) -> ArtemisResult<()> {
        let ct = content_type.to_string();
        self.container_client
            .blob_client(key)
            .put_block_blob(data)
            .content_type(ct)
            .await
            .map_err(|e| {
                error!("Azure upload failed for key {key}: {e}");
                ArtemisError::StorageError {
                    message: format!("Azure upload failed: {e}"),
                }
            })?;

        Ok(())
    }

    async fn download(&self, key: &str) -> ArtemisResult<Vec<u8>> {
        let response = self
            .container_client
            .blob_client(key)
            .get_content()
            .await
            .map_err(|e| {
                error!("Azure download failed for key {key}: {e}");
                ArtemisError::StorageError {
                    message: format!("Azure download failed: {e}"),
                }
            })?;

        Ok(response)
    }

    async fn delete(&self, key: &str) -> ArtemisResult<()> {
        self.container_client
            .blob_client(key)
            .delete()
            .await
            .map_err(|e| {
                error!("Azure delete failed for key {key}: {e}");
                ArtemisError::StorageError {
                    message: format!("Azure delete failed: {e}"),
                }
            })?;

        Ok(())
    }

    async fn generate_signed_url(&self, key: &str, _expiry: Duration) -> ArtemisResult<String> {
        // Azure SAS URL generation requires the storage account key.
        // TODO For now, return the direct blob URL (suitable for public containers
        // or when used behind an authenticating proxy).
        let url = self.container_client.blob_client(key).url().map_err(|e| {
            ArtemisError::StorageError {
                message: format!("Failed to generate Azure blob URL: {e}"),
            }
        })?;

        Ok(url.to_string())
    }

    async fn health_check(&self) -> bool {
        self.container_client.get_properties().await.is_ok()
    }
}
