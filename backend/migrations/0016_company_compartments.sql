CREATE TABLE company_permission_managers (
    user_id TEXT PRIMARY KEY REFERENCES users(id),
    designated_at TEXT NOT NULL,
    designation_ref TEXT NOT NULL CHECK(
        length(designation_ref) BETWEEN 1 AND 128 AND instr(designation_ref, char(0)) = 0
    ),
    active INTEGER NOT NULL CHECK(active IN (0, 1))
) STRICT;

CREATE TABLE company_compartments (
    id TEXT PRIMARY KEY,
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    company_id TEXT NOT NULL CHECK(
        length(company_id) BETWEEN 1 AND 128 AND instr(company_id, char(0)) = 0
        AND company_id NOT GLOB '*[^A-Za-z0-9._:-]*'
    ),
    display_name TEXT NOT NULL CHECK(length(trim(display_name)) > 0),
    created_at TEXT NOT NULL,
    UNIQUE(wiki_id, company_id)
) STRICT;

CREATE TABLE company_permissions (
    id TEXT PRIMARY KEY,
    subject_kind TEXT NOT NULL CHECK(subject_kind IN ('user', 'agent')),
    subject_id TEXT NOT NULL CHECK(
        length(subject_id) BETWEEN 1 AND 128 AND instr(subject_id, char(0)) = 0
    ),
    wiki_id TEXT NOT NULL,
    company_id TEXT NOT NULL,
    project_id TEXT REFERENCES projects(id),
    action TEXT NOT NULL CHECK(action IN ('read', 'write', 'export', 'receive')),
    purpose TEXT,
    granted_by TEXT NOT NULL REFERENCES users(id),
    granted_at INTEGER NOT NULL CHECK(granted_at > 0),
    expires_at INTEGER,
    revoked_at INTEGER,
    FOREIGN KEY(wiki_id, company_id) REFERENCES company_compartments(wiki_id, company_id),
    CHECK(action NOT IN ('export', 'receive') OR (purpose IS NOT NULL AND length(trim(purpose)) > 0)),
    CHECK(expires_at IS NULL OR expires_at > granted_at),
    CHECK(revoked_at IS NULL OR revoked_at >= granted_at)
) STRICT;

CREATE INDEX company_permissions_lookup
    ON company_permissions(subject_kind, subject_id, wiki_id, company_id, action);

CREATE TABLE company_fragments (
    id TEXT PRIMARY KEY,
    wiki_id TEXT NOT NULL,
    company_id TEXT NOT NULL,
    project_id TEXT REFERENCES projects(id),
    record_id TEXT NOT NULL REFERENCES records(id),
    revision_id TEXT NOT NULL REFERENCES revisions(id),
    projected_text TEXT NOT NULL CHECK(length(trim(projected_text)) > 0),
    projection_hash TEXT NOT NULL CHECK(length(projection_hash) = 64),
    classification TEXT NOT NULL CHECK(classification = 'enterprise_llmwiki'),
    created_by TEXT NOT NULL,
    created_at TEXT NOT NULL,
    FOREIGN KEY(wiki_id, company_id) REFERENCES company_compartments(wiki_id, company_id)
) STRICT;

CREATE INDEX company_fragments_scope ON company_fragments(wiki_id, company_id, project_id);

CREATE TRIGGER company_fragment_scope_insert BEFORE INSERT ON company_fragments
WHEN NOT EXISTS (
    SELECT 1 FROM records r
    JOIN revisions v ON v.record_id = r.id
    WHERE r.id = NEW.record_id
      AND r.wiki_id = NEW.wiki_id
      AND v.id = NEW.revision_id
)
BEGIN SELECT RAISE(ABORT, 'company fragment record/revision mismatch'); END;

CREATE TABLE nexus_exchange_decisions (
    id TEXT PRIMARY KEY,
    request_id TEXT NOT NULL UNIQUE,
    context_id TEXT NOT NULL,
    requester_agent_id TEXT NOT NULL REFERENCES agents(id),
    origin_wiki_id TEXT NOT NULL REFERENCES wikis(id),
    recipient_agent_id TEXT NOT NULL REFERENCES agents(id),
    company_id TEXT NOT NULL,
    project_id TEXT REFERENCES projects(id),
    purpose TEXT NOT NULL CHECK(length(trim(purpose)) > 0),
    allowed_fragment_ids TEXT NOT NULL CHECK(
        CASE WHEN json_valid(allowed_fragment_ids) THEN json_type(allowed_fragment_ids) = 'array'
             AND json_array_length(allowed_fragment_ids) > 0 ELSE 0 END
    ),
    manifest_hash TEXT NOT NULL CHECK(length(manifest_hash) = 64),
    authority_ref TEXT NOT NULL CHECK(length(trim(authority_ref)) > 0),
    decided_at INTEGER NOT NULL CHECK(decided_at > 0),
    expires_at INTEGER NOT NULL CHECK(expires_at > decided_at),
    revoked_at INTEGER,
    FOREIGN KEY(origin_wiki_id, company_id) REFERENCES company_compartments(wiki_id, company_id)
) STRICT;

CREATE TABLE nexus_deliveries (
    id TEXT PRIMARY KEY,
    request_id TEXT NOT NULL UNIQUE REFERENCES nexus_exchange_decisions(request_id),
    context_id TEXT NOT NULL,
    decision_id TEXT NOT NULL REFERENCES nexus_exchange_decisions(id),
    recipient_agent_id TEXT NOT NULL REFERENCES agents(id),
    manifest_hash TEXT NOT NULL CHECK(length(manifest_hash) = 64),
    state TEXT NOT NULL CHECK(state IN ('pending', 'awaiting_receipt', 'confirmed', 'denied', 'indeterminate')),
    receipt_event_id TEXT,
    receipt_conversation_ref TEXT,
    receipt_signature_ref TEXT,
    confirmed_at INTEGER,
    updated_at INTEGER NOT NULL CHECK(updated_at > 0),
    CHECK(
        state != 'confirmed'
        OR (
            receipt_event_id IS NOT NULL
            AND receipt_conversation_ref IS NOT NULL
            AND receipt_signature_ref IS NOT NULL
            AND confirmed_at IS NOT NULL
        )
    )
) STRICT;
