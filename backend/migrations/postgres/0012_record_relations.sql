-- Spec 014: the AI verdict about a pair of similar records, tied to the text it read.
CREATE TABLE record_relations (
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    record_a TEXT NOT NULL REFERENCES records(id),
    record_b TEXT NOT NULL REFERENCES records(id),
    revision_a TEXT NOT NULL REFERENCES revisions(id),
    revision_b TEXT NOT NULL REFERENCES revisions(id),
    related BOOLEAN NOT NULL,
    kind TEXT CHECK (kind IN ('same_topic', 'depends_on', 'contradicts')),
    reason TEXT CHECK (length(reason) BETWEEN 1 AND 300),
    model TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (revision_a, revision_b),
    CHECK (record_a COLLATE "C" < record_b COLLATE "C"),
    CHECK ((related AND kind IS NOT NULL AND reason IS NOT NULL)
        OR (NOT related AND kind IS NULL AND reason IS NULL))
);
