-- Cutover state authority record for SQLite-to-PostgreSQL migration (Spec 006).
-- Owned by the migrator/provisioning schema; never writable by the runtime role.

CREATE TABLE migration_cutover_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    transfer_id TEXT NOT NULL CHECK (length(trim(transfer_id)) BETWEEN 1 AND 128),
    state TEXT NOT NULL CHECK (state IN ('preflight', 'imported', 'validated', 'writes_enabled')),
    source_fingerprint TEXT NOT NULL CHECK (length(source_fingerprint) = 64),
    mapping_fingerprint TEXT NOT NULL CHECK (length(mapping_fingerprint) = 64),
    source_schema_version BIGINT NOT NULL CHECK (source_schema_version >= 0),
    target_schema_version BIGINT NOT NULL CHECK (target_schema_version > 0),
    target_database TEXT NOT NULL CHECK (length(trim(target_database)) > 0),
    entity_summary_json TEXT NOT NULL,
    imported_at TEXT NOT NULL,
    validated_at TEXT,
    writes_enabled_at TEXT,
    operator_id TEXT,
    CHECK (
        state <> 'validated'
        OR validated_at IS NOT NULL
    ),
    CHECK (
        state <> 'writes_enabled'
        OR (
            validated_at IS NOT NULL
            AND writes_enabled_at IS NOT NULL
            AND operator_id IS NOT NULL
            AND length(trim(operator_id)) > 0
        )
    )
);

CREATE FUNCTION prevent_migration_cutover_regression() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.state = 'writes_enabled' THEN
        RAISE EXCEPTION 'migration cutover already promoted to writes_enabled' USING ERRCODE = '23514';
    END IF;
    IF NEW.source_fingerprint <> OLD.source_fingerprint OR NEW.transfer_id <> OLD.transfer_id THEN
        RAISE EXCEPTION 'migration cutover identity cannot be overwritten' USING ERRCODE = '23514';
    END IF;
    IF OLD.state = 'validated' AND NEW.state IN ('preflight', 'imported') THEN
        RAISE EXCEPTION 'migration cutover state cannot regress' USING ERRCODE = '23514';
    END IF;
    IF OLD.state = 'imported' AND NEW.state = 'preflight' THEN
        RAISE EXCEPTION 'migration cutover state cannot regress' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER migration_cutover_state_guard
    BEFORE UPDATE ON migration_cutover_state
    FOR EACH ROW EXECUTE FUNCTION prevent_migration_cutover_regression();

CREATE FUNCTION prevent_migration_cutover_delete() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'migration_cutover_state cannot be deleted' USING ERRCODE = '23514';
END;
$$;

CREATE TRIGGER migration_cutover_state_no_delete
    BEFORE DELETE ON migration_cutover_state
    FOR EACH ROW EXECUTE FUNCTION prevent_migration_cutover_delete();
