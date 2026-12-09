-- Semantic search profiles, durable indexing jobs, exact-cosine pgvector embeddings,
-- and shared dual-channel activation control (Spec 006 US3).
-- Never stores duplicated text in `semantic_embeddings`, and defaults to disabled (`enabled = false`).

CREATE TABLE semantic_profiles (
    profile_id TEXT PRIMARY KEY CHECK (
        length(profile_id) BETWEEN 1 AND 128
        AND profile_id COLLATE "C" !~ '[^A-Za-z0-9._:-]'
    ),
    model_name TEXT NOT NULL CHECK (length(trim(model_name)) BETWEEN 1 AND 256),
    model_revision TEXT NOT NULL CHECK (length(trim(model_revision)) BETWEEN 1 AND 128),
    model_digest TEXT NOT NULL CHECK (length(model_digest) = 64),
    dimension INTEGER NOT NULL CHECK (dimension = 384),
    segmenter_version TEXT NOT NULL CHECK (length(trim(segmenter_version)) BETWEEN 1 AND 64),
    max_tokens INTEGER NOT NULL CHECK (max_tokens > 0 AND max_tokens <= 512),
    created_at TEXT NOT NULL
);

CREATE TABLE semantic_index_jobs (
    record_id TEXT NOT NULL REFERENCES records(id),
    revision_id TEXT NOT NULL REFERENCES revisions(id),
    profile_id TEXT NOT NULL REFERENCES semantic_profiles(profile_id),
    state TEXT NOT NULL CHECK (state IN ('pending', 'running', 'ready', 'failed', 'cancelled')),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    next_attempt_at BIGINT NOT NULL DEFAULT 0 CHECK (next_attempt_at >= 0),
    lease_expires_at BIGINT,
    error_code TEXT CHECK (
        error_code IS NULL OR (
            length(error_code) BETWEEN 1 AND 64
            AND error_code COLLATE "C" !~ '[^a-z0-9_]'
        )
    ),
    updated_at TEXT NOT NULL,
    PRIMARY KEY (revision_id, profile_id),
    FOREIGN KEY (record_id, revision_id) REFERENCES revisions(record_id, id)
);

CREATE INDEX semantic_index_jobs_claim
    ON semantic_index_jobs(profile_id, state, next_attempt_at, lease_expires_at);

CREATE INDEX semantic_index_jobs_record
    ON semantic_index_jobs(record_id, profile_id, state);

CREATE TABLE semantic_embeddings (
    record_id TEXT NOT NULL REFERENCES records(id),
    revision_id TEXT NOT NULL REFERENCES revisions(id),
    profile_id TEXT NOT NULL REFERENCES semantic_profiles(profile_id),
    chunk_index INTEGER NOT NULL CHECK (chunk_index >= 0),
    embedding vector(384) NOT NULL,
    PRIMARY KEY (revision_id, profile_id, chunk_index),
    FOREIGN KEY (record_id, revision_id) REFERENCES revisions(record_id, id)
);

CREATE INDEX semantic_embeddings_lookup
    ON semantic_embeddings(profile_id, revision_id, record_id);

-- Relational filter indexes to accelerate pre-filtered exact cosine search.
CREATE INDEX records_semantic_web_scope
    ON records(wiki_id, state, head_revision_id, id);

CREATE INDEX records_semantic_insight_scope
    ON records(wiki_id, client_id, project_id, state, head_revision_id, id);

-- Single deployment activation control governing BOTH web and agent semantic search channels.
-- Disabled by default; restoring an environment never enables semantic search implicitly.
CREATE TABLE semantic_activation_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    enabled BOOLEAN NOT NULL DEFAULT false,
    active_profile_id TEXT REFERENCES semantic_profiles(profile_id),
    artifact_digest TEXT CHECK (artifact_digest IS NULL OR length(artifact_digest) = 64),
    evidence_verified BOOLEAN NOT NULL DEFAULT false,
    web_channel_verified BOOLEAN NOT NULL DEFAULT false,
    agent_channel_verified BOOLEAN NOT NULL DEFAULT false,
    updated_by TEXT REFERENCES users(id),
    updated_at TEXT NOT NULL,
    CHECK (
        NOT enabled OR (
            active_profile_id IS NOT NULL
            AND artifact_digest IS NOT NULL
            AND evidence_verified = true
            AND web_channel_verified = true
            AND agent_channel_verified = true
        )
    )
);

INSERT INTO semantic_activation_state (
    id, enabled, active_profile_id, artifact_digest,
    evidence_verified, web_channel_verified, agent_channel_verified,
    updated_by, updated_at
)
VALUES (1, false, NULL, NULL, false, false, false, NULL, '2026-12-08T00:00:00Z');
