-- 0007_tech_dependency_graph.sql
-- Additive schema for Spec 009: Technical Dependency Graph (clients, services, SAP, repositories, teams)
-- with strict same-wiki/scope isolation, immutable source provenance, disputes, knowledge links, and idempotency.

CREATE TABLE tech_entities (
    id TEXT PRIMARY KEY,
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    entity_type TEXT NOT NULL CHECK (
        entity_type IN ('client', 'service', 'sap_integration', 'repository', 'team')
    ),
    canonical_key TEXT NOT NULL CHECK (
        length(canonical_key) BETWEEN 1 AND 128
        AND canonical_key COLLATE "C" !~ '[^A-Za-z0-9._:/-]'
    ),
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 200),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 2000),
    client_id TEXT REFERENCES clients(id),
    project_id TEXT REFERENCES projects(id),
    company_id TEXT,
    epistemic_kind TEXT NOT NULL CHECK (
        epistemic_kind IN ('verified_fact', 'decision', 'assumption')
    ),
    state TEXT NOT NULL CHECK (state IN ('active', 'retired')),
    author_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (wiki_id, id),
    CHECK (client_id IS NULL OR project_id IS NULL OR (length(client_id) > 0 AND length(project_id) > 0))
);

CREATE UNIQUE INDEX tech_entities_active_key_unique
    ON tech_entities(wiki_id, entity_type, canonical_key)
    WHERE state = 'active';

CREATE INDEX tech_entities_scope_idx
    ON tech_entities(wiki_id, state, entity_type, client_id, project_id, company_id);

CREATE FUNCTION validate_tech_entity_scope() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.company_id IS NOT NULL AND (
        length(NEW.company_id) NOT BETWEEN 1 AND 128
        OR NEW.company_id COLLATE "C" ~ '[^A-Za-z0-9._:-]'
        OR NOT EXISTS (
            SELECT 1 FROM company_compartments
            WHERE wiki_id = NEW.wiki_id AND company_id = NEW.company_id
        )
    ) THEN
        RAISE EXCEPTION 'invalid tech entity company compartment' USING ERRCODE = '23514';
    END IF;
    IF NEW.client_id IS NOT NULL AND NEW.project_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM projects
        WHERE id = NEW.project_id AND client_id = NEW.client_id
    ) THEN
        RAISE EXCEPTION 'tech entity project does not belong to client' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tech_entities_scope_check
    BEFORE INSERT OR UPDATE OF wiki_id, company_id, client_id, project_id ON tech_entities
    FOR EACH ROW EXECUTE FUNCTION validate_tech_entity_scope();

CREATE TABLE tech_entity_sources (
    entity_id TEXT NOT NULL REFERENCES tech_entities(id),
    source_id TEXT NOT NULL REFERENCES original_sources(id),
    PRIMARY KEY (entity_id, source_id)
);

CREATE FUNCTION validate_tech_entity_source_wiki() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM tech_entities e
        JOIN original_sources s ON s.id = NEW.source_id
        WHERE e.id = NEW.entity_id AND e.wiki_id = s.wiki_id
    ) THEN
        RAISE EXCEPTION 'tech entity source wiki mismatch' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tech_entity_sources_wiki_check
    BEFORE INSERT OR UPDATE ON tech_entity_sources
    FOR EACH ROW EXECUTE FUNCTION validate_tech_entity_source_wiki();

CREATE TABLE tech_dependency_edges (
    id TEXT PRIMARY KEY,
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    source_entity_id TEXT NOT NULL,
    target_entity_id TEXT NOT NULL,
    relation_type TEXT NOT NULL CHECK (
        relation_type IN ('depends_on', 'integrates_with', 'owned_by', 'hosted_in', 'belongs_to', 'exposes')
    ),
    rationale TEXT NOT NULL CHECK (length(trim(rationale)) BETWEEN 1 AND 2000),
    epistemic_kind TEXT NOT NULL CHECK (
        epistemic_kind IN ('verified_fact', 'decision', 'assumption')
    ),
    state TEXT NOT NULL CHECK (state IN ('active', 'superseded', 'disputed')),
    superseded_by_edge_id TEXT REFERENCES tech_dependency_edges(id),
    author_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (source_entity_id <> target_entity_id),
    FOREIGN KEY (wiki_id, source_entity_id) REFERENCES tech_entities(wiki_id, id),
    FOREIGN KEY (wiki_id, target_entity_id) REFERENCES tech_entities(wiki_id, id)
);

CREATE UNIQUE INDEX tech_dependency_edges_active_unique
    ON tech_dependency_edges(wiki_id, source_entity_id, target_entity_id, relation_type)
    WHERE state = 'active';

CREATE INDEX tech_edges_downstream_idx
    ON tech_dependency_edges(wiki_id, source_entity_id, state);

CREATE INDEX tech_edges_upstream_idx
    ON tech_dependency_edges(wiki_id, target_entity_id, state);

CREATE FUNCTION validate_tech_edge_scope() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    src_company TEXT;
    dst_company TEXT;
    src_client TEXT;
    dst_client TEXT;
BEGIN
    SELECT company_id, client_id INTO src_company, src_client
    FROM tech_entities
    WHERE wiki_id = NEW.wiki_id AND id = NEW.source_entity_id;

    SELECT company_id, client_id INTO dst_company, dst_client
    FROM tech_entities
    WHERE wiki_id = NEW.wiki_id AND id = NEW.target_entity_id;

    IF src_company IS NOT NULL AND dst_company IS NOT NULL AND src_company <> dst_company THEN
        RAISE EXCEPTION 'tech dependency edge cannot link different company compartments' USING ERRCODE = '23514';
    END IF;
    IF src_client IS NOT NULL AND dst_client IS NOT NULL AND src_client <> dst_client THEN
        RAISE EXCEPTION 'tech dependency edge cannot link different clients' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tech_dependency_edges_scope_check
    BEFORE INSERT OR UPDATE OF wiki_id, source_entity_id, target_entity_id ON tech_dependency_edges
    FOR EACH ROW EXECUTE FUNCTION validate_tech_edge_scope();

CREATE TABLE tech_dependency_edge_sources (
    edge_id TEXT NOT NULL REFERENCES tech_dependency_edges(id),
    source_id TEXT NOT NULL REFERENCES original_sources(id),
    PRIMARY KEY (edge_id, source_id)
);

CREATE FUNCTION validate_tech_edge_source_wiki() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM tech_dependency_edges e
        JOIN original_sources s ON s.id = NEW.source_id
        WHERE e.id = NEW.edge_id AND e.wiki_id = s.wiki_id
    ) THEN
        RAISE EXCEPTION 'tech edge source wiki mismatch' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER tech_dependency_edge_sources_wiki_check
    BEFORE INSERT OR UPDATE ON tech_dependency_edge_sources
    FOR EACH ROW EXECUTE FUNCTION validate_tech_edge_source_wiki();

CREATE TABLE tech_dependency_disputes (
    id TEXT PRIMARY KEY,
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    edge_id TEXT NOT NULL REFERENCES tech_dependency_edges(id),
    proposed_target_entity_id TEXT,
    note TEXT NOT NULL CHECK (length(trim(note)) BETWEEN 1 AND 2000),
    original_source_ids TEXT NOT NULL,
    contradicting_source_ids TEXT NOT NULL,
    author_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('open', 'resolved')),
    FOREIGN KEY (wiki_id, proposed_target_entity_id) REFERENCES tech_entities(wiki_id, id)
);

CREATE INDEX tech_dependency_disputes_lookup
    ON tech_dependency_disputes(wiki_id, edge_id, state);

CREATE TABLE tech_entity_knowledge_links (
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    entity_id TEXT NOT NULL,
    record_id TEXT NOT NULL REFERENCES records(id),
    link_kind TEXT NOT NULL CHECK (link_kind IN ('documents', 'impacts', 'governs', 'incident')),
    author_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    PRIMARY KEY (wiki_id, entity_id, record_id, link_kind),
    FOREIGN KEY (wiki_id, entity_id) REFERENCES tech_entities(wiki_id, id)
);

CREATE INDEX tech_links_by_record_idx
    ON tech_entity_knowledge_links(wiki_id, record_id);

CREATE TABLE tech_graph_submissions (
    author_id TEXT NOT NULL REFERENCES users(id),
    operation TEXT NOT NULL CHECK (
        operation IN (
            'create_entity',
            'update_entity',
            'retire_entity',
            'create_edge',
            'replace_edge',
            'dispute_edge',
            'link_record'
        )
    ),
    submission_id TEXT NOT NULL,
    payload_hash TEXT NOT NULL CHECK (length(payload_hash) = 64),
    target_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (author_id, operation, submission_id)
);
