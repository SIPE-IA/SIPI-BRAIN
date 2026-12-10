ALTER TABLE company_compartments
    ADD COLUMN receives_contributions BOOLEAN NOT NULL DEFAULT false;

-- Each company has a single destination for contributions captured by Nexus.
CREATE UNIQUE INDEX company_compartments_receiver
    ON company_compartments(company_id) WHERE receives_contributions;

CREATE TABLE record_withdrawals (
    record_id TEXT PRIMARY KEY REFERENCES records(id),
    withdrawn_by TEXT NOT NULL REFERENCES users(id),
    withdrawn_at TEXT NOT NULL
);
