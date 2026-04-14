use async_graphql::*;
use tracing::error;
use uuid::Uuid;

use crate::AppState;
use crate::graphql::query::{GqlArtifact, GqlProduct, build_gql_product};
use crate::middleware::SubjectContext;
use crate::platform_events::{EventResource, PlatformEvent};
use crate::types::AuditAction;

pub struct MutationRoot;

// --- Input types ---

#[derive(InputObject)]
pub struct CreateProductInput {
    pub name: String,
    pub description: Option<String>,
}

#[derive(InputObject)]
pub struct UpdateProductInput {
    pub id: Uuid,
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(InputObject)]
pub struct UpdateArtifactLifecycleInput {
    pub id: Uuid,
    pub lifecycle: String,
}

#[derive(InputObject)]
pub struct UpdateArtifactMetadataInput {
    pub id: Uuid,
    pub metadata: serde_json::Value,
}

#[derive(InputObject)]
pub struct UpdateArtifactDescriptionInput {
    pub id: Uuid,
    pub description: Option<String>,
}

#[derive(InputObject)]
pub struct SetArtifactLicenseSlugInput {
    pub id: Uuid,
    pub license_slug: Option<String>,
}

// --- Helper ---

fn get_subject(ctx: &Context<'_>) -> Result<SubjectContext> {
    ctx.data::<SubjectContext>()
        .cloned()
        .map_err(|_| Error::new("Authentication required: X-Subject-Id header missing"))
}

#[Object]
impl MutationRoot {
    /// Create a new product.
    async fn create_product(
        &self,
        ctx: &Context<'_>,
        input: CreateProductInput,
    ) -> Result<GqlProduct> {
        let state = ctx.data::<AppState>()?;
        let subject = get_subject(ctx)?;

        state
            .keto
            .require_permission("product", "*", "create", &subject.subject_id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let product = state
            .repos
            .products()
            .create(&input.name, input.description.as_deref())
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        if let Err(e) = state
            .repos
            .audit()
            .create_audit_log(
                "product",
                product.id,
                &AuditAction::ProductCreated.to_string(),
                &subject.subject_id,
                &serde_json::json!({
                    "name": product.name,
                    "description": product.description,
                }),
            )
            .await
        {
            error!(entity_type = "product", entity_id = %product.id, "Failed to write audit log: {e}");
        }

        state
            .events
            .publish(&PlatformEvent::new(
                "artemis.product.created",
                &subject.subject_id,
                EventResource {
                    resource_type: "product".into(),
                    resource_id: product.id.to_string(),
                    resource_name: Some(product.name.clone()),
                    resource_url: None,
                },
                serde_json::json!({}),
                None,
            ))
            .await;

        build_gql_product(state, product).await
    }

    /// Update an existing product.
    async fn update_product(
        &self,
        ctx: &Context<'_>,
        input: UpdateProductInput,
    ) -> Result<GqlProduct> {
        let state = ctx.data::<AppState>()?;
        let subject = get_subject(ctx)?;

        state
            .keto
            .require_permission(
                "product",
                &input.id.to_string(),
                "edit",
                &subject.subject_id,
            )
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let product = state
            .repos
            .products()
            .update(
                input.id,
                input.name.as_deref(),
                Some(input.description.as_deref()),
            )
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        if let Err(e) = state
            .repos
            .audit()
            .create_audit_log(
                "product",
                product.id,
                &AuditAction::ProductUpdated.to_string(),
                &subject.subject_id,
                &serde_json::json!({
                    "name": input.name,
                    "description": input.description,
                }),
            )
            .await
        {
            error!(entity_type = "product", entity_id = %product.id, "Failed to write audit log: {e}");
        }

        state
            .events
            .publish(&PlatformEvent::new(
                "artemis.product.updated",
                &subject.subject_id,
                EventResource {
                    resource_type: "product".into(),
                    resource_id: product.id.to_string(),
                    resource_name: Some(product.name.clone()),
                    resource_url: None,
                },
                serde_json::json!({}),
                None,
            ))
            .await;

        build_gql_product(state, product).await
    }

    /// Delete a product and cascade-delete its artifacts.
    async fn delete_product(&self, ctx: &Context<'_>, id: Uuid) -> Result<bool> {
        let state = ctx.data::<AppState>()?;
        let subject = get_subject(ctx)?;

        state
            .keto
            .require_permission("product", &id.to_string(), "manage", &subject.subject_id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let product = state
            .repos
            .products()
            .get_by_id(id)
            .await
            .map_err(|e| Error::new(e.to_string()))?
            .ok_or_else(|| Error::new(format!("Product not found: {id}")))?;

        let deleted = state
            .repos
            .products()
            .delete(id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        if deleted {
            if let Err(e) = state
                .repos
                .audit()
                .create_audit_log(
                    "product",
                    id,
                    &AuditAction::ProductDeleted.to_string(),
                    &subject.subject_id,
                    &serde_json::json!({"name": product.name}),
                )
                .await
            {
                error!(entity_type = "product", entity_id = %id, "Failed to write audit log: {e}");
            }

            state
                .events
                .publish(&PlatformEvent::new(
                    "artemis.product.deleted",
                    &subject.subject_id,
                    EventResource {
                        resource_type: "product".into(),
                        resource_id: id.to_string(),
                        resource_name: Some(product.name),
                        resource_url: None,
                    },
                    serde_json::json!({}),
                    None,
                ))
                .await;
        }

        Ok(deleted)
    }

    /// Update the lifecycle status of an artifact.
    async fn update_artifact_lifecycle(
        &self,
        ctx: &Context<'_>,
        input: UpdateArtifactLifecycleInput,
    ) -> Result<GqlArtifact> {
        let state = ctx.data::<AppState>()?;
        let subject = get_subject(ctx)?;

        state
            .keto
            .require_permission(
                "artifact",
                &input.id.to_string(),
                "edit",
                &subject.subject_id,
            )
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let artifact = state
            .repos
            .artifacts()
            .update_lifecycle(input.id, &input.lifecycle)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        if let Err(e) = state
            .repos
            .audit()
            .create_audit_log(
                "artifact",
                input.id,
                &AuditAction::ArtifactLifecycleChanged.to_string(),
                &subject.subject_id,
                &serde_json::json!({"lifecycle": input.lifecycle}),
            )
            .await
        {
            error!(entity_type = "artifact", entity_id = %input.id, "Failed to write audit log: {e}");
        }

        state
            .events
            .publish(&PlatformEvent::new(
                "artemis.artifact.lifecycle_changed",
                &subject.subject_id,
                EventResource {
                    resource_type: "artifact".into(),
                    resource_id: input.id.to_string(),
                    resource_name: Some(artifact.name.clone()),
                    resource_url: None,
                },
                serde_json::json!({"lifecycle": artifact.lifecycle}),
                None,
            ))
            .await;

        Ok(artifact.into())
    }

    /// Update the metadata JSON of an artifact.
    async fn update_artifact_metadata(
        &self,
        ctx: &Context<'_>,
        input: UpdateArtifactMetadataInput,
    ) -> Result<GqlArtifact> {
        let state = ctx.data::<AppState>()?;
        let subject = get_subject(ctx)?;

        state
            .keto
            .require_permission(
                "artifact",
                &input.id.to_string(),
                "edit",
                &subject.subject_id,
            )
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let artifact = state
            .repos
            .artifacts()
            .update_metadata(input.id, &input.metadata)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        if let Err(e) = state
            .repos
            .audit()
            .create_audit_log(
                "artifact",
                input.id,
                &AuditAction::ArtifactUpdated.to_string(),
                &subject.subject_id,
                &serde_json::json!({"metadata": input.metadata}),
            )
            .await
        {
            error!(entity_type = "artifact", entity_id = %input.id, "Failed to write audit log: {e}");
        }

        state
            .events
            .publish(&PlatformEvent::new(
                "artemis.artifact.metadata_updated",
                &subject.subject_id,
                EventResource {
                    resource_type: "artifact".into(),
                    resource_id: input.id.to_string(),
                    resource_name: Some(artifact.name.clone()),
                    resource_url: None,
                },
                serde_json::json!({}),
                None,
            ))
            .await;

        Ok(artifact.into())
    }

    /// Update the description of an artifact.
    async fn update_artifact_description(
        &self,
        ctx: &Context<'_>,
        input: UpdateArtifactDescriptionInput,
    ) -> Result<GqlArtifact> {
        let state = ctx.data::<AppState>()?;
        let subject = get_subject(ctx)?;

        state
            .keto
            .require_permission(
                "artifact",
                &input.id.to_string(),
                "edit",
                &subject.subject_id,
            )
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let artifact = state
            .repos
            .artifacts()
            .update_description(input.id, input.description.as_deref())
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        if let Err(e) = state
            .repos
            .audit()
            .create_audit_log(
                "artifact",
                input.id,
                &AuditAction::ArtifactUpdated.to_string(),
                &subject.subject_id,
                &serde_json::json!({"description": input.description}),
            )
            .await
        {
            error!(entity_type = "artifact", entity_id = %input.id, "Failed to write audit log: {e}");
        }

        state
            .events
            .publish(&PlatformEvent::new(
                "artemis.artifact.description_updated",
                &subject.subject_id,
                EventResource {
                    resource_type: "artifact".into(),
                    resource_id: input.id.to_string(),
                    resource_name: Some(artifact.name.clone()),
                    resource_url: None,
                },
                serde_json::json!({"description": artifact.description}),
                None,
            ))
            .await;

        Ok(artifact.into())
    }

    /// Set or clear the license slug on an artifact.
    async fn set_artifact_license_slug(
        &self,
        ctx: &Context<'_>,
        input: SetArtifactLicenseSlugInput,
    ) -> Result<GqlArtifact> {
        let state = ctx.data::<AppState>()?;
        let subject = get_subject(ctx)?;

        state
            .keto
            .require_permission(
                "artifact",
                &input.id.to_string(),
                "edit",
                &subject.subject_id,
            )
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let artifact = state
            .repos
            .artifacts()
            .set_license_slug(input.id, input.license_slug.as_deref())
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        if let Err(e) = state
            .repos
            .audit()
            .create_audit_log(
                "artifact",
                input.id,
                &AuditAction::ArtifactUpdated.to_string(),
                &subject.subject_id,
                &serde_json::json!({"license_slug": input.license_slug}),
            )
            .await
        {
            error!(entity_type = "artifact", entity_id = %input.id, "Failed to write audit log: {e}");
        }

        state
            .events
            .publish(&PlatformEvent::new(
                "artemis.artifact.license_set",
                &subject.subject_id,
                EventResource {
                    resource_type: "artifact".into(),
                    resource_id: input.id.to_string(),
                    resource_name: Some(artifact.name.clone()),
                    resource_url: None,
                },
                serde_json::json!({"license_slug": artifact.license_slug}),
                None,
            ))
            .await;

        Ok(artifact.into())
    }

    /// Delete an artifact from storage and database.
    async fn delete_artifact(&self, ctx: &Context<'_>, id: Uuid) -> Result<bool> {
        let state = ctx.data::<AppState>()?;
        let subject = get_subject(ctx)?;

        state
            .keto
            .require_permission("artifact", &id.to_string(), "manage", &subject.subject_id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        // Load artifact first to get storage_key
        let artifact = state
            .repos
            .artifacts()
            .get_by_id(id)
            .await
            .map_err(|e| Error::new(e.to_string()))?
            .ok_or_else(|| Error::new(format!("Artifact not found: {id}")))?;

        // Delete from storage (log error but continue to DB deletion)
        if let Err(e) = state.storage.delete(&artifact.storage_key).await {
            error!(artifact_id = %id, storage_key = %artifact.storage_key, "Failed to delete artifact from storage: {e}");
        }

        // Delete from database
        let deleted = state
            .repos
            .artifacts()
            .delete(id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        if deleted {
            if let Err(e) = state
                .repos
                .audit()
                .create_audit_log(
                    "artifact",
                    id,
                    &AuditAction::ArtifactDeleted.to_string(),
                    &subject.subject_id,
                    &serde_json::json!({
                        "name": artifact.name,
                        "version": artifact.version,
                        "file_name": artifact.file_name,
                    }),
                )
                .await
            {
                error!(entity_type = "artifact", entity_id = %id, "Failed to write audit log: {e}");
            }

            state
                .events
                .publish(&PlatformEvent::new(
                    "artemis.artifact.deleted",
                    &subject.subject_id,
                    EventResource {
                        resource_type: "artifact".into(),
                        resource_id: id.to_string(),
                        resource_name: Some(artifact.name),
                        resource_url: None,
                    },
                    serde_json::json!({
                        "version": artifact.version,
                        "product_id": artifact.product_id,
                    }),
                    None,
                ))
                .await;
        }

        Ok(deleted)
    }
}
