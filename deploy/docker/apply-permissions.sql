-- Makes SIPI Brain's permissions match config/whitelist.json (spec 016).
-- Run by apply-permissions.ps1 as the postgres user, with the file copied to /tmp/whitelist.json.
-- Only rows whose id starts with 'file-' are touched. Rows that left the file are revoked,
-- never deleted, so the history stays. All or nothing.
\set ON_ERROR_STOP on
\set doc `cat /tmp/whitelist.json`
\set wiki pilot-insight
BEGIN;
-- psql does not substitute variables inside DO bodies, so the wiki goes in a setting.
SELECT set_config('sipi.wiki', :'wiki', true);

CREATE TEMP TABLE entry AS
SELECT e->>'authorization_id' AS id,
       e->>'agent_id' AS agent_id,
       e->>'company_id' AS company_id,
       e->>'project_id' AS project_id,
       e->>'purpose' AS purpose,
       COALESCE(e->>'access', 'read') AS access,
       (e->>'expires_at')::timestamptz AS expires_at,
       COALESCE(e->'person_emails', '[]'::jsonb) AS emails
FROM jsonb_array_elements(:'doc'::jsonb->'authorizations') AS e
WHERE e->>'decision' = 'approved'
  AND COALESCE((e->>'revoked')::boolean, false) = false
  AND ((e->>'expires_at') IS NULL OR (e->>'expires_at')::timestamptz > now());

CREATE TEMP TABLE admin AS
SELECT id FROM users WHERE role = 'admin' AND active ORDER BY username LIMIT 1;

DO $$
DECLARE bad text;
BEGIN
  IF NOT EXISTS (SELECT 1 FROM admin) THEN
    RAISE EXCEPTION 'Create the administrator first (sipibrain bootstrap-admin)';
  END IF;
  SELECT string_agg(DISTINCT e.id || ': company ' || e.company_id || ' or project ' || e.project_id
                    || ' does not exist in SIPI Brain', '; ') INTO bad
  FROM entry e
  WHERE NOT EXISTS (SELECT 1 FROM company_compartments c
                    WHERE c.wiki_id = current_setting('sipi.wiki') AND c.company_id = e.company_id)
     OR NOT EXISTS (SELECT 1 FROM projects p WHERE p.id = e.project_id);
  IF bad IS NOT NULL THEN
    RAISE EXCEPTION '%. Load examples.sql or ask for the company to be created.', bad;
  END IF;
  SELECT string_agg(DISTINCT e.id || ': ' || m.email || ' has no user in SIPI Brain', '; ') INTO bad
  FROM entry e, jsonb_array_elements_text(e.emails) AS m(email)
  WHERE e.access = 'write'
    AND NOT EXISTS (SELECT 1 FROM person_email_assignments p WHERE p.email = lower(m.email));
  IF bad IS NOT NULL THEN
    RAISE EXCEPTION '%. Associate each email with a user first.', bad;
  END IF;
END
$$;

CREATE TEMP TABLE now_at AS
SELECT extract(epoch FROM now())::bigint AS unix,
       to_char(now() AT TIME ZONE 'utc', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS iso;

CREATE TEMP TABLE wanted(id text, kind text, subject text, company_id text, project_id text,
                         action text, purpose text, expires bigint);

-- Agents that read: they receive the project, and the wiki's agent exports for that purpose.
INSERT INTO wanted
SELECT 'file-receive-' || id, 'agent', agent_id, company_id, project_id, 'receive', purpose,
       extract(epoch FROM expires_at)::bigint
FROM entry WHERE access = 'read';

INSERT INTO wanted
SELECT 'file-export-' || company_id || '-' || purpose, 'agent',
       (SELECT agent_id FROM wikis WHERE id = :'wiki'), company_id, NULL, 'export', purpose,
       max(extract(epoch FROM expires_at)::bigint)
FROM entry WHERE access = 'read'
GROUP BY company_id, purpose;

-- People who contribute through a write entry: they write and read that project.
INSERT INTO wanted
SELECT 'file-' || a.action || '-' || e.id || '-' || u.user_id, 'user', u.user_id, e.company_id,
       e.project_id, a.action, NULL, extract(epoch FROM e.expires_at)::bigint
FROM entry e
CROSS JOIN LATERAL jsonb_array_elements_text(e.emails) AS m(email)
JOIN person_email_assignments u ON u.email = lower(m.email)
CROSS JOIN (VALUES ('write'), ('read')) AS a(action)
WHERE e.access = 'write';

-- The administrator reads everything in each company named by the file.
INSERT INTO wanted
SELECT DISTINCT 'file-admin-read-' || e.company_id, 'user', (SELECT id FROM admin), e.company_id,
       NULL::text, 'read', NULL::text, NULL::bigint
FROM entry e;

-- Agents and people named by the file.
INSERT INTO agents(id, name, active)
SELECT DISTINCT agent_id, agent_id, true FROM entry
ON CONFLICT (id) DO NOTHING;

INSERT INTO wiki_assignments(user_id, wiki_id, assigned_by, assigned_at)
SELECT DISTINCT w.subject, :'wiki', (SELECT id FROM admin), n.iso
FROM wanted w, now_at n WHERE w.kind = 'user' AND w.action = 'write'
ON CONFLICT DO NOTHING;

-- Left the file: revoked, not deleted.
UPDATE company_permissions p SET revoked_at = n.unix
FROM now_at n
WHERE p.id LIKE 'file-%' AND p.revoked_at IS NULL
  AND p.id NOT IN (SELECT id FROM wanted);

INSERT INTO company_permissions
  (id, subject_kind, subject_id, wiki_id, company_id, project_id, action, purpose,
   granted_by, granted_at, expires_at)
SELECT w.id, w.kind, w.subject, :'wiki', w.company_id, w.project_id, w.action, w.purpose,
       (SELECT id FROM admin), n.unix, w.expires
FROM wanted w, now_at n
ON CONFLICT (id) DO UPDATE
  SET expires_at = EXCLUDED.expires_at, revoked_at = NULL;

SELECT count(*) FILTER (WHERE revoked_at IS NULL) AS active_file_permissions
FROM company_permissions WHERE id LIKE 'file-%';
COMMIT;
