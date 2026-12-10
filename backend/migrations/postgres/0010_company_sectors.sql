-- Spec 011: the sector is the line of business of the company, shared by all its records.
CREATE TABLE company_sectors (
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    company_id TEXT NOT NULL,
    sector_id TEXT NOT NULL REFERENCES sectors(id),
    assigned_by TEXT NOT NULL,
    assigned_at TEXT NOT NULL,
    PRIMARY KEY (wiki_id, company_id)
);

-- False on rows made before this migration, so those records are classified once more.
ALTER TABLE record_sector_assignments ADD COLUMN by_company BOOLEAN NOT NULL DEFAULT false;
