"""Build disposable SQLite sources for migration contract tests."""

import argparse
from contextlib import closing
import hashlib
import json
from pathlib import Path
import sqlite3


ROOT = Path(__file__).resolve().parent
INSTALLED = "2000-01-01 00:00:00"
LEDGER = """
CREATE TABLE _sqlx_migrations (
    version BIGINT PRIMARY KEY,
    description TEXT NOT NULL,
    installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    success BOOLEAN NOT NULL,
    checksum BLOB NOT NULL,
    execution_time BIGINT NOT NULL
);
"""
OLD_AUTHOR = """
INSERT INTO agents(id,name) VALUES ('legacy-agent','Synthetic legacy agent');
INSERT INTO users(id,username,password_hash,active,role)
    VALUES ('legacy-user','legacy-author','not-a-password-hash',0,'programmer');
INSERT INTO insight_principals VALUES ('legacy-agent','legacy-user');
"""


def read_archive(*, crlf=False):
    manifest = json.loads((ROOT / "manifest.json").read_text(encoding="utf-8"))
    migrations = []
    for entry in manifest["migrations"]:
        data = (ROOT / "migrations" / entry["file"]).read_bytes()
        for name in ("sha256", "sha384"):
            if hashlib.new(name, data).hexdigest() != entry[name]:
                raise ValueError(f"Invalid {name} digest for archived migration {entry['file']}")
        if crlf:
            data = data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
            if hashlib.sha384(data).hexdigest() != entry["sha384_crlf"]:
                raise ValueError(f"Invalid CRLF digest for archived migration {entry['file']}")
        migrations.append((entry, data))
    return migrations


def initialize(path, migrations, *, before_0010=None, seed=None):
    with closing(sqlite3.connect(path)) as conn:
        conn.execute("PRAGMA foreign_keys = ON")
        conn.executescript(LEDGER)
        for entry, sql in migrations:
            if entry["version"] == 10 and before_0010 is not None:
                conn.executescript(before_0010)
            conn.executescript(sql.decode("utf-8"))
            conn.execute(
                "INSERT INTO _sqlx_migrations VALUES (?, ?, ?, TRUE, ?, 0)",
                (
                    entry["version"], Path(entry["file"]).stem.split("_", 1)[1].replace("_", " "),
                    INSTALLED, hashlib.sha384(sql).digest(),
                ),
            )
            conn.commit()
        if seed is not None:
            conn.executescript(seed)
        if conn.execute("PRAGMA integrity_check").fetchall() != [("ok",)] or conn.execute(
            "PRAGMA foreign_key_check"
        ).fetchall():
            raise ValueError(f"Fixture is not valid SQLite: {path.name}")


def generate(output):
    """Generate all fixtures in a new directory; never open an existing DB for writing."""
    output = Path(output)
    migrations = read_archive()
    seed = (ROOT / "seed.sql").read_text(encoding="utf-8")
    output.mkdir()
    initialize(output / "representative.db", migrations, seed=seed)
    initialize(output / "empty.db", migrations)
    initialize(output / "crlf-ledger.db", read_archive(crlf=True))
    initialize(output / "unsupported.db", migrations[:-1])
    initialize(output / "legacy-author.db", migrations, before_0010=OLD_AUTHOR)

    bad_reference = output / "broken-reference.db"
    with closing(sqlite3.connect(output / "representative.db")) as src:
        with closing(sqlite3.connect(bad_reference)) as dst:
            src.backup(dst)
            dst.execute("PRAGMA foreign_keys=OFF")
            dst.execute("UPDATE records SET head_revision_id=? WHERE id=?", ("missing-head", "r-010"))
            dst.commit()

    (output / "corrupt.db").write_bytes(b"not a SQLite database\x00" + bytes(512))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory outside the repository")
    args = parser.parse_args()
    generate(args.output)


if __name__ == "__main__":
    main()
