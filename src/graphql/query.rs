use async_graphql::*;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::AppState;
use crate::middleware::SubjectContext;
use crate::models::{
    Artifact, ArtifactDownloadCount, AuditLog, Product, ProductMetrics, SystemMetrics,
};
use crate::pactum_client::ConsentResult;

pub struct QueryRoot;

// --- GraphQL output types ---

#[derive(SimpleObject)]
pub struct GqlProduct {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub artifact_count: i64,
}

#[derive(SimpleObject)]
pub struct GqlArtifact {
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
    pub release_date: DateTime<Utc>,
    pub end_of_support_date: Option<DateTime<Utc>>,
    pub release_notes_url: Option<String>,
    pub metadata: serde_json::Value,
    pub license_slug: Option<String>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject)]
pub struct GqlAuditLog {
    pub id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub action: String,
    pub user_id: String,
    pub changes: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(SimpleObject)]
pub struct GqlProductConnection {
    pub items: Vec<GqlProduct>,
    pub total_count: i64,
    pub has_more: bool,
}

#[derive(SimpleObject)]
pub struct GqlArtifactConnection {
    pub items: Vec<GqlArtifact>,
    pub total_count: i64,
    pub has_more: bool,
}

#[derive(SimpleObject)]
pub struct GqlAuditLogConnection {
    pub items: Vec<GqlAuditLog>,
    pub total_count: i64,
    pub has_more: bool,
}

#[derive(SimpleObject)]
pub struct GqlDownloadUrlResult {
    pub url: Option<String>,
    pub status: String,
    pub expires_in_seconds: Option<i64>,
}

#[derive(SimpleObject)]
pub struct GqlSystemMetrics {
    pub total_downloads: i64,
    pub total_uploads: i64,
    pub total_storage_bytes: i64,
    pub active_artifacts: i64,
    pub products_total: i64,
}

#[derive(SimpleObject)]
pub struct GqlProductMetrics {
    pub product_id: Uuid,
    pub product_name: String,
    pub total_downloads: i64,
    pub total_uploads: i64,
    pub total_bytes_uploaded: i64,
    pub unique_users: i64,
    pub downloaded_artifacts: i64,
    pub last_activity: Option<DateTime<Utc>>,
}

#[derive(SimpleObject)]
pub struct GqlArtifactDownloadCount {
    pub artifact_id: Uuid,
    pub name: String,
    pub version: String,
    pub product_name: String,
    pub download_count: i64,
}

// --- Pagination and filter input types ---

#[derive(InputObject)]
pub struct PaginationInput {
    #[graphql(default = 50)]
    pub limit: i32,
    #[graphql(default = 0)]
    pub offset: i32,
}

#[derive(InputObject)]
pub struct ArtifactFilterInput {
    pub product_id: Option<Uuid>,
    pub lifecycle: Option<String>,
    pub name_contains: Option<String>,
    pub version_contains: Option<String>,
    pub created_after: Option<DateTime<Utc>>,
    pub created_before: Option<DateTime<Utc>>,
}

// --- From impls ---

impl From<Artifact> for GqlArtifact {
    fn from(a: Artifact) -> Self {
        Self {
            id: a.id,
            product_id: a.product_id,
            name: a.name,
            version: a.version,
            description: a.description,
            lifecycle: a.lifecycle,
            file_name: a.file_name,
            file_size: a.file_size,
            file_hash: a.file_hash,
            content_type: a.content_type,
            release_date: a.release_date,
            end_of_support_date: a.end_of_support_date,
            release_notes_url: a.release_notes_url,
            metadata: a.metadata,
            license_slug: a.license_slug,
            created_by: a.created_by,
            created_at: a.created_at,
            updated_at: a.updated_at,
        }
    }
}

impl From<AuditLog> for GqlAuditLog {
    fn from(a: AuditLog) -> Self {
        Self {
            id: a.id,
            entity_type: a.entity_type,
            entity_id: a.entity_id,
            action: a.action,
            user_id: a.user_id,
            changes: a.changes,
            created_at: a.created_at,
        }
    }
}

impl From<SystemMetrics> for GqlSystemMetrics {
    fn from(m: SystemMetrics) -> Self {
        Self {
            total_downloads: m.total_downloads,
            total_uploads: m.total_uploads,
            total_storage_bytes: m.total_storage_bytes,
            active_artifacts: m.active_artifacts,
            products_total: m.products_total,
        }
    }
}

impl From<ProductMetrics> for GqlProductMetrics {
    fn from(m: ProductMetrics) -> Self {
        Self {
            product_id: m.product_id,
            product_name: m.product_name,
            total_downloads: m.total_downloads,
            total_uploads: m.total_uploads,
            total_bytes_uploaded: m.total_bytes_uploaded,
            unique_users: m.unique_users,
            downloaded_artifacts: m.downloaded_artifacts,
            last_activity: m.last_activity,
        }
    }
}

impl From<ArtifactDownloadCount> for GqlArtifactDownloadCount {
    fn from(c: ArtifactDownloadCount) -> Self {
        Self {
            artifact_id: c.artifact_id,
            name: c.name,
            version: c.version,
            product_name: c.product_name,
            download_count: c.download_count,
        }
    }
}

// --- Helper: build GqlProduct with artifact_count ---

pub(crate) async fn build_gql_product(state: &AppState, product: Product) -> Result<GqlProduct> {
    let count_result = state
        .repos
        .artifacts()
        .list_by_product(
            product.id,
            &crate::types::Pagination {
                limit: 1,
                offset: 0,
            },
        )
        .await
        .map_err(|e| Error::new(e.to_string()))?;

    Ok(GqlProduct {
        id: product.id,
        name: product.name,
        description: product.description,
        created_at: product.created_at,
        updated_at: product.updated_at,
        artifact_count: count_result.total_count,
    })
}

// --- Query resolvers ---

#[Object]
impl QueryRoot {
    /// Get a single product by ID.
    async fn product(&self, ctx: &Context<'_>, id: Uuid) -> Result<Option<GqlProduct>> {
        let state = ctx.data::<AppState>()?;
        let product = state
            .repos
            .products()
            .get_by_id(id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        match product {
            None => Ok(None),
            Some(p) => Ok(Some(build_gql_product(state, p).await?)),
        }
    }

    /// Get a single product by name.
    async fn product_by_name(&self, ctx: &Context<'_>, name: String) -> Result<Option<GqlProduct>> {
        let state = ctx.data::<AppState>()?;
        let product = state
            .repos
            .products()
            .get_by_name(&name)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        match product {
            None => Ok(None),
            Some(p) => Ok(Some(build_gql_product(state, p).await?)),
        }
    }

    /// List products with pagination.
    async fn products(
        &self,
        ctx: &Context<'_>,
        #[graphql(default)] pagination: Option<PaginationInput>,
    ) -> Result<GqlProductConnection> {
        let state = ctx.data::<AppState>()?;
        let pagination = pagination.unwrap_or(PaginationInput {
            limit: 50,
            offset: 0,
        });
        let core_pagination = crate::types::Pagination {
            limit: pagination.limit,
            offset: pagination.offset,
        };

        let result = state
            .repos
            .products()
            .list(&core_pagination)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let mut items = Vec::with_capacity(result.items.len());
        for product in result.items {
            items.push(build_gql_product(state, product).await?);
        }

        Ok(GqlProductConnection {
            items,
            total_count: result.total_count,
            has_more: result.has_more,
        })
    }

    /// Get a single artifact by ID.
    async fn artifact(&self, ctx: &Context<'_>, id: Uuid) -> Result<Option<GqlArtifact>> {
        let state = ctx.data::<AppState>()?;
        let artifact = state
            .repos
            .artifacts()
            .get_by_id(id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        Ok(artifact.map(Into::into))
    }

    /// List artifacts with optional filtering and pagination.
    async fn artifacts(
        &self,
        ctx: &Context<'_>,
        filter: Option<ArtifactFilterInput>,
        #[graphql(default)] pagination: Option<PaginationInput>,
    ) -> Result<GqlArtifactConnection> {
        let state = ctx.data::<AppState>()?;
        let pagination = pagination.unwrap_or(PaginationInput {
            limit: 50,
            offset: 0,
        });
        let core_pagination = crate::types::Pagination {
            limit: pagination.limit,
            offset: pagination.offset,
        };

        let core_filter = match filter {
            Some(f) => crate::types::ArtifactFilter {
                product_id: f.product_id,
                lifecycle: f.lifecycle,
                name_contains: f.name_contains,
                version_contains: f.version_contains,
                created_after: f.created_after,
                created_before: f.created_before,
            },
            None => crate::types::ArtifactFilter::default(),
        };

        let result = state
            .repos
            .artifacts()
            .list(&core_filter, &core_pagination)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        Ok(GqlArtifactConnection {
            items: result.items.into_iter().map(Into::into).collect(),
            total_count: result.total_count,
            has_more: result.has_more,
        })
    }

    /// List artifacts belonging to a specific product.
    async fn artifacts_by_product(
        &self,
        ctx: &Context<'_>,
        product_id: Uuid,
        #[graphql(default)] pagination: Option<PaginationInput>,
    ) -> Result<GqlArtifactConnection> {
        let state = ctx.data::<AppState>()?;
        let pagination = pagination.unwrap_or(PaginationInput {
            limit: 50,
            offset: 0,
        });
        let core_pagination = crate::types::Pagination {
            limit: pagination.limit,
            offset: pagination.offset,
        };

        let result = state
            .repos
            .artifacts()
            .list_by_product(product_id, &core_pagination)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        Ok(GqlArtifactConnection {
            items: result.items.into_iter().map(Into::into).collect(),
            total_count: result.total_count,
            has_more: result.has_more,
        })
    }

    /// Get a signed download URL for an artifact.
    /// Checks consent via Pactum if a license_slug is set, then checks Keto permissions.
    async fn download_url(
        &self,
        ctx: &Context<'_>,
        artifact_id: Uuid,
    ) -> Result<GqlDownloadUrlResult> {
        let state = ctx.data::<AppState>()?;

        // 1. Load artifact from DB
        let artifact = state
            .repos
            .artifacts()
            .get_by_id(artifact_id)
            .await
            .map_err(|e| Error::new(e.to_string()))?
            .ok_or_else(|| Error::new(format!("Artifact not found: {artifact_id}")))?;

        // 2. If artifact has license_slug, check consent via Pactum
        if let Some(ref slug) = artifact.license_slug {
            let subject_id = ctx
                .data::<SubjectContext>()
                .map(|s| s.subject_id.as_str())
                .unwrap_or("anonymous");

            let consent = state.pactum.check_consent(subject_id, slug).await;
            if consent != ConsentResult::Active {
                return Err(Error::new(format!(
                    "Consent required for license '{}' on artifact {}",
                    slug, artifact_id
                )));
            }
        }

        // 3. Check Keto permission
        let subject_id = ctx
            .data::<SubjectContext>()
            .map(|s| s.subject_id.clone())
            .unwrap_or_else(|_| "anonymous".to_string());

        state
            .keto
            .require_permission(
                "artifact",
                &artifact_id.to_string(),
                "download",
                &subject_id,
            )
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        // 4. Generate signed URL from storage
        let url = state
            .storage
            .generate_signed_url(&artifact.storage_key)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        Ok(GqlDownloadUrlResult {
            url: Some(url),
            status: "ready".to_string(),
            expires_in_seconds: Some(state.config.storage.signed_url_expiry_seconds as i64),
        })
    }

    /// Get system-wide metrics.
    async fn system_metrics(&self, ctx: &Context<'_>) -> Result<GqlSystemMetrics> {
        let state = ctx.data::<AppState>()?;
        let metrics = state
            .repos
            .metrics()
            .get_system_metrics()
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        Ok(metrics.into())
    }

    /// Get metrics for a specific product.
    async fn product_metrics(
        &self,
        ctx: &Context<'_>,
        product_id: Uuid,
    ) -> Result<Option<GqlProductMetrics>> {
        let state = ctx.data::<AppState>()?;
        let metrics = state
            .repos
            .metrics()
            .get_product_metrics(product_id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        Ok(metrics.map(Into::into))
    }

    /// Get the top downloaded artifacts.
    async fn top_downloaded_artifacts(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 10)] limit: i32,
    ) -> Result<Vec<GqlArtifactDownloadCount>> {
        let state = ctx.data::<AppState>()?;
        let counts = state
            .repos
            .metrics()
            .get_top_downloaded(limit)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        Ok(counts.into_iter().map(Into::into).collect())
    }

    /// Query audit logs. Requires artifact:*#manage permission.
    async fn audit_logs(
        &self,
        ctx: &Context<'_>,
        entity_type: Option<String>,
        entity_id: Option<Uuid>,
        #[graphql(default)] pagination: Option<PaginationInput>,
    ) -> Result<GqlAuditLogConnection> {
        let state = ctx.data::<AppState>()?;
        let subject = ctx
            .data::<SubjectContext>()
            .map_err(|_| Error::new("Authentication required"))?;

        state
            .keto
            .require_permission("artifact", "*", "manage", &subject.subject_id)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        let pagination = pagination.unwrap_or(PaginationInput {
            limit: 50,
            offset: 0,
        });
        let core_pagination = crate::types::Pagination {
            limit: pagination.limit,
            offset: pagination.offset,
        };

        let result = state
            .repos
            .audit()
            .get_audit_logs(entity_type.as_deref(), entity_id, &core_pagination)
            .await
            .map_err(|e| Error::new(e.to_string()))?;

        Ok(GqlAuditLogConnection {
            items: result.items.into_iter().map(Into::into).collect(),
            total_count: result.total_count,
            has_more: result.has_more,
        })
    }
}
