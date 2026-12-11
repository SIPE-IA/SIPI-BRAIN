-- Synthetic data for the two-Codex test. Needs `seed-pilot` and the users admin, kevin and
-- vanessa. Safe to run again. Everything here is invented. Run as the postgres user:
-- docker compose exec -T postgres psql -q -U postgres -d sipibrain < seed.sql
\set ON_ERROR_STOP on
BEGIN;

DO $$
BEGIN
  IF (SELECT count(*) FROM users WHERE username IN ('admin', 'kevin', 'vanessa') AND active) <> 3 THEN
    RAISE EXCEPTION 'Create the users admin, kevin and vanessa first';
  END IF;
  IF NOT EXISTS (SELECT 1 FROM wikis WHERE id = 'pilot-insight') THEN
    RAISE EXCEPTION 'Run `sipibrain seed-pilot --synthetic` first';
  END IF;
END
$$;

CREATE TEMP VIEW seed_now AS
SELECT to_char(now() AT TIME ZONE 'utc', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS iso,
       extract(epoch FROM now())::bigint AS unix,
       extract(epoch FROM now() + interval '30 days')::bigint AS expires;

INSERT INTO agents(id, name, active) VALUES
  ('cli-kevin', 'Codex de Kevin', true),
  ('cli-vanessa', 'Codex de Vanessa', true)
ON CONFLICT (id) DO NOTHING;

INSERT INTO company_compartments(id, wiki_id, company_id, display_name, created_at, receives_contributions)
SELECT 'seed-compartment', 'pilot-insight', 'company-a', 'Empresa A (sintética)', iso, true FROM seed_now
ON CONFLICT DO NOTHING;

INSERT INTO wiki_assignments(user_id, wiki_id, assigned_by, assigned_at)
SELECT u.id, 'pilot-insight', a.id, n.iso
FROM users u, users a, seed_now n
WHERE u.username IN ('kevin', 'vanessa') AND a.username = 'admin'
ON CONFLICT DO NOTHING;

INSERT INTO person_email_assignments(email, user_id, assigned_by, assigned_at)
SELECT u.username || '@example.test', u.id, a.id, n.iso
FROM users u, users a, seed_now n
WHERE u.username IN ('kevin', 'vanessa') AND a.username = 'admin'
  AND NOT EXISTS (SELECT 1 FROM person_email_assignments p WHERE p.email = u.username || '@example.test');

-- Brain's side of the permissions; Nexus checks its own whitelist as well.
WITH wanted(id, kind, subject, project, action, purpose) AS (
  SELECT 'seed-export', 'agent', (SELECT agent_id FROM wikis WHERE id = 'pilot-insight'), NULL, 'export', 'estimate'
  UNION ALL VALUES
    ('seed-receive-kevin-alfa', 'agent', 'cli-kevin', 'pilot-project-alfa', 'receive', 'estimate'),
    ('seed-receive-kevin-beta', 'agent', 'cli-kevin', 'pilot-project-beta', 'receive', 'estimate'),
    ('seed-receive-vanessa-alfa', 'agent', 'cli-vanessa', 'pilot-project-alfa', 'receive', 'estimate')
  UNION ALL
  SELECT 'seed-write-' || username, 'user', id, 'pilot-project-alfa', 'write', NULL
  FROM users WHERE username IN ('kevin', 'vanessa')
  UNION ALL
  SELECT 'seed-read-' || username, 'user', id,
         CASE username WHEN 'vanessa' THEN 'pilot-project-alfa' END, 'read', NULL
  FROM users WHERE username IN ('admin', 'kevin', 'vanessa')
)
INSERT INTO company_permissions
  (id, subject_kind, subject_id, wiki_id, company_id, project_id, action, purpose, granted_by, granted_at, expires_at)
SELECT w.id, w.kind, w.subject, 'pilot-insight', 'company-a', w.project, w.action, w.purpose, a.id, n.unix, n.expires
FROM wanted w, users a, seed_now n
WHERE a.username = 'admin'
ON CONFLICT (id) DO NOTHING;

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
       'seed', 'spec-015', f.project, a.id, n.iso
FROM seed_fragments f, users a, seed_now n
WHERE a.username = 'admin'
ON CONFLICT (id) DO NOTHING;

INSERT INTO records
  (id, wiki_id, company_id, kind, title, project_id, client_id, head_revision_id, generation, state)
SELECT 'rec-' || n, 'pilot-insight', 'company-a', 'note', title, project, client, 'rev-' || n, 1, 'active'
FROM seed_fragments
ON CONFLICT (id) DO NOTHING;

INSERT INTO revisions(id, record_id, body_markdown, author_id, created_at, epistemic_kind)
SELECT 'rev-' || f.n, 'rec-' || f.n, f.body, a.id, n.iso, 'assumption'
FROM seed_fragments f, users a, seed_now n
WHERE a.username = 'admin'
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
FROM seed_fragments f, users a, seed_now n
WHERE a.username = 'admin'
ON CONFLICT (id) DO NOTHING;

-- Same job Brain queues for a new revision, so semantic search can index these records.
INSERT INTO semantic_index_jobs
  (record_id, revision_id, profile_id, state, attempts, next_attempt_at, updated_at)
SELECT 'rec-' || f.n, 'rev-' || f.n, p.profile_id, 'pending', 0, 0, n.iso
FROM seed_fragments f, semantic_profiles p, seed_now n
ON CONFLICT (revision_id, profile_id) DO NOTHING;

COMMIT;
