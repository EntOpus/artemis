-- Artemis: Metrics table
CREATE TABLE metrics (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    artifact_id     UUID REFERENCES artifacts(id) ON DELETE CASCADE,
    product_id      UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    user_id         VARCHAR(255) NOT NULL,
    action          VARCHAR(50) NOT NULL
                    CHECK (action IN ('download', 'upload')),
    file_size       BIGINT,
    timestamp       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    ip_address      INET,
    user_agent      TEXT
);

CREATE INDEX idx_metrics_artifact_id ON metrics (artifact_id);
CREATE INDEX idx_metrics_product_id ON metrics (product_id);
CREATE INDEX idx_metrics_user_id ON metrics (user_id);
CREATE INDEX idx_metrics_action ON metrics (action);
CREATE INDEX idx_metrics_timestamp ON metrics (timestamp);
CREATE INDEX idx_metrics_downloads ON metrics (artifact_id, timestamp) WHERE action = 'download';
CREATE INDEX idx_metrics_uploads ON metrics (artifact_id, timestamp) WHERE action = 'upload';
CREATE INDEX idx_metrics_product_action ON metrics (product_id, action);
CREATE INDEX idx_metrics_artifact_action ON metrics (artifact_id, action);

-- Materialized view for aggregated metrics per product
CREATE MATERIALIZED VIEW metrics_summary AS
SELECT
    m.product_id,
    p.name AS product_name,
    COUNT(*) FILTER (WHERE m.action = 'download') AS total_downloads,
    COUNT(*) FILTER (WHERE m.action = 'upload') AS total_uploads,
    COALESCE(SUM(m.file_size) FILTER (WHERE m.action = 'upload'), 0) AS total_bytes_uploaded,
    COUNT(DISTINCT m.user_id) AS unique_users,
    COUNT(DISTINCT m.artifact_id) FILTER (WHERE m.action = 'download') AS downloaded_artifacts,
    MAX(m.timestamp) AS last_activity
FROM metrics m
JOIN products p ON m.product_id = p.id
GROUP BY m.product_id, p.name;

CREATE UNIQUE INDEX idx_metrics_summary_product_id ON metrics_summary (product_id);

-- Refresh the metrics_summary materialized view concurrently
CREATE OR REPLACE FUNCTION refresh_metrics_summary()
RETURNS VOID AS $$
BEGIN
    REFRESH MATERIALIZED VIEW CONCURRENTLY metrics_summary;
END;
$$ LANGUAGE plpgsql;

-- Get the total download count for a specific artifact
CREATE OR REPLACE FUNCTION get_artifact_download_count(artifact_uuid UUID)
RETURNS BIGINT AS $$
DECLARE
    download_count BIGINT;
BEGIN
    SELECT COUNT(*) INTO download_count
    FROM metrics
    WHERE artifact_id = artifact_uuid AND action = 'download';
    RETURN download_count;
END;
$$ LANGUAGE plpgsql;

-- Get the top downloaded artifacts across all products
CREATE OR REPLACE FUNCTION get_top_downloaded_artifacts(result_limit INTEGER DEFAULT 10)
RETURNS TABLE(
    artifact_id UUID,
    artifact_name VARCHAR,
    artifact_version VARCHAR,
    product_name VARCHAR,
    download_count BIGINT
) AS $$
BEGIN
    RETURN QUERY
    SELECT
        a.id AS artifact_id,
        a.name AS artifact_name,
        a.version AS artifact_version,
        p.name AS product_name,
        COUNT(*) AS download_count
    FROM metrics m
    JOIN artifacts a ON m.artifact_id = a.id
    JOIN products p ON a.product_id = p.id
    WHERE m.action = 'download'
    GROUP BY a.id, a.name, a.version, p.name
    ORDER BY download_count DESC
    LIMIT result_limit;
END;
$$ LANGUAGE plpgsql;

-- Delete metrics older than the retention period, return count of deleted rows
CREATE OR REPLACE FUNCTION cleanup_old_metrics(retention_days INTEGER DEFAULT 730)
RETURNS BIGINT AS $$
DECLARE
    deleted_count BIGINT;
BEGIN
    DELETE FROM metrics
    WHERE timestamp < NOW() - (retention_days || ' days')::INTERVAL;
    GET DIAGNOSTICS deleted_count = ROW_COUNT;
    RETURN deleted_count;
END;
$$ LANGUAGE plpgsql;
