ALTER TABLE agents
    ADD COLUMN connection_type TEXT NOT NULL DEFAULT 'a2a'
    CHECK(connection_type IN ('a2a', 'cli', 'foundry'));

ALTER TABLE agents
    ADD COLUMN ready_url TEXT
    CHECK(ready_url IS NULL OR (length(trim(ready_url)) BETWEEN 1 AND 512 AND instr(ready_url, char(0)) = 0));

ALTER TABLE agents
    ADD COLUMN nexus_status TEXT NOT NULL DEFAULT 'active'
    CHECK(nexus_status IN ('active', 'unavailable', 'revoked', 'absent'));

ALTER TABLE agents
    ADD COLUMN source_origin TEXT NOT NULL DEFAULT 'local_seed'
    CHECK(source_origin IN ('local_seed', 'sipi_nexus'));

ALTER TABLE agents
    ADD COLUMN last_detected_at TEXT;

CREATE INDEX agents_nexus_origin_status
    ON agents(source_origin, nexus_status, id);

CREATE TABLE nexus_detection_config (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    nexus_root_path TEXT NOT NULL CHECK(
        length(trim(nexus_root_path)) BETWEEN 1 AND 512 AND instr(nexus_root_path, char(0)) = 0
    ),
    nexus_data_dir TEXT CHECK(
        nexus_data_dir IS NULL OR (length(trim(nexus_data_dir)) BETWEEN 1 AND 512 AND instr(nexus_data_dir, char(0)) = 0)
    ),
    resolved_registry_path TEXT,
    last_detected_at TEXT,
    last_status TEXT NOT NULL CHECK(last_status IN ('unconfigured', 'ok', 'error')),
    last_error_code TEXT,
    last_summary_added INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_added >= 0),
    last_summary_updated INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_updated >= 0),
    last_summary_revoked INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_revoked >= 0),
    last_summary_total INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_total >= 0),
    updated_by TEXT REFERENCES users(id),
    updated_at TEXT NOT NULL
) STRICT;
