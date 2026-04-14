use axum::{
    Extension,
    extract::{Multipart, State},
    response::Json,
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::AppState;
use crate::error::ArtemisError;
use crate::middleware::SubjectContext;
use crate::platform_events::{EventResource, PlatformEvent};
use crate::types::AuditAction;

#[derive(Serialize)]
pub struct UploadResponse {
    pub artifact_id: Uuid,
    pub file_hash: String,
    pub file_size: i64,
}

pub async fn upload_handler(
    State(state): State<AppState>,
    subject: Extension<SubjectContext>,
    mut multipart: Multipart,
) -> Result<Json<UploadResponse>, ArtemisError> {
    // 1. Check Keto upload permission
    state
        .keto
        .require_permission("artifact", "*", "upload", &subject.subject_id)
        .await?;

    // 2. Parse multipart fields
    let mut file_data: Option<Vec<u8>> = None;
    let mut file_name: Option<String> = None;
    let mut content_type: Option<String> = None;
    let mut product_id: Option<Uuid> = None;
    let mut name: Option<String> = None;
    let mut version: Option<String> = None;
    let mut description: Option<String> = None;
    let mut lifecycle: Option<String> = None;
    let mut release_date: Option<DateTime<Utc>> = None;
    let mut end_of_support_date: Option<DateTime<Utc>> = None;
    let mut release_notes_url: Option<String> = None;
    let mut metadata: Option<serde_json::Value> = None;
    let mut license_slug: Option<String> = None;

    while let Some(field) =
        multipart
            .next_field()
            .await
            .map_err(|e| ArtemisError::ValidationError {
                message: format!("Failed to read multipart field: {e}"),
            })?
    {
        let field_name = field.name().unwrap_or("").to_string();

        match field_name.as_str() {
            "file" => {
                file_name = field.file_name().map(|s| s.to_string());
                content_type = field.content_type().map(|s| s.to_string());
                file_data = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| ArtemisError::ValidationError {
                            message: format!("Failed to read file data: {e}"),
                        })?
                        .to_vec(),
                );
            }
            "product_id" => {
                let val = field
                    .text()
                    .await
                    .map_err(|e| ArtemisError::ValidationError {
                        message: format!("Failed to read product_id: {e}"),
                    })?;
                product_id =
                    Some(
                        val.parse::<Uuid>()
                            .map_err(|e| ArtemisError::ValidationError {
                                message: format!("Invalid product_id UUID: {e}"),
                            })?,
                    );
            }
            "name" => {
                name = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| ArtemisError::ValidationError {
                            message: format!("Failed to read name: {e}"),
                        })?,
                );
            }
            "version" => {
                version = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| ArtemisError::ValidationError {
                            message: format!("Failed to read version: {e}"),
                        })?,
                );
            }
            "description" => {
                description =
                    Some(
                        field
                            .text()
                            .await
                            .map_err(|e| ArtemisError::ValidationError {
                                message: format!("Failed to read description: {e}"),
                            })?,
                    );
            }
            "lifecycle" => {
                lifecycle =
                    Some(
                        field
                            .text()
                            .await
                            .map_err(|e| ArtemisError::ValidationError {
                                message: format!("Failed to read lifecycle: {e}"),
                            })?,
                    );
            }
            "release_date" => {
                let val = field
                    .text()
                    .await
                    .map_err(|e| ArtemisError::ValidationError {
                        message: format!("Failed to read release_date: {e}"),
                    })?;
                release_date = Some(val.parse::<DateTime<Utc>>().map_err(|e| {
                    ArtemisError::ValidationError {
                        message: format!("Invalid release_date: {e}"),
                    }
                })?);
            }
            "end_of_support_date" => {
                let val = field
                    .text()
                    .await
                    .map_err(|e| ArtemisError::ValidationError {
                        message: format!("Failed to read end_of_support_date: {e}"),
                    })?;
                end_of_support_date = Some(val.parse::<DateTime<Utc>>().map_err(|e| {
                    ArtemisError::ValidationError {
                        message: format!("Invalid end_of_support_date: {e}"),
                    }
                })?);
            }
            "release_notes_url" => {
                release_notes_url =
                    Some(
                        field
                            .text()
                            .await
                            .map_err(|e| ArtemisError::ValidationError {
                                message: format!("Failed to read release_notes_url: {e}"),
                            })?,
                    );
            }
            "metadata" => {
                let val = field
                    .text()
                    .await
                    .map_err(|e| ArtemisError::ValidationError {
                        message: format!("Failed to read metadata: {e}"),
                    })?;
                metadata = Some(serde_json::from_str(&val).map_err(|e| {
                    ArtemisError::ValidationError {
                        message: format!("Invalid metadata JSON: {e}"),
                    }
                })?);
            }
            "license_slug" => {
                license_slug =
                    Some(
                        field
                            .text()
                            .await
                            .map_err(|e| ArtemisError::ValidationError {
                                message: format!("Failed to read license_slug: {e}"),
                            })?,
                    );
            }
            "content_type" => {
                content_type =
                    Some(
                        field
                            .text()
                            .await
                            .map_err(|e| ArtemisError::ValidationError {
                                message: format!("Failed to read content_type: {e}"),
                            })?,
                    );
            }
            _ => {}
        }
    }

    // 3. Validate required fields
    let file_data = file_data.ok_or_else(|| ArtemisError::ValidationError {
        message: "No file field in multipart upload".to_string(),
    })?;

    let product_id = product_id.ok_or_else(|| ArtemisError::ValidationError {
        message: "product_id is required".to_string(),
    })?;

    let name = name.ok_or_else(|| ArtemisError::ValidationError {
        message: "name is required".to_string(),
    })?;

    let version = version.ok_or_else(|| ArtemisError::ValidationError {
        message: "version is required".to_string(),
    })?;

    let lifecycle = lifecycle.unwrap_or_else(|| "early_access".to_string());
    let release_date = release_date.unwrap_or_else(Utc::now);
    let metadata = metadata.unwrap_or_else(|| serde_json::json!({}));
    let content_type = content_type.unwrap_or_else(|| "application/octet-stream".to_string());

    // 4. Validate product exists
    let _product = state
        .repos
        .products()
        .get_by_id(product_id)
        .await?
        .ok_or_else(|| ArtemisError::ProductNotFound {
            id: product_id.to_string(),
        })?;

    // 5. Check uniqueness: product_id + name + version
    let existing = state
        .repos
        .artifacts()
        .get_by_product_name_version(product_id, &name, &version)
        .await?;

    if existing.is_some() {
        return Err(ArtemisError::ArtifactAlreadyExists {
            product_id: product_id.to_string(),
            name,
            version,
        });
    }

    // 6. Validate file size
    let file_size = file_data.len() as u64;
    if file_size > state.config.upload.max_file_size {
        return Err(ArtemisError::FileTooLarge {
            size: file_size,
            limit: state.config.upload.max_file_size,
        });
    }

    // 7. Compute BLAKE3 hash
    let blake3_hash = blake3::hash(&file_data).to_hex().to_string();

    // 8. Build storage key
    let resolved_file_name = file_name.unwrap_or_else(|| format!("{}-{}", name, version));
    let storage_key = format!(
        "artifacts/{}/{}/{}/{}",
        product_id, name, version, resolved_file_name
    );

    // 9. Get bucket from config
    let bucket = state
        .config
        .storage
        .s3
        .as_ref()
        .map(|s| s.bucket.clone())
        .or_else(|| {
            state
                .config
                .storage
                .azure
                .as_ref()
                .map(|a| a.container_name.clone())
        })
        .unwrap_or_else(|| "artemis-artifacts".to_string());

    // 10. Upload to storage
    state
        .storage
        .upload(&storage_key, file_data.clone(), &content_type)
        .await?;

    // 11. Create artifact record in DB
    let artifact = state
        .repos
        .artifacts()
        .create(
            product_id,
            &name,
            &version,
            description.as_deref(),
            &lifecycle,
            &resolved_file_name,
            file_data.len() as i64,
            &blake3_hash,
            &content_type,
            &bucket,
            &storage_key,
            release_date,
            end_of_support_date,
            release_notes_url.as_deref(),
            &metadata,
            license_slug.as_deref(),
            &subject.subject_id,
        )
        .await?;

    // 12. Record upload metric (fire-and-forget)
    let repos = state.repos.clone();
    let pid = product_id;
    let aid = artifact.id;
    let uid = subject.subject_id.clone();
    let fsize = file_data.len() as i64;
    tokio::spawn(async move {
        let _ = repos
            .metrics()
            .record_upload(aid, pid, &uid, Some(fsize), None, None)
            .await;
    });

    // 13. Audit log (fire-and-forget)
    let repos = state.repos.clone();
    let audit_artifact_id = artifact.id;
    let audit_subject_id = subject.subject_id.clone();
    let audit_details = serde_json::json!({
        "filename": resolved_file_name,
        "file_size": file_data.len(),
        "blake3_hash": blake3_hash,
        "product_id": product_id.to_string(),
        "version": version,
        "lifecycle": lifecycle,
    });
    tokio::spawn(async move {
        let _ = repos
            .audit()
            .create_audit_log(
                "artifact",
                audit_artifact_id,
                &AuditAction::ArtifactUploaded.to_string(),
                &audit_subject_id,
                &audit_details,
            )
            .await;
    });

    // 14. Publish event: artemis.artifact.uploaded
    state
        .events
        .publish(&PlatformEvent::new(
            "artemis.artifact.uploaded",
            &subject.subject_id,
            EventResource {
                resource_type: "artifact".into(),
                resource_id: artifact.id.to_string(),
                resource_name: Some(format!("{} v{}", name, version)),
                resource_url: None,
            },
            serde_json::json!({
                "product_id": product_id.to_string(),
                "name": name,
                "version": version,
                "lifecycle": lifecycle,
                "blake3_hash": blake3_hash,
                "file_size": file_data.len(),
            }),
            None,
        ))
        .await;

    Ok(Json(UploadResponse {
        artifact_id: artifact.id,
        file_hash: artifact.file_hash,
        file_size: artifact.file_size,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upload_response_serialization() {
        let resp = UploadResponse {
            artifact_id: Uuid::new_v4(),
            file_hash: "a".repeat(64),
            file_size: 1024,
        };
        let json = serde_json::to_value(&resp).unwrap();
        assert!(json.get("artifact_id").is_some());
        assert!(json.get("file_hash").is_some());
        assert_eq!(json["file_size"], 1024);
    }

    #[test]
    fn test_upload_response_serde_roundtrip() {
        let id = Uuid::new_v4();
        let resp = UploadResponse {
            artifact_id: id,
            file_hash: "abc123".to_string(),
            file_size: 8_388_608,
        };
        let json = serde_json::to_string(&resp).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["artifact_id"], id.to_string());
        assert_eq!(value["file_hash"], "abc123");
        assert_eq!(value["file_size"], 8_388_608);
    }
}
