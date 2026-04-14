use axum::{
    Extension,
    extract::{Path, State},
    response::{IntoResponse, Redirect, Response},
};
use uuid::Uuid;

use crate::AppState;
use crate::error::ArtemisError;
use crate::middleware::SubjectContext;
use crate::pactum_client::ConsentResult;
use crate::platform_events::{EventResource, PlatformEvent};
use crate::types::AuditAction;

pub async fn download_handler(
    State(state): State<AppState>,
    subject: Option<Extension<SubjectContext>>,
    Path(artifact_id): Path<Uuid>,
) -> Result<Response, ArtemisError> {
    // 1. Load artifact from DB
    let artifact = state
        .repos
        .artifacts()
        .get_by_id(artifact_id)
        .await?
        .ok_or_else(|| ArtemisError::ArtifactNotFound {
            id: artifact_id.to_string(),
        })?;

    // 2. If artifact has license_slug, check Pactum consent
    if let Some(ref slug) = artifact.license_slug {
        let subject_id = subject
            .as_ref()
            .map(|s| s.subject_id.as_str())
            .unwrap_or("anonymous");
        let consent = state.pactum.check_consent(subject_id, slug).await;
        if consent != ConsentResult::Active {
            return Err(ArtemisError::ConsentRequired {
                license_slug: slug.clone(),
                artifact_id: artifact_id.to_string(),
            });
        }
    }

    // 3. Check Keto download permission
    let subject_id = subject
        .as_ref()
        .map(|s| s.subject_id.as_str())
        .unwrap_or("anonymous");
    state
        .keto
        .require_permission("artifact", &artifact_id.to_string(), "download", subject_id)
        .await?;

    // 4. Generate signed URL
    let url = state
        .storage
        .generate_signed_url(&artifact.storage_key)
        .await?;

    // 5. Record download metric (fire-and-forget)
    let repos = state.repos.clone();
    let aid = artifact.id;
    let pid = artifact.product_id;
    let uid = subject_id.to_string();
    let fsize = artifact.file_size;
    tokio::spawn(async move {
        let _ = repos
            .metrics()
            .record_download(aid, pid, &uid, Some(fsize), None, None)
            .await;
    });

    // 6. Audit log (fire-and-forget)
    let repos = state.repos.clone();
    let audit_artifact_id = artifact.id;
    let audit_subject_id = subject_id.to_string();
    let audit_details = serde_json::json!({
        "artifact_name": artifact.name,
        "artifact_version": artifact.version,
        "product_id": artifact.product_id.to_string(),
        "file_name": artifact.file_name,
    });
    let event_name = artifact.name.clone();
    let event_version = artifact.version.clone();
    tokio::spawn(async move {
        let _ = repos
            .audit()
            .create_audit_log(
                "artifact",
                audit_artifact_id,
                &AuditAction::ArtifactDownloaded.to_string(),
                &audit_subject_id,
                &audit_details,
            )
            .await;
    });

    // 7. Publish event: artemis.artifact.downloaded
    state
        .events
        .publish(&PlatformEvent::new(
            "artemis.artifact.downloaded",
            subject_id,
            EventResource {
                resource_type: "artifact".into(),
                resource_id: artifact.id.to_string(),
                resource_name: Some(format!("{} v{}", event_name, event_version)),
                resource_url: None,
            },
            serde_json::json!({
                "product_id": artifact.product_id.to_string(),
                "name": event_name,
                "version": event_version,
            }),
            None,
        ))
        .await;

    // 8. Redirect 302 to signed URL
    Ok(Redirect::temporary(&url).into_response())
}
