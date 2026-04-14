use async_trait::async_trait;
use std::time::Duration;
use tracing::error;

use crate::config::S3Config;
use crate::error::{ArtemisError, ArtemisResult};
use crate::storage::StorageBackend;

pub struct S3Backend {
    client: aws_sdk_s3::Client,
    bucket: String,
}

impl S3Backend {
    pub async fn new(config: &S3Config) -> ArtemisResult<Self> {
        let mut sdk_config_loader = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_config::Region::new(config.region.clone()));

        if let Some(ref endpoint) = config.endpoint {
            sdk_config_loader = sdk_config_loader.endpoint_url(endpoint);
        }

        if let (Some(key_id), Some(secret)) = (&config.access_key_id, &config.secret_access_key) {
            sdk_config_loader =
                sdk_config_loader.credentials_provider(aws_sdk_s3::config::Credentials::new(
                    key_id.clone(),
                    secret.clone(),
                    None,
                    None,
                    "artemis-static",
                ));
        }

        let sdk_config = sdk_config_loader.load().await;

        let mut s3_config_builder = aws_sdk_s3::config::Builder::from(&sdk_config);

        // Force path-style for MinIO and other S3-compatible backends
        if config.endpoint.is_some() {
            s3_config_builder = s3_config_builder.force_path_style(true);
        }

        let client = aws_sdk_s3::Client::from_conf(s3_config_builder.build());

        Ok(Self {
            client,
            bucket: config.bucket.clone(),
        })
    }
}

#[async_trait]
impl StorageBackend for S3Backend {
    async fn upload(&self, key: &str, data: Vec<u8>, content_type: &str) -> ArtemisResult<()> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(data.into())
            .content_type(content_type)
            .send()
            .await
            .map_err(|e| {
                error!("S3 upload failed for key {key}: {e}");
                ArtemisError::StorageError {
                    message: format!("S3 upload failed: {e}"),
                }
            })?;

        Ok(())
    }

    async fn download(&self, key: &str) -> ArtemisResult<Vec<u8>> {
        let resp = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|e| {
                error!("S3 download failed for key {key}: {e}");
                ArtemisError::StorageError {
                    message: format!("S3 download failed: {e}"),
                }
            })?;

        let bytes = resp.body.collect().await.map_err(|e| {
            error!("S3 download body read failed for key {key}: {e}");
            ArtemisError::StorageError {
                message: format!("S3 download body read failed: {e}"),
            }
        })?;

        Ok(bytes.into_bytes().to_vec())
    }

    async fn delete(&self, key: &str) -> ArtemisResult<()> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|e| {
                error!("S3 delete failed for key {key}: {e}");
                ArtemisError::StorageError {
                    message: format!("S3 delete failed: {e}"),
                }
            })?;

        Ok(())
    }

    async fn generate_signed_url(&self, key: &str, expiry: Duration) -> ArtemisResult<String> {
        let presigned = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .presigned(
                aws_sdk_s3::presigning::PresigningConfig::builder()
                    .expires_in(expiry)
                    .build()
                    .map_err(|e| ArtemisError::StorageError {
                        message: format!("Failed to build presign config: {e}"),
                    })?,
            )
            .await
            .map_err(|e| {
                error!("S3 presign failed for key {key}: {e}");
                ArtemisError::StorageError {
                    message: format!("S3 presign failed: {e}"),
                }
            })?;

        Ok(presigned.uri().to_string())
    }

    async fn health_check(&self) -> bool {
        self.client
            .head_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .is_ok()
    }
}
