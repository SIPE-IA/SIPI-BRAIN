CREATE TABLE private_experiences (
    id TEXT PRIMARY KEY,
    owner_agent_id TEXT NOT NULL REFERENCES agents(id),
    company_id TEXT CHECK(
        company_id IS NULL OR (
            length(company_id) BETWEEN 1 AND 128 AND instr(company_id, char(0)) = 0
            AND company_id NOT GLOB '*[^A-Za-z0-9._:-]*'
        )
    ),
    project_id TEXT REFERENCES projects(id),
    title TEXT NOT NULL CHECK(length(trim(title)) > 0),
    body_markdown TEXT NOT NULL CHECK(length(trim(body_markdown)) > 0),
    epistemic_kind TEXT NOT NULL CHECK(epistemic_kind IN ('verified_fact', 'decision', 'assumption')),
    origin_kind TEXT NOT NULL CHECK(length(trim(origin_kind)) > 0),
    origin_ref TEXT NOT NULL CHECK(length(trim(origin_ref)) > 0),
    author_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('active', 'outdated')),
    review_status TEXT NOT NULL CHECK(review_status IN ('unreviewed', 'verified', 'needs_review', 'outdated'))
) STRICT;

CREATE INDEX private_experiences_owner_scope
    ON private_experiences(owner_agent_id, state, company_id, project_id);
