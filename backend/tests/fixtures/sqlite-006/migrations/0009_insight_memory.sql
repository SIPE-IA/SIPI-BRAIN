CREATE TABLE insight_principals (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id),
    author_id TEXT NOT NULL UNIQUE REFERENCES users(id)
);
CREATE TRIGGER insight_author_inactive BEFORE INSERT ON insight_principals
WHEN NOT EXISTS (SELECT 1 FROM users WHERE id=NEW.author_id AND active=0 AND role='programmer')
BEGIN SELECT RAISE(ABORT,'technical author must be inactive'); END;
CREATE TRIGGER insight_author_no_reassign BEFORE UPDATE ON insight_principals
BEGIN SELECT RAISE(ABORT,'technical author binding is immutable'); END;
CREATE TRIGGER insight_author_no_activate BEFORE UPDATE OF active ON users
WHEN NEW.active=1 AND EXISTS (SELECT 1 FROM insight_principals WHERE author_id=NEW.id)
BEGIN SELECT RAISE(ABORT,'technical author cannot sign in'); END;

CREATE TABLE insight_grants (
    agent_id TEXT NOT NULL REFERENCES insight_principals(agent_id),
    client_id TEXT NOT NULL REFERENCES clients(id),
    project_id TEXT NOT NULL REFERENCES projects(id),
    can_read INTEGER NOT NULL DEFAULT 0 CHECK(can_read IN (0,1)),
    can_write INTEGER NOT NULL DEFAULT 0 CHECK(can_write IN (0,1)),
    PRIMARY KEY(agent_id,client_id,project_id)
);
CREATE TABLE insight_tasks (
    id TEXT PRIMARY KEY CHECK(length(trim(id))>0),
    agent_id TEXT NOT NULL REFERENCES insight_principals(agent_id),
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    client_id TEXT NOT NULL REFERENCES clients(id),
    project_id TEXT NOT NULL REFERENCES projects(id),
    observed_models TEXT,
    total_tokens INTEGER CHECK(total_tokens>=0)
);
CREATE TABLE insight_record_tasks (
    record_id TEXT PRIMARY KEY REFERENCES records(id),
    task_id TEXT NOT NULL REFERENCES insight_tasks(id),
    revision_id TEXT NOT NULL REFERENCES revisions(id)
);
