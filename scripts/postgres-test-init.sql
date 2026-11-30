\set ON_ERROR_STOP on
\getenv provision_password POSTGRES_PASSWORD
\getenv migrator_password SIPIBRAIN_TEST_PG_MIGRATOR_PASSWORD
\getenv runtime_password SIPIBRAIN_TEST_PG_RUNTIME_PASSWORD

BEGIN;
SET LOCAL log_statement = 'none';
SET LOCAL log_min_error_statement = 'panic';

DO $$
BEGIN
  IF current_database() <> 'sipibrain_test' OR current_user <> 'sipibrain_test_provision' THEN
    RAISE EXCEPTION 'Refusing to initialize an unexpected test database or provisioning role';
  END IF;
  IF current_setting('server_version_num') <> '180007' THEN
    RAISE EXCEPTION 'Expected PostgreSQL 18.7';
  END IF;
END
$$;

SELECT (:'provision_password' <> :'migrator_password'
        AND :'provision_password' <> :'runtime_password'
        AND :'migrator_password' <> :'runtime_password'
        AND length(:'migrator_password') > 0
        AND length(:'runtime_password') > 0) AS credentials_are_distinct
\gset
\if :credentials_are_distinct
\else
DO $$ BEGIN RAISE EXCEPTION 'Test roles require distinct, nonempty credentials'; END $$;
\endif

CREATE EXTENSION vector WITH SCHEMA public VERSION '0.8.7';

CREATE ROLE sipibrain_test_migrator
  LOGIN PASSWORD :'migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
CREATE ROLE sipibrain_test_runtime
  LOGIN PASSWORD :'runtime_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;

REVOKE ALL ON DATABASE sipibrain_test FROM PUBLIC;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT CONNECT ON DATABASE sipibrain_test TO sipibrain_test_migrator, sipibrain_test_runtime;
GRANT USAGE ON SCHEMA public TO sipibrain_test_migrator, sipibrain_test_runtime;
GRANT CREATE ON SCHEMA public TO sipibrain_test_migrator;

-- Subsequent fixture migrations explicitly grant table privileges. Runtime must
-- not receive business writes from initialization or inherit the provisioning role.
COMMIT;
