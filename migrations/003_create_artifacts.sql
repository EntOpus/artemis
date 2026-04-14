-- Artemis: Artifacts table
CREATE TABLE artifacts (
    id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id           UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    name                 VARCHAR(255) NOT NULL,
    version              VARCHAR(100) NOT NULL,
    description          TEXT,
    lifecycle            VARCHAR(50) NOT NULL
                         CHECK (lifecycle IN ('early_access', 'beta', 'stable', 'deprecated')),
    file_name            VARCHAR(255) NOT NULL,
    file_size            BIGINT NOT NULL CHECK (file_size > 0),
    file_hash            VARCHAR(64) NOT NULL,
    content_type         VARCHAR(100) NOT NULL,
    storage_bucket       VARCHAR(255) NOT NULL,
    storage_key          VARCHAR(500) NOT NULL UNIQUE,
    release_date         TIMESTAMPTZ NOT NULL,
    end_of_support_date  TIMESTAMPTZ,
    release_notes_url    TEXT,
    metadata             JSONB NOT NULL DEFAULT '{}',
    license_slug         VARCHAR(255),
    created_by           VARCHAR(255) NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE(product_id, name, version)
);

CREATE INDEX idx_artifacts_product_id ON artifacts (product_id);
CREATE INDEX idx_artifacts_lifecycle ON artifacts (lifecycle);
CREATE INDEX idx_artifacts_name ON artifacts (name);
CREATE INDEX idx_artifacts_version ON artifacts (version);
CREATE INDEX idx_artifacts_created_at ON artifacts (created_at);
CREATE INDEX idx_artifacts_release_date ON artifacts (release_date);
CREATE INDEX idx_artifacts_file_hash ON artifacts (file_hash);
CREATE INDEX idx_artifacts_storage_key ON artifacts (storage_key);
CREATE INDEX idx_artifacts_created_by ON artifacts (created_by);
CREATE INDEX idx_artifacts_metadata ON artifacts USING GIN (metadata);
CREATE INDEX idx_artifacts_product_lifecycle ON artifacts (product_id, lifecycle);
CREATE INDEX idx_artifacts_product_name ON artifacts (product_id, name);
CREATE INDEX idx_artifacts_lifecycle_created_at ON artifacts (lifecycle, created_at DESC);

CREATE TRIGGER update_artifacts_updated_at
    BEFORE UPDATE ON artifacts
    FOR EACH ROW EXECUTE FUNCTION update_updated_at_column();

-- Lifecycle transition validation trigger function
-- Valid transitions:
--   early_access -> beta, stable
--   beta         -> stable, deprecated
--   stable       -> deprecated
--   deprecated   -> (terminal, no transitions allowed)
CREATE OR REPLACE FUNCTION validate_lifecycle_transition()
RETURNS TRIGGER AS $$
BEGIN
    IF OLD.lifecycle = NEW.lifecycle THEN
        RETURN NEW;
    END IF;

    IF OLD.lifecycle = 'early_access' AND NEW.lifecycle IN ('beta', 'stable') THEN
        RETURN NEW;
    ELSIF OLD.lifecycle = 'beta' AND NEW.lifecycle IN ('stable', 'deprecated') THEN
        RETURN NEW;
    ELSIF OLD.lifecycle = 'stable' AND NEW.lifecycle = 'deprecated' THEN
        RETURN NEW;
    ELSE
        RAISE EXCEPTION 'Invalid lifecycle transition from % to %', OLD.lifecycle, NEW.lifecycle;
    END IF;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER validate_artifacts_lifecycle_transition
    BEFORE UPDATE OF lifecycle ON artifacts
    FOR EACH ROW EXECUTE FUNCTION validate_lifecycle_transition();
