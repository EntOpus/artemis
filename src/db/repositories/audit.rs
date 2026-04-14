use crate::db::models::AuditLogRow;
use crate::error::ArtemisResult;
use crate::models::AuditLog;
use crate::types::{PaginatedResponse, Pagination};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct AuditRepository {
    pool: PgPool,
}

impl AuditRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create_audit_log(
        &self,
        entity_type: &str,
        entity_id: Uuid,
        action: &str,
        user_id: &str,
        changes: &serde_json::Value,
    ) -> ArtemisResult<()> {
        sqlx::query(
            r#"
            INSERT INTO audit_logs (entity_type, entity_id, action, user_id, changes)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(entity_type)
        .bind(entity_id)
        .bind(action)
        .bind(user_id)
        .bind(changes)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_audit_logs(
        &self,
        entity_type: Option<&str>,
        entity_id: Option<Uuid>,
        pagination: &Pagination,
    ) -> ArtemisResult<PaginatedResponse<AuditLog>> {
        let (count_query, data_query) = match (entity_type, entity_id) {
            (Some(_), Some(_)) => (
                "SELECT COUNT(*) FROM audit_logs WHERE entity_type = $1 AND entity_id = $2",
                r#"
                SELECT id, entity_type, entity_id, action, user_id, changes, created_at
                FROM audit_logs
                WHERE entity_type = $1 AND entity_id = $2
                ORDER BY created_at DESC
                LIMIT $3 OFFSET $4
                "#,
            ),
            (Some(_), None) => (
                "SELECT COUNT(*) FROM audit_logs WHERE entity_type = $1",
                r#"
                SELECT id, entity_type, entity_id, action, user_id, changes, created_at
                FROM audit_logs
                WHERE entity_type = $1
                ORDER BY created_at DESC
                LIMIT $3 OFFSET $4
                "#,
            ),
            _ => (
                "SELECT COUNT(*) FROM audit_logs",
                r#"
                SELECT id, entity_type, entity_id, action, user_id, changes, created_at
                FROM audit_logs
                ORDER BY created_at DESC
                LIMIT $3 OFFSET $4
                "#,
            ),
        };

        let total_count: i64 = match (entity_type, entity_id) {
            (Some(et), Some(eid)) => {
                sqlx::query_scalar(count_query)
                    .bind(et)
                    .bind(eid)
                    .fetch_one(&self.pool)
                    .await?
            }
            (Some(et), None) => {
                sqlx::query_scalar(count_query)
                    .bind(et)
                    .fetch_one(&self.pool)
                    .await?
            }
            _ => {
                sqlx::query_scalar(count_query)
                    .fetch_one(&self.pool)
                    .await?
            }
        };

        let rows: Vec<AuditLogRow> = match (entity_type, entity_id) {
            (Some(et), Some(eid)) => {
                sqlx::query_as::<_, AuditLogRow>(data_query)
                    .bind(et)
                    .bind(eid)
                    .bind(pagination.limit as i64)
                    .bind(pagination.offset as i64)
                    .fetch_all(&self.pool)
                    .await?
            }
            (Some(et), None) => {
                sqlx::query_as::<_, AuditLogRow>(data_query)
                    .bind(et)
                    .bind(pagination.limit as i64)
                    .bind(pagination.offset as i64)
                    .fetch_all(&self.pool)
                    .await?
            }
            _ => {
                sqlx::query_as::<_, AuditLogRow>(data_query)
                    .bind(pagination.limit as i64)
                    .bind(pagination.offset as i64)
                    .fetch_all(&self.pool)
                    .await?
            }
        };

        let items: Vec<AuditLog> = rows.into_iter().map(Into::into).collect();
        let has_more = (pagination.offset as i64 + items.len() as i64) < total_count;

        Ok(PaginatedResponse {
            items,
            total_count,
            has_more,
        })
    }
}
