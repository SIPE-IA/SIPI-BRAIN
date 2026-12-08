ALTER TABLE agents
    ADD COLUMN port INTEGER CHECK(port IS NULL OR (port BETWEEN 1 AND 65535));

ALTER TABLE records
    ADD COLUMN company_id TEXT;

CREATE INDEX records_by_wiki_company
    ON records(wiki_id, company_id, id);

CREATE TRIGGER record_company_insert BEFORE INSERT ON records
WHEN NEW.company_id IS NOT NULL AND (
    length(NEW.company_id) NOT BETWEEN 1 AND 128
    OR instr(NEW.company_id, char(0)) > 0
    OR NEW.company_id GLOB '*[^A-Za-z0-9._:-]*'
    OR NOT EXISTS (
        SELECT 1 FROM company_compartments
        WHERE wiki_id = NEW.wiki_id AND company_id = NEW.company_id
    )
)
BEGIN SELECT RAISE(ABORT, 'invalid record company compartment'); END;

CREATE TRIGGER record_company_update BEFORE UPDATE OF wiki_id, company_id ON records
WHEN NEW.company_id IS NOT NULL AND (
    length(NEW.company_id) NOT BETWEEN 1 AND 128
    OR instr(NEW.company_id, char(0)) > 0
    OR NEW.company_id GLOB '*[^A-Za-z0-9._:-]*'
    OR NOT EXISTS (
        SELECT 1 FROM company_compartments
        WHERE wiki_id = NEW.wiki_id AND company_id = NEW.company_id
    )
)
BEGIN SELECT RAISE(ABORT, 'invalid record company compartment'); END;

CREATE TABLE layer_governance_rules (
    layer_key TEXT PRIMARY KEY CHECK(
        layer_key IN ('llmwiki_company', 'depthwiki_private', 'depthwiki_global')
    ),
    title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 120),
    criteria_summary TEXT NOT NULL CHECK(length(trim(criteria_summary)) BETWEEN 1 AND 1000),
    examples_text TEXT NOT NULL CHECK(length(trim(examples_text)) BETWEEN 1 AND 1000),
    updated_by TEXT REFERENCES users(id),
    updated_at TEXT NOT NULL
) STRICT;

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
