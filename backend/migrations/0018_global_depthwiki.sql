CREATE TABLE global_publication_approvers (
    user_id TEXT PRIMARY KEY REFERENCES users(id),
    designated_at TEXT NOT NULL,
    designation_ref TEXT NOT NULL CHECK(
        length(designation_ref) BETWEEN 1 AND 128 AND instr(designation_ref, char(0)) = 0
    ),
    active INTEGER NOT NULL CHECK(active IN (0, 1))
) STRICT;

CREATE TABLE global_pattern_candidates (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK(length(trim(title)) > 0),
    generalized_body TEXT NOT NULL CHECK(length(trim(generalized_body)) > 0),
    epistemic_kind TEXT NOT NULL CHECK(epistemic_kind IN ('verified_fact', 'decision', 'assumption')),
    submitted_by TEXT NOT NULL REFERENCES users(id),
    submitted_at TEXT NOT NULL,
    contains_private_or_company_info INTEGER NOT NULL DEFAULT 1 CHECK(contains_private_or_company_info IN (0, 1)),
    status TEXT NOT NULL CHECK(status IN ('pending_approval', 'approved', 'rejected', 'revoked')),
    sanitization_note TEXT NOT NULL CHECK(length(trim(sanitization_note)) > 0),
    published_pattern_id TEXT
) STRICT;

CREATE TABLE global_publication_decisions (
    id TEXT PRIMARY KEY,
    candidate_id TEXT NOT NULL REFERENCES global_pattern_candidates(id),
    approver_id TEXT NOT NULL REFERENCES users(id),
    decision TEXT NOT NULL CHECK(decision IN ('approved', 'rejected', 'revoked')),
    reason TEXT NOT NULL CHECK(length(trim(reason)) > 0),
    decided_at TEXT NOT NULL
) STRICT;

-- Physically and logically independent of private_experiences, original_sources,
-- company_compartments, clients, projects, and records: zero back-references.
CREATE TABLE global_patterns (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK(length(trim(title)) > 0),
    body_markdown TEXT NOT NULL CHECK(length(trim(body_markdown)) > 0),
    epistemic_kind TEXT NOT NULL CHECK(epistemic_kind IN ('verified_fact', 'decision', 'assumption')),
    published_at TEXT NOT NULL,
    approved_by TEXT NOT NULL REFERENCES users(id),
    status TEXT NOT NULL CHECK(status IN ('approved', 'revoked')),
    version INTEGER NOT NULL CHECK(version > 0)
) STRICT;

CREATE INDEX global_patterns_status ON global_patterns(status, published_at, id);
