-- PostgreSQL equivalents for SQLite migrations 0014 through 0021:
-- secrets, agent attribution, company compartments & Nexus exchange,
-- private/global DepthWiki, layered memory UI, Nexus agent detection,
-- and Insight Memory HU3-HU5 persistence.

-- 0014: secret_reservations
CREATE TABLE secret_reservations (
    creator_id TEXT NOT NULL REFERENCES users(id),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 128),
    target TEXT NOT NULL UNIQUE,
    state TEXT NOT NULL CHECK (state IN ('reserved', 'created', 'indeterminate', 'failed')),
    PRIMARY KEY (creator_id, name)
);

-- 0015: agent attribution on revisions
ALTER TABLE revisions
    ADD COLUMN author_agent_id TEXT REFERENCES agents(id);

CREATE FUNCTION validate_revision_agent_scope() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.author_agent_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM records r
        JOIN wikis w ON w.id = r.wiki_id
        WHERE r.id = NEW.record_id AND w.agent_id = NEW.author_agent_id
    ) THEN
        RAISE EXCEPTION 'invalid revision agent' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER revision_agent_scope
    BEFORE INSERT ON revisions
    FOR EACH ROW EXECUTE FUNCTION validate_revision_agent_scope();

-- 0016: company compartments, permissions, fragments, and Nexus exchange
CREATE TABLE company_permission_managers (
    user_id TEXT PRIMARY KEY REFERENCES users(id),
    designated_at TEXT NOT NULL,
    designation_ref TEXT NOT NULL CHECK (length(designation_ref) BETWEEN 1 AND 128),
    active BOOLEAN NOT NULL
);

CREATE TABLE company_compartments (
    id TEXT PRIMARY KEY,
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    company_id TEXT NOT NULL CHECK (
        length(company_id) BETWEEN 1 AND 128
        AND company_id COLLATE "C" !~ '[^A-Za-z0-9._:-]'
    ),
    display_name TEXT NOT NULL CHECK (length(trim(display_name)) > 0),
    created_at TEXT NOT NULL,
    UNIQUE (wiki_id, company_id)
);

CREATE TABLE company_permissions (
    id TEXT PRIMARY KEY,
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('user', 'agent')),
    subject_id TEXT NOT NULL CHECK (length(subject_id) BETWEEN 1 AND 128),
    wiki_id TEXT NOT NULL,
    company_id TEXT NOT NULL,
    project_id TEXT REFERENCES projects(id),
    action TEXT NOT NULL CHECK (action IN ('read', 'write', 'export', 'receive')),
    purpose TEXT,
    granted_by TEXT NOT NULL REFERENCES users(id),
    granted_at BIGINT NOT NULL CHECK (granted_at > 0),
    expires_at BIGINT,
    revoked_at BIGINT,
    FOREIGN KEY (wiki_id, company_id) REFERENCES company_compartments(wiki_id, company_id),
    CHECK (action NOT IN ('export', 'receive') OR (purpose IS NOT NULL AND length(trim(purpose)) > 0)),
    CHECK (expires_at IS NULL OR expires_at > granted_at),
    CHECK (revoked_at IS NULL OR revoked_at >= granted_at)
);

CREATE INDEX company_permissions_lookup
    ON company_permissions(subject_kind, subject_id, wiki_id, company_id, action);

CREATE TABLE company_fragments (
    id TEXT PRIMARY KEY,
    wiki_id TEXT NOT NULL,
    company_id TEXT NOT NULL,
    project_id TEXT REFERENCES projects(id),
    record_id TEXT NOT NULL REFERENCES records(id),
    revision_id TEXT NOT NULL REFERENCES revisions(id),
    projected_text TEXT NOT NULL CHECK (length(trim(projected_text)) > 0),
    projection_hash TEXT NOT NULL CHECK (length(projection_hash) = 64),
    classification TEXT NOT NULL CHECK (classification = 'enterprise_llmwiki'),
    created_by TEXT NOT NULL,
    created_at TEXT NOT NULL,
    FOREIGN KEY (wiki_id, company_id) REFERENCES company_compartments(wiki_id, company_id)
);

CREATE INDEX company_fragments_scope
    ON company_fragments(wiki_id, company_id, project_id);

CREATE FUNCTION validate_company_fragment_scope() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM records r
        JOIN revisions v ON v.record_id = r.id
        WHERE r.id = NEW.record_id
          AND r.wiki_id = NEW.wiki_id
          AND v.id = NEW.revision_id
    ) THEN
        RAISE EXCEPTION 'company fragment record/revision mismatch' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER company_fragment_scope_insert
    BEFORE INSERT ON company_fragments
    FOR EACH ROW EXECUTE FUNCTION validate_company_fragment_scope();

CREATE TABLE nexus_exchange_decisions (
    id TEXT PRIMARY KEY,
    request_id TEXT NOT NULL UNIQUE,
    context_id TEXT NOT NULL,
    requester_agent_id TEXT NOT NULL REFERENCES agents(id),
    origin_wiki_id TEXT NOT NULL REFERENCES wikis(id),
    recipient_agent_id TEXT NOT NULL REFERENCES agents(id),
    company_id TEXT NOT NULL,
    project_id TEXT REFERENCES projects(id),
    purpose TEXT NOT NULL CHECK (length(trim(purpose)) > 0),
    allowed_fragment_ids TEXT NOT NULL,
    manifest_hash TEXT NOT NULL CHECK (length(manifest_hash) = 64),
    authority_ref TEXT NOT NULL CHECK (length(trim(authority_ref)) > 0),
    decided_at BIGINT NOT NULL CHECK (decided_at > 0),
    expires_at BIGINT NOT NULL CHECK (expires_at > decided_at),
    revoked_at BIGINT,
    FOREIGN KEY (origin_wiki_id, company_id) REFERENCES company_compartments(wiki_id, company_id)
);

CREATE FUNCTION validate_nexus_exchange_decision() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT (NEW.allowed_fragment_ids IS JSON ARRAY)
        OR json_array_length(NEW.allowed_fragment_ids::JSON) = 0
    THEN
        RAISE EXCEPTION 'nexus exchange decision allowed_fragment_ids must be a non-empty JSON array'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER nexus_exchange_decision_validate
    BEFORE INSERT OR UPDATE ON nexus_exchange_decisions
    FOR EACH ROW EXECUTE FUNCTION validate_nexus_exchange_decision();

CREATE TABLE nexus_deliveries (
    id TEXT PRIMARY KEY,
    request_id TEXT NOT NULL UNIQUE REFERENCES nexus_exchange_decisions(request_id),
    context_id TEXT NOT NULL,
    decision_id TEXT NOT NULL REFERENCES nexus_exchange_decisions(id),
    recipient_agent_id TEXT NOT NULL REFERENCES agents(id),
    manifest_hash TEXT NOT NULL CHECK (length(manifest_hash) = 64),
    state TEXT NOT NULL CHECK (state IN ('pending', 'awaiting_receipt', 'confirmed', 'denied', 'indeterminate')),
    receipt_event_id TEXT,
    receipt_conversation_ref TEXT,
    receipt_signature_ref TEXT,
    confirmed_at BIGINT,
    updated_at BIGINT NOT NULL CHECK (updated_at > 0),
    CHECK (
        state <> 'confirmed'
        OR (
            receipt_event_id IS NOT NULL
            AND receipt_conversation_ref IS NOT NULL
            AND receipt_signature_ref IS NOT NULL
            AND confirmed_at IS NOT NULL
        )
    )
);

-- 0017: private DepthWiki
CREATE TABLE private_experiences (
    id TEXT PRIMARY KEY,
    owner_agent_id TEXT NOT NULL REFERENCES agents(id),
    company_id TEXT CHECK (
        company_id IS NULL OR (
            length(company_id) BETWEEN 1 AND 128
            AND company_id COLLATE "C" !~ '[^A-Za-z0-9._:-]'
        )
    ),
    project_id TEXT REFERENCES projects(id),
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    body_markdown TEXT NOT NULL CHECK (length(trim(body_markdown)) > 0),
    epistemic_kind TEXT NOT NULL CHECK (epistemic_kind IN ('verified_fact', 'decision', 'assumption')),
    origin_kind TEXT NOT NULL CHECK (length(trim(origin_kind)) > 0),
    origin_ref TEXT NOT NULL CHECK (length(trim(origin_ref)) > 0),
    author_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('active', 'outdated')),
    review_status TEXT NOT NULL CHECK (review_status IN ('unreviewed', 'verified', 'needs_review', 'outdated'))
);

CREATE INDEX private_experiences_owner_scope
    ON private_experiences(owner_agent_id, state, company_id, project_id);

-- 0018: global DepthWiki
CREATE TABLE global_publication_approvers (
    user_id TEXT PRIMARY KEY REFERENCES users(id),
    designated_at TEXT NOT NULL,
    designation_ref TEXT NOT NULL CHECK (length(designation_ref) BETWEEN 1 AND 128),
    active BOOLEAN NOT NULL
);

CREATE TABLE global_pattern_candidates (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    generalized_body TEXT NOT NULL CHECK (length(trim(generalized_body)) > 0),
    epistemic_kind TEXT NOT NULL CHECK (epistemic_kind IN ('verified_fact', 'decision', 'assumption')),
    submitted_by TEXT NOT NULL REFERENCES users(id),
    submitted_at TEXT NOT NULL,
    contains_private_or_company_info BOOLEAN NOT NULL DEFAULT true,
    status TEXT NOT NULL CHECK (status IN ('pending_approval', 'approved', 'rejected', 'revoked')),
    sanitization_note TEXT NOT NULL CHECK (length(trim(sanitization_note)) > 0),
    published_pattern_id TEXT
);

CREATE TABLE global_publication_decisions (
    id TEXT PRIMARY KEY,
    candidate_id TEXT NOT NULL REFERENCES global_pattern_candidates(id),
    approver_id TEXT NOT NULL REFERENCES users(id),
    decision TEXT NOT NULL CHECK (decision IN ('approved', 'rejected', 'revoked')),
    reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    decided_at TEXT NOT NULL
);

CREATE TABLE global_patterns (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    body_markdown TEXT NOT NULL CHECK (length(trim(body_markdown)) > 0),
    epistemic_kind TEXT NOT NULL CHECK (epistemic_kind IN ('verified_fact', 'decision', 'assumption')),
    published_at TEXT NOT NULL,
    approved_by TEXT NOT NULL REFERENCES users(id),
    status TEXT NOT NULL CHECK (status IN ('approved', 'revoked')),
    version INTEGER NOT NULL CHECK (version > 0)
);

CREATE INDEX global_patterns_status
    ON global_patterns(status, published_at, id);

-- 0019: layered memory UI
ALTER TABLE agents
    ADD COLUMN port INTEGER CHECK (port IS NULL OR (port BETWEEN 1 AND 65535));

ALTER TABLE records
    ADD COLUMN company_id TEXT;

CREATE INDEX records_by_wiki_company
    ON records(wiki_id, company_id, id);

CREATE FUNCTION validate_record_company_scope() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.company_id IS NOT NULL AND (
        length(NEW.company_id) NOT BETWEEN 1 AND 128
        OR NEW.company_id COLLATE "C" ~ '[^A-Za-z0-9._:-]'
        OR NOT EXISTS (
            SELECT 1 FROM company_compartments
            WHERE wiki_id = NEW.wiki_id AND company_id = NEW.company_id
        )
    ) THEN
        RAISE EXCEPTION 'invalid record company compartment' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER record_company_scope
    BEFORE INSERT OR UPDATE OF wiki_id, company_id ON records
    FOR EACH ROW EXECUTE FUNCTION validate_record_company_scope();

CREATE TABLE layer_governance_rules (
    layer_key TEXT PRIMARY KEY CHECK (
        layer_key IN ('llmwiki_company', 'depthwiki_private', 'depthwiki_global')
    ),
    title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 120),
    criteria_summary TEXT NOT NULL CHECK (length(trim(criteria_summary)) BETWEEN 1 AND 1000),
    examples_text TEXT NOT NULL CHECK (length(trim(examples_text)) BETWEEN 1 AND 1000),
    updated_by TEXT REFERENCES users(id),
    updated_at TEXT NOT NULL
);

INSERT INTO layer_governance_rules (layer_key, title, criteria_summary, examples_text, updated_by, updated_at)
VALUES
    (
        'llmwiki_company',
        'LLMWiki por empresa',
        'Lógica privada, decisiones, requerimientos funcionales (RFDs) y conocimiento de trabajo específico de cada empresa y sus proyectos.',
        'Reglas de negocio de una empresa, RFDs por proyecto, decisiones de alcance y antecedentes de clientes autorizados.',
        NULL,
        '2026-12-08T00:00:00Z'
    ),
    (
        'depthwiki_private',
        'DepthWiki privado',
        'Lógica operativa, formas de trabajo y manera específica de abordar proyectos propia de cada agente, aislada de otros agentes.',
        'Guías de ejecución del agente, criterios internos de revisión, plantillas operativas y aprendizajes locales del agente.',
        NULL,
        '2026-12-08T00:00:00Z'
    ),
    (
        'depthwiki_global',
        'DepthWiki global',
        'Lógica y patrones generalizados, transversales y aprobados reciclables en todo el flujo agéntico, sin datos privados ni referencias de empresa.',
        'Patrones de arquitectura aprobados, listas de verificación transversales y buenas prácticas anonimizadas.',
        NULL,
        '2026-12-08T00:00:00Z'
    );

-- 0020: Nexus agent detection
ALTER TABLE agents
    ADD COLUMN connection_type TEXT NOT NULL DEFAULT 'a2a'
    CHECK (connection_type IN ('a2a', 'cli', 'foundry'));

ALTER TABLE agents
    ADD COLUMN ready_url TEXT
    CHECK (ready_url IS NULL OR length(trim(ready_url)) BETWEEN 1 AND 512);

ALTER TABLE agents
    ADD COLUMN nexus_status TEXT NOT NULL DEFAULT 'active'
    CHECK (nexus_status IN ('active', 'unavailable', 'revoked', 'absent'));

ALTER TABLE agents
    ADD COLUMN source_origin TEXT NOT NULL DEFAULT 'local_seed'
    CHECK (source_origin IN ('local_seed', 'sipi_nexus'));

ALTER TABLE agents
    ADD COLUMN last_detected_at TEXT;

CREATE INDEX agents_nexus_origin_status
    ON agents(source_origin, nexus_status, id);

CREATE TABLE nexus_detection_config (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    nexus_root_path TEXT NOT NULL CHECK (length(trim(nexus_root_path)) BETWEEN 1 AND 512),
    nexus_data_dir TEXT CHECK (nexus_data_dir IS NULL OR length(trim(nexus_data_dir)) BETWEEN 1 AND 512),
    resolved_registry_path TEXT,
    last_detected_at TEXT,
    last_status TEXT NOT NULL CHECK (last_status IN ('unconfigured', 'ok', 'error')),
    last_error_code TEXT,
    last_summary_added INTEGER NOT NULL DEFAULT 0 CHECK (last_summary_added >= 0),
    last_summary_updated INTEGER NOT NULL DEFAULT 0 CHECK (last_summary_updated >= 0),
    last_summary_revoked INTEGER NOT NULL DEFAULT 0 CHECK (last_summary_revoked >= 0),
    last_summary_total INTEGER NOT NULL DEFAULT 0 CHECK (last_summary_total >= 0),
    updated_by TEXT REFERENCES users(id),
    updated_at TEXT NOT NULL
);

-- 0021: Insight Memory HU3-HU5 persistence
CREATE TABLE insight_human_project_permissions (
    user_id TEXT NOT NULL REFERENCES users(id),
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    client_id TEXT NOT NULL REFERENCES clients(id),
    project_id TEXT NOT NULL REFERENCES projects(id),
    granted_by TEXT NOT NULL REFERENCES users(id),
    granted_at TEXT NOT NULL,
    revoked_at TEXT,
    active BOOLEAN NOT NULL DEFAULT true,
    PRIMARY KEY (user_id, wiki_id, client_id, project_id)
);

CREATE FUNCTION validate_insight_human_perm_project_client() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM projects WHERE id = NEW.project_id AND client_id = NEW.client_id
    ) THEN
        RAISE EXCEPTION 'human project permission client/project mismatch' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER insight_human_perm_project_client_insert
    BEFORE INSERT ON insight_human_project_permissions
    FOR EACH ROW EXECUTE FUNCTION validate_insight_human_perm_project_client();

CREATE FUNCTION validate_insight_human_perm_manager() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM company_permission_managers m
        JOIN users u ON u.id = m.user_id
        WHERE m.user_id = NEW.granted_by AND m.active = true AND u.active = true
    ) THEN
        RAISE EXCEPTION 'human project permission requires designated manager' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER insight_human_perm_manager_insert
    BEFORE INSERT ON insight_human_project_permissions
    FOR EACH ROW EXECUTE FUNCTION validate_insight_human_perm_manager();

CREATE TABLE insight_pending_questions (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    task_id TEXT NOT NULL REFERENCES insight_tasks(id),
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    client_id TEXT NOT NULL REFERENCES clients(id),
    project_id TEXT NOT NULL REFERENCES projects(id),
    author_id TEXT NOT NULL REFERENCES users(id),
    submission_id TEXT NOT NULL CHECK (length(trim(submission_id)) > 0),
    payload_hash TEXT NOT NULL CHECK (length(payload_hash) = 64),
    question_text TEXT NOT NULL CHECK (length(trim(question_text)) BETWEEN 1 AND 1000),
    origin_ref TEXT NOT NULL CHECK (length(trim(origin_ref)) BETWEEN 1 AND 256),
    created_at TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'resolved')),
    UNIQUE (author_id, submission_id)
);

CREATE INDEX insight_pending_questions_scope
    ON insight_pending_questions(wiki_id, client_id, project_id, state, id);

CREATE TABLE insight_decision_disputes (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    record_id TEXT NOT NULL REFERENCES records(id),
    disputed_revision_id TEXT NOT NULL REFERENCES revisions(id),
    task_id TEXT NOT NULL REFERENCES insight_tasks(id),
    wiki_id TEXT NOT NULL REFERENCES wikis(id),
    client_id TEXT NOT NULL REFERENCES clients(id),
    project_id TEXT NOT NULL REFERENCES projects(id),
    author_id TEXT NOT NULL REFERENCES users(id),
    submission_id TEXT NOT NULL CHECK (length(trim(submission_id)) > 0),
    payload_hash TEXT NOT NULL CHECK (length(payload_hash) = 64),
    original_source_ids TEXT NOT NULL,
    contradicting_source_ids TEXT NOT NULL,
    note TEXT NOT NULL CHECK (length(trim(note)) BETWEEN 1 AND 2000),
    created_at TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'resolved')),
    UNIQUE (author_id, submission_id)
);

CREATE FUNCTION validate_insight_decision_dispute() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT (NEW.original_source_ids IS JSON ARRAY AND NEW.contradicting_source_ids IS JSON ARRAY)
        OR json_array_length(NEW.original_source_ids::JSON) = 0
        OR json_array_length(NEW.contradicting_source_ids::JSON) = 0
    THEN
        RAISE EXCEPTION 'insight decision dispute sources must be non-empty JSON arrays'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER insight_decision_dispute_validate
    BEFORE INSERT OR UPDATE ON insight_decision_disputes
    FOR EACH ROW EXECUTE FUNCTION validate_insight_decision_dispute();

CREATE INDEX insight_decision_disputes_scope
    ON insight_decision_disputes(wiki_id, client_id, project_id, state, id);

CREATE TABLE insight_revision_submissions (
    author_id TEXT NOT NULL REFERENCES users(id),
    submission_id TEXT NOT NULL CHECK (length(trim(submission_id)) > 0),
    payload_hash TEXT NOT NULL CHECK (length(payload_hash) = 64),
    record_id TEXT NOT NULL REFERENCES records(id),
    outcome TEXT NOT NULL CHECK (outcome IN ('revision_confirmed', 'dispute_recorded')),
    revision_id TEXT REFERENCES revisions(id),
    dispute_id TEXT REFERENCES insight_decision_disputes(id),
    task_id TEXT NOT NULL REFERENCES insight_tasks(id),
    PRIMARY KEY (author_id, submission_id)
);
