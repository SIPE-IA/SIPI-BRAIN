-- Additive persistence for Spec 005 HU3 (human project read permission),
-- HU4 (pending questions, decision disputes, revision idempotency), and HU5 usage review.

CREATE TABLE insight_human_project_permissions (
    user_id TEXT NOT NULL REFERENCES users(id),
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    client_id TEXT NOT NULL REFERENCES clients(id),
    project_id TEXT NOT NULL REFERENCES projects(id),
    granted_by TEXT NOT NULL REFERENCES users(id),
    granted_at TEXT NOT NULL,
    revoked_at TEXT,
    active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0, 1)),
    PRIMARY KEY (user_id, wiki_id, client_id, project_id)
) STRICT;

CREATE TRIGGER insight_human_perm_project_client_insert
BEFORE INSERT ON insight_human_project_permissions
WHEN NOT EXISTS (
    SELECT 1 FROM projects WHERE id = NEW.project_id AND client_id = NEW.client_id
)
BEGIN
    SELECT RAISE(ABORT, 'human project permission client/project mismatch');
END;

CREATE TRIGGER insight_human_perm_manager_insert
BEFORE INSERT ON insight_human_project_permissions
WHEN NOT EXISTS (
    SELECT 1 FROM company_permission_managers m
    JOIN users u ON u.id = m.user_id
    WHERE m.user_id = NEW.granted_by AND m.active = 1 AND u.active = 1
)
BEGIN
    SELECT RAISE(ABORT, 'human project permission requires designated manager');
END;

CREATE TABLE insight_pending_questions (
    id TEXT PRIMARY KEY CHECK(length(trim(id)) > 0),
    task_id TEXT NOT NULL REFERENCES insight_tasks(id),
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    client_id TEXT NOT NULL REFERENCES clients(id),
    project_id TEXT NOT NULL REFERENCES projects(id),
    author_id TEXT NOT NULL REFERENCES users(id),
    submission_id TEXT NOT NULL CHECK(length(trim(submission_id)) > 0),
    payload_hash TEXT NOT NULL CHECK(length(payload_hash) = 64),
    question_text TEXT NOT NULL CHECK(length(trim(question_text)) BETWEEN 1 AND 1000),
    origin_ref TEXT NOT NULL CHECK(length(trim(origin_ref)) BETWEEN 1 AND 256),
    created_at TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending' CHECK(state IN ('pending', 'resolved')),
    UNIQUE (author_id, submission_id)
) STRICT;

CREATE INDEX insight_pending_questions_scope
    ON insight_pending_questions(wiki_id, client_id, project_id, state, id);

CREATE TABLE insight_decision_disputes (
    id TEXT PRIMARY KEY CHECK(length(trim(id)) > 0),
    record_id TEXT NOT NULL REFERENCES records(id),
    disputed_revision_id TEXT NOT NULL REFERENCES revisions(id),
    task_id TEXT NOT NULL REFERENCES insight_tasks(id),
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    client_id TEXT NOT NULL REFERENCES clients(id),
    project_id TEXT NOT NULL REFERENCES projects(id),
    author_id TEXT NOT NULL REFERENCES users(id),
    submission_id TEXT NOT NULL CHECK(length(trim(submission_id)) > 0),
    payload_hash TEXT NOT NULL CHECK(length(payload_hash) = 64),
    original_source_ids TEXT NOT NULL CHECK(
        CASE WHEN json_valid(original_source_ids) THEN json_type(original_source_ids) = 'array'
             AND json_array_length(original_source_ids) > 0 ELSE 0 END
    ),
    contradicting_source_ids TEXT NOT NULL CHECK(
        CASE WHEN json_valid(contradicting_source_ids) THEN json_type(contradicting_source_ids) = 'array'
             AND json_array_length(contradicting_source_ids) > 0 ELSE 0 END
    ),
    note TEXT NOT NULL CHECK(length(trim(note)) BETWEEN 1 AND 2000),
    created_at TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'open' CHECK(state IN ('open', 'resolved')),
    UNIQUE (author_id, submission_id)
) STRICT;

CREATE INDEX insight_decision_disputes_scope
    ON insight_decision_disputes(wiki_id, client_id, project_id, state, id);

CREATE TABLE insight_revision_submissions (
    author_id TEXT NOT NULL REFERENCES users(id),
    submission_id TEXT NOT NULL CHECK(length(trim(submission_id)) > 0),
    payload_hash TEXT NOT NULL CHECK(length(payload_hash) = 64),
    record_id TEXT NOT NULL REFERENCES records(id),
    outcome TEXT NOT NULL CHECK(outcome IN ('revision_confirmed', 'dispute_recorded')),
    revision_id TEXT REFERENCES revisions(id),
    dispute_id TEXT REFERENCES insight_decision_disputes(id),
    task_id TEXT NOT NULL REFERENCES insight_tasks(id),
    PRIMARY KEY (author_id, submission_id)
) STRICT;
