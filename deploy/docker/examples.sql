-- Optional example content: one invented company with two projects and three notes.
-- No users, no agents and no permissions. Needs `sipibrain seed-pilot --synthetic` and an
-- administrator, which authors the notes. Safe to run again. Run as the postgres user:
-- docker compose exec -T postgres psql -q -U postgres -d sipibrain < examples.sql
\set ON_ERROR_STOP on
BEGIN;

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM users WHERE role = 'admin' AND active) THEN
    RAISE EXCEPTION 'Create the administrator first (sipibrain bootstrap-admin)';
  END IF;
  IF NOT EXISTS (SELECT 1 FROM wikis WHERE id = 'pilot-insight') THEN
    RAISE EXCEPTION 'Run `sipibrain seed-pilot --synthetic` first';
  END IF;
END
$$;

CREATE TEMP VIEW seed_now AS
SELECT to_char(now() AT TIME ZONE 'utc', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS iso,
       extract(epoch FROM now())::bigint AS unix;

CREATE TEMP VIEW seed_admin AS
SELECT id FROM users WHERE role = 'admin' AND active ORDER BY username LIMIT 1;

INSERT INTO company_compartments(id, wiki_id, company_id, display_name, created_at, receives_contributions)
SELECT 'example-compartment', 'pilot-insight', 'company-a', 'Empresa A (sintética)', iso, true FROM seed_now
ON CONFLICT DO NOTHING;

CREATE TEMP TABLE seed_fragments(n text, project text, client text, title text, body text);
INSERT INTO seed_fragments VALUES
  ('alfa-1', 'pilot-project-alfa', 'pilot-client-alfa', 'Moneda del portal Alfa',
   'En el proyecto ficticio Alfa los montos del portal se muestran en dólares con dos decimales.'),
  ('alfa-2', 'pilot-project-alfa', 'pilot-client-alfa', 'Cierre mensual de Alfa',
   'En el proyecto ficticio Alfa el cierre mensual ocurre el día veinticinco de cada mes.'),
  ('beta-1', 'pilot-project-beta', 'pilot-client-beta', 'Color del tablero Beta',
   'En el proyecto ficticio Beta el tablero principal usa el color morado.');

INSERT INTO original_sources
  (id, wiki_id, body, content_hash, origin_kind, origin_ref, project_id, contributor_id, received_at)
SELECT 'src-' || f.n, 'pilot-insight', f.body, encode(sha256(convert_to(f.body, 'UTF8')), 'hex'),
       'seed', 'spec-016', f.project, a.id, n.iso
FROM seed_fragments f, seed_admin a, seed_now n
ON CONFLICT (id) DO NOTHING;

INSERT INTO records
  (id, wiki_id, company_id, kind, title, project_id, client_id, head_revision_id, generation, state)
SELECT 'rec-' || n, 'pilot-insight', 'company-a', 'note', title, project, client, 'rev-' || n, 1, 'active'
FROM seed_fragments
ON CONFLICT (id) DO NOTHING;

INSERT INTO revisions(id, record_id, body_markdown, author_id, created_at, epistemic_kind)
SELECT 'rev-' || f.n, 'rec-' || f.n, f.body, a.id, n.iso, 'assumption'
FROM seed_fragments f, seed_admin a, seed_now n
ON CONFLICT (id) DO NOTHING;

INSERT INTO source_references(revision_id, source_id)
SELECT 'rev-' || n, 'src-' || n FROM seed_fragments
ON CONFLICT DO NOTHING;

INSERT INTO company_fragments
  (id, wiki_id, company_id, project_id, record_id, revision_id, projected_text, projection_hash, classification, created_by, created_at)
SELECT 'frag-' || f.n, 'pilot-insight', 'company-a', f.project, 'rec-' || f.n, 'rev-' || f.n,
       f.title || E'\n\n' || f.body,
       encode(sha256(convert_to(f.title || E'\n\n' || f.body, 'UTF8')), 'hex'),
       'enterprise_llmwiki', a.id, n.iso
FROM seed_fragments f, seed_admin a, seed_now n
ON CONFLICT (id) DO NOTHING;

-- Same job Brain queues for a new revision, so semantic search can index these records.
INSERT INTO semantic_index_jobs
  (record_id, revision_id, profile_id, state, attempts, next_attempt_at, updated_at)
SELECT 'rec-' || f.n, 'rev-' || f.n, p.profile_id, 'pending', 0, 0, n.iso
FROM seed_fragments f, semantic_profiles p, seed_now n
ON CONFLICT (revision_id, profile_id) DO NOTHING;

COMMIT;
