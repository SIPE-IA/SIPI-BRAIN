-- Spec 013: which person uses each CLI, by the email the CLI declares (not verified).
-- Append only: the newest row of an email is its current assignment.
CREATE TABLE person_email_assignments (
    id BIGSERIAL PRIMARY KEY,
    email TEXT NOT NULL CHECK (email = lower(email) AND length(email) > 0),
    user_id TEXT REFERENCES users(id),
    assigned_by TEXT NOT NULL REFERENCES users(id),
    assigned_at TEXT NOT NULL
);

CREATE INDEX person_email_assignments_email ON person_email_assignments(email, id DESC);

CREATE TABLE cli_usages (
    email TEXT NOT NULL CHECK (email = lower(email) AND length(email) > 0),
    agent_id TEXT NOT NULL,
    last_seen_at TEXT NOT NULL,
    PRIMARY KEY (email, agent_id)
);
