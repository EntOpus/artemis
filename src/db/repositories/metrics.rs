use crate::error::{ArtemisError, ArtemisResult};
use crate::models::{ArtifactDownloadCount, ProductMetrics, SystemMetrics};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct MetricsRepository {
    pool: PgPool,
}

impl MetricsRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn record_download(
        &self,
        artifact_id: Uuid,
        product_id: Uuid,
        user_id: &str,
        file_size: Option<i64>,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) -> ArtemisResult<()> {
        sqlx::query(
            r#"
            INSERT INTO metrics (artifact_id, product_id, user_id, action, file_size, ip_address, user_agent)
            VALUES ($1, $2, $3, 'download', $4, $5::INET, $6)
            "#,
        )
        .bind(artifact_id)
        .bind(product_id)
        .bind(user_id)
        .bind(file_size)
        .bind(ip_address)
        .bind(user_agent)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn record_upload(
        &self,
        artifact_id: Uuid,
        product_id: Uuid,
        user_id: &str,
        file_size: Option<i64>,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) -> ArtemisResult<()> {
        sqlx::query(
            r#"
            INSERT INTO metrics (artifact_id, product_id, user_id, action, file_size, ip_address, user_agent)
            VALUES ($1, $2, $3, 'upload', $4, $5::INET, $6)
            "#,
        )
        .bind(artifact_id)
        .bind(product_id)
        .bind(user_id)
        .bind(file_size)
        .bind(ip_address)
        .bind(user_agent)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_system_metrics(&self) -> ArtemisResult<SystemMetrics> {
        let total_downloads: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM metrics WHERE action = 'download'")
                .fetch_one(&self.pool)
                .await?;

        let total_uploads: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM metrics WHERE action = 'upload'")
                .fetch_one(&self.pool)
                .await?;

        let total_storage_bytes: i64 =
            sqlx::query_scalar("SELECT COALESCE(SUM(file_size), 0) FROM artifacts")
                .fetch_one(&self.pool)
                .await?;

        let active_artifacts: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM artifacts WHERE lifecycle != 'deprecated'")
                .fetch_one(&self.pool)
                .await?;

        let products_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
            .fetch_one(&self.pool)
            .await?;

        Ok(SystemMetrics {
            total_downloads,
            total_uploads,
            total_storage_bytes,
            active_artifacts,
            products_total,
        })
    }

    pub async fn get_product_metrics(
        &self,
        product_id: Uuid,
    ) -> ArtemisResult<Option<ProductMetrics>> {
        // Try materialized view first, fall back to direct queries
        let row: Option<ProductMetrics> = sqlx::query_as::<_, ProductMetricsRow>(
            r#"
            SELECT product_id, product_name, total_downloads, total_uploads,
                   total_bytes_uploaded, unique_users, downloaded_artifacts, last_activity
            FROM metrics_summary
            WHERE product_id = $1
            "#,
        )
        .bind(product_id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .map(Into::into);

        if row.is_some() {
            return Ok(row);
        }

        // Fall back to direct queries
        let product_name: Option<String> =
            sqlx::query_scalar("SELECT name FROM products WHERE id = $1")
                .bind(product_id)
                .fetch_optional(&self.pool)
                .await?;

        let product_name = match product_name {
            Some(name) => name,
            None => return Ok(None),
        };

        let total_downloads: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM metrics WHERE product_id = $1 AND action = 'download'",
        )
        .bind(product_id)
        .fetch_one(&self.pool)
        .await?;

        let total_uploads: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM metrics WHERE product_id = $1 AND action = 'upload'",
        )
        .bind(product_id)
        .fetch_one(&self.pool)
        .await?;

        let total_bytes_uploaded: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(file_size), 0) FROM metrics WHERE product_id = $1 AND action = 'upload'",
        )
        .bind(product_id)
        .fetch_one(&self.pool)
        .await?;

        let unique_users: i64 =
            sqlx::query_scalar("SELECT COUNT(DISTINCT user_id) FROM metrics WHERE product_id = $1")
                .bind(product_id)
                .fetch_one(&self.pool)
                .await?;

        let downloaded_artifacts: i64 = sqlx::query_scalar(
            "SELECT COUNT(DISTINCT artifact_id) FROM metrics WHERE product_id = $1 AND action = 'download'",
        )
        .bind(product_id)
        .fetch_one(&self.pool)
        .await?;

        let last_activity: Option<chrono::DateTime<chrono::Utc>> =
            sqlx::query_scalar("SELECT MAX(timestamp) FROM metrics WHERE product_id = $1")
                .bind(product_id)
                .fetch_one(&self.pool)
                .await?;

        Ok(Some(ProductMetrics {
            product_id,
            product_name,
            total_downloads,
            total_uploads,
            total_bytes_uploaded,
            unique_users,
            downloaded_artifacts,
            last_activity,
        }))
    }

    pub async fn get_artifact_download_count(&self, artifact_id: Uuid) -> ArtemisResult<i64> {
        let count: i64 = sqlx::query_scalar("SELECT get_artifact_download_count($1)")
            .bind(artifact_id)
            .fetch_one(&self.pool)
            .await?;

        Ok(count)
    }

    pub async fn get_top_downloaded(
        &self,
        limit: i32,
    ) -> ArtemisResult<Vec<ArtifactDownloadCount>> {
        let rows: Vec<ArtifactDownloadCountRow> = sqlx::query_as::<_, ArtifactDownloadCountRow>(
            r#"
            SELECT artifact_id, artifact_name as name, artifact_version as version,
                   product_name, download_count
            FROM get_top_downloaded_artifacts($1)
            "#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn refresh_metrics_summary(&self) -> ArtemisResult<()> {
        sqlx::query("REFRESH MATERIALIZED VIEW CONCURRENTLY metrics_summary")
            .execute(&self.pool)
            .await
            .map_err(|e| ArtemisError::DatabaseError {
                message: format!("Failed to refresh metrics_summary: {}", e),
            })?;

        Ok(())
    }
}

// Internal row types for metrics queries

#[derive(Debug, Clone, sqlx::FromRow)]
struct ProductMetricsRow {
    pub product_id: Uuid,
    pub product_name: String,
    pub total_downloads: i64,
    pub total_uploads: i64,
    pub total_bytes_uploaded: i64,
    pub unique_users: i64,
    pub downloaded_artifacts: i64,
    pub last_activity: Option<chrono::DateTime<chrono::Utc>>,
}

impl From<ProductMetricsRow> for ProductMetrics {
    fn from(row: ProductMetricsRow) -> Self {
        Self {
            product_id: row.product_id,
            product_name: row.product_name,
            total_downloads: row.total_downloads,
            total_uploads: row.total_uploads,
            total_bytes_uploaded: row.total_bytes_uploaded,
            unique_users: row.unique_users,
            downloaded_artifacts: row.downloaded_artifacts,
            last_activity: row.last_activity,
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct ArtifactDownloadCountRow {
    pub artifact_id: Uuid,
    pub name: String,
    pub version: String,
    pub product_name: String,
    pub download_count: i64,
}

impl From<ArtifactDownloadCountRow> for ArtifactDownloadCount {
    fn from(row: ArtifactDownloadCountRow) -> Self {
        Self {
            artifact_id: row.artifact_id,
            name: row.name,
            version: row.version,
            product_name: row.product_name,
            download_count: row.download_count,
        }
    }
}
