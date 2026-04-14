use crate::db::models::ArtifactRow;
use crate::error::ArtemisResult;
use crate::models::Artifact;
use crate::types::{ArtifactFilter, PaginatedResponse, Pagination};
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct ArtifactRepository {
    pool: PgPool,
}

impl ArtifactRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create(
        &self,
        product_id: Uuid,
        name: &str,
        version: &str,
        description: Option<&str>,
        lifecycle: &str,
        file_name: &str,
        file_size: i64,
        file_hash: &str,
        content_type: &str,
        storage_bucket: &str,
        storage_key: &str,
        release_date: DateTime<Utc>,
        end_of_support_date: Option<DateTime<Utc>>,
        release_notes_url: Option<&str>,
        metadata: &serde_json::Value,
        license_slug: Option<&str>,
        created_by: &str,
    ) -> ArtemisResult<Artifact> {
        let row = sqlx::query_as::<_, ArtifactRow>(
            r#"
            INSERT INTO artifacts (
                product_id, name, version, description, lifecycle,
                file_name, file_size, file_hash, content_type,
                storage_bucket, storage_key, release_date, end_of_support_date,
                release_notes_url, metadata, license_slug, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
            RETURNING *
            "#,
        )
        .bind(product_id)
        .bind(name)
        .bind(version)
        .bind(description)
        .bind(lifecycle)
        .bind(file_name)
        .bind(file_size)
        .bind(file_hash)
        .bind(content_type)
        .bind(storage_bucket)
        .bind(storage_key)
        .bind(release_date)
        .bind(end_of_support_date)
        .bind(release_notes_url)
        .bind(metadata)
        .bind(license_slug)
        .bind(created_by)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn get_by_id(&self, id: Uuid) -> ArtemisResult<Option<Artifact>> {
        let row = sqlx::query_as::<_, ArtifactRow>("SELECT * FROM artifacts WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        Ok(row.map(Into::into))
    }

    pub async fn get_by_product_name_version(
        &self,
        product_id: Uuid,
        name: &str,
        version: &str,
    ) -> ArtemisResult<Option<Artifact>> {
        let row = sqlx::query_as::<_, ArtifactRow>(
            "SELECT * FROM artifacts WHERE product_id = $1 AND name = $2 AND version = $3",
        )
        .bind(product_id)
        .bind(name)
        .bind(version)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Into::into))
    }

    pub async fn get_by_hash(&self, file_hash: &str) -> ArtemisResult<Option<Artifact>> {
        let row = sqlx::query_as::<_, ArtifactRow>("SELECT * FROM artifacts WHERE file_hash = $1")
            .bind(file_hash)
            .fetch_optional(&self.pool)
            .await?;

        Ok(row.map(Into::into))
    }

    pub async fn update_lifecycle(&self, id: Uuid, lifecycle: &str) -> ArtemisResult<Artifact> {
        let row = sqlx::query_as::<_, ArtifactRow>(
            r#"
            UPDATE artifacts SET lifecycle = $2
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(lifecycle)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn update_metadata(
        &self,
        id: Uuid,
        metadata: &serde_json::Value,
    ) -> ArtemisResult<Artifact> {
        let row = sqlx::query_as::<_, ArtifactRow>(
            r#"
            UPDATE artifacts SET metadata = $2
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(metadata)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn update_description(
        &self,
        id: Uuid,
        description: Option<&str>,
    ) -> ArtemisResult<Artifact> {
        let row = sqlx::query_as::<_, ArtifactRow>(
            r#"
            UPDATE artifacts SET description = $2
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(description)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn set_license_slug(
        &self,
        id: Uuid,
        license_slug: Option<&str>,
    ) -> ArtemisResult<Artifact> {
        let row = sqlx::query_as::<_, ArtifactRow>(
            r#"
            UPDATE artifacts SET license_slug = $2
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(license_slug)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    pub async fn delete(&self, id: Uuid) -> ArtemisResult<bool> {
        let result = sqlx::query("DELETE FROM artifacts WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn list(
        &self,
        filter: &ArtifactFilter,
        pagination: &Pagination,
    ) -> ArtemisResult<PaginatedResponse<Artifact>> {
        let mut conditions = Vec::new();
        let mut param_index = 0u32;

        if filter.product_id.is_some() {
            param_index += 1;
            conditions.push(format!("product_id = ${param_index}"));
        }
        if filter.lifecycle.is_some() {
            param_index += 1;
            conditions.push(format!("lifecycle = ${param_index}"));
        }
        if filter.name_contains.is_some() {
            param_index += 1;
            conditions.push(format!("name ILIKE ${param_index}"));
        }
        if filter.version_contains.is_some() {
            param_index += 1;
            conditions.push(format!("version ILIKE ${param_index}"));
        }
        if filter.created_after.is_some() {
            param_index += 1;
            conditions.push(format!("created_at >= ${param_index}"));
        }
        if filter.created_before.is_some() {
            param_index += 1;
            conditions.push(format!("created_at <= ${param_index}"));
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conditions.join(" AND "))
        };

        let count_sql = format!("SELECT COUNT(*) FROM artifacts {where_clause}");
        let data_sql = format!(
            "SELECT * FROM artifacts {where_clause} ORDER BY created_at DESC LIMIT ${} OFFSET ${}",
            param_index + 1,
            param_index + 2
        );

        let total_count: i64 = {
            let mut q = sqlx::query_scalar::<_, i64>(&count_sql);
            if let Some(ref product_id) = filter.product_id {
                q = q.bind(product_id);
            }
            if let Some(ref lifecycle) = filter.lifecycle {
                q = q.bind(lifecycle);
            }
            if let Some(ref name_contains) = filter.name_contains {
                q = q.bind(format!("%{name_contains}%"));
            }
            if let Some(ref version_contains) = filter.version_contains {
                q = q.bind(format!("%{version_contains}%"));
            }
            if let Some(ref created_after) = filter.created_after {
                q = q.bind(created_after);
            }
            if let Some(ref created_before) = filter.created_before {
                q = q.bind(created_before);
            }
            q.fetch_one(&self.pool).await?
        };

        let rows: Vec<ArtifactRow> = {
            let mut q = sqlx::query_as::<_, ArtifactRow>(&data_sql);
            if let Some(ref product_id) = filter.product_id {
                q = q.bind(product_id);
            }
            if let Some(ref lifecycle) = filter.lifecycle {
                q = q.bind(lifecycle);
            }
            if let Some(ref name_contains) = filter.name_contains {
                q = q.bind(format!("%{name_contains}%"));
            }
            if let Some(ref version_contains) = filter.version_contains {
                q = q.bind(format!("%{version_contains}%"));
            }
            if let Some(ref created_after) = filter.created_after {
                q = q.bind(created_after);
            }
            if let Some(ref created_before) = filter.created_before {
                q = q.bind(created_before);
            }
            q = q
                .bind(pagination.limit as i64)
                .bind(pagination.offset as i64);
            q.fetch_all(&self.pool).await?
        };

        let items: Vec<Artifact> = rows.into_iter().map(Into::into).collect();
        let has_more = (pagination.offset as i64 + items.len() as i64) < total_count;

        Ok(PaginatedResponse {
            items,
            total_count,
            has_more,
        })
    }

    pub async fn list_by_product(
        &self,
        product_id: Uuid,
        pagination: &Pagination,
    ) -> ArtemisResult<PaginatedResponse<Artifact>> {
        let total_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM artifacts WHERE product_id = $1")
                .bind(product_id)
                .fetch_one(&self.pool)
                .await?;

        let rows: Vec<ArtifactRow> = sqlx::query_as::<_, ArtifactRow>(
            r#"
            SELECT * FROM artifacts
            WHERE product_id = $1
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(product_id)
        .bind(pagination.limit as i64)
        .bind(pagination.offset as i64)
        .fetch_all(&self.pool)
        .await?;

        let items: Vec<Artifact> = rows.into_iter().map(Into::into).collect();
        let has_more = (pagination.offset as i64 + items.len() as i64) < total_count;

        Ok(PaginatedResponse {
            items,
            total_count,
            has_more,
        })
    }

    pub async fn count_by_lifecycle(
        &self,
        product_id: Option<Uuid>,
    ) -> ArtemisResult<Vec<(String, i64)>> {
        let rows: Vec<(String, i64)> = match product_id {
            Some(pid) => {
                sqlx::query_as(
                    r#"
                    SELECT lifecycle, COUNT(*) as count
                    FROM artifacts
                    WHERE product_id = $1
                    GROUP BY lifecycle
                    ORDER BY lifecycle
                    "#,
                )
                .bind(pid)
                .fetch_all(&self.pool)
                .await?
            }
            None => {
                sqlx::query_as(
                    r#"
                    SELECT lifecycle, COUNT(*) as count
                    FROM artifacts
                    GROUP BY lifecycle
                    ORDER BY lifecycle
                    "#,
                )
                .fetch_all(&self.pool)
                .await?
            }
        };

        Ok(rows)
    }
}
