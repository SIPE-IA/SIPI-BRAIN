CREATE TABLE users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE CHECK (length(trim(username)) > 0),
    password_hash TEXT NOT NULL,
    active BOOLEAN NOT NULL DEFAULT true,
    role TEXT NOT NULL CHECK (role IN ('admin', 'programmer'))
);

CREATE TABLE agents (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    active BOOLEAN NOT NULL DEFAULT true
);

CREATE TABLE wikis (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL UNIQUE REFERENCES agents(id),
    name TEXT NOT NULL
);

CREATE TABLE wiki_assignments (
    user_id TEXT NOT NULL REFERENCES users(id),
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    assigned_by TEXT NOT NULL REFERENCES users(id),
    assigned_at TEXT NOT NULL,
    PRIMARY KEY (user_id, wiki_id)
);

CREATE TABLE clients (
    id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL
);

CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    client_id TEXT REFERENCES clients(id),
    UNIQUE (id, client_id)
);

CREATE TABLE records (
    id TEXT PRIMARY KEY,
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    kind TEXT NOT NULL CHECK (kind IN ('prompt', 'decision', 'note', 'rfd')),
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    project_id TEXT REFERENCES projects(id),
    client_id TEXT REFERENCES clients(id),
    head_revision_id TEXT NOT NULL,
    generation INTEGER NOT NULL CHECK (generation > 0),
    state TEXT NOT NULL CHECK (state IN ('active', 'conflicted')),
    CHECK (kind <> 'rfd' OR project_id IS NOT NULL),
    FOREIGN KEY (project_id, client_id) REFERENCES projects (id, client_id)
);

CREATE INDEX records_by_wiki ON records (wiki_id, id);

CREATE TABLE revisions (
    id TEXT PRIMARY KEY,
    record_id TEXT NOT NULL REFERENCES records(id),
    parent_revision_id TEXT REFERENCES revisions(id),
    body_markdown TEXT NOT NULL,
    author_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    epistemic_kind TEXT NOT NULL CHECK (epistemic_kind IN ('verified_fact', 'decision', 'assumption')),
    UNIQUE (record_id, id)
);

-- A record and its first revision can be inserted together, but a foreign head cannot commit.
ALTER TABLE records
    ADD CONSTRAINT records_head_revision_scope
    FOREIGN KEY (id, head_revision_id) REFERENCES revisions (record_id, id)
    DEFERRABLE INITIALLY DEFERRED;

CREATE TABLE record_submissions (
    author_id TEXT NOT NULL REFERENCES users(id),
    submission_id TEXT NOT NULL,
    payload_hash TEXT NOT NULL,
    record_id TEXT NOT NULL REFERENCES records(id),
    PRIMARY KEY (author_id, submission_id)
);
