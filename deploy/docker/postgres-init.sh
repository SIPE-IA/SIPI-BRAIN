#!/bin/sh
# Runs once, on an empty volume. Same roles and grants as deploy/install.ps1.
set -eu
psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" \
  -v migrator_password="$MIGRATOR_PASSWORD" -v runtime_password="$RUNTIME_PASSWORD" <<'SQL'
CREATE ROLE sipibrain_migrator LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD :'migrator_password';
CREATE ROLE sipibrain_runtime LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD :'runtime_password';
CREATE EXTENSION IF NOT EXISTS vector;
REVOKE ALL ON DATABASE sipibrain FROM PUBLIC;
GRANT CONNECT ON DATABASE sipibrain TO sipibrain_migrator, sipibrain_runtime;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE, CREATE ON SCHEMA public TO sipibrain_migrator;
GRANT USAGE ON SCHEMA public TO sipibrain_runtime;
ALTER DEFAULT PRIVILEGES FOR ROLE sipibrain_migrator IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO sipibrain_runtime;
ALTER DEFAULT PRIVILEGES FOR ROLE sipibrain_migrator IN SCHEMA public GRANT USAGE, SELECT ON SEQUENCES TO sipibrain_runtime;
SQL
