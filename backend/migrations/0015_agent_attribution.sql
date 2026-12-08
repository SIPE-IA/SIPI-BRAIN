ALTER TABLE revisions ADD COLUMN author_agent_id TEXT REFERENCES agents(id);

CREATE TRIGGER revision_agent_scope BEFORE INSERT ON revisions
WHEN NEW.author_agent_id IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM records r JOIN wikis w ON w.id = r.wiki_id
    WHERE r.id = NEW.record_id AND w.agent_id = NEW.author_agent_id
)
BEGIN SELECT RAISE(ABORT, 'invalid revision agent'); END;
