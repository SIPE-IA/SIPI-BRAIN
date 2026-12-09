import hashlib
import json
import os
from pathlib import Path
import sqlite3
import tempfile
import unittest
from contextlib import closing

from generate import generate


FIXTURE = Path(__file__).resolve().parent


class BaselineFixtureTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        scratch = Path(os.environ["SIPI_FIXTURE_TEST_SCRATCH"])
        cls.output = Path(tempfile.mkdtemp(prefix="case-", dir=scratch)) / "sources"
        generate(cls.output)
        print(f"fixture output: {cls.output}")

    def connect(self, fixture):
        return closing(sqlite3.connect((self.output / fixture).as_uri() + "?mode=ro", uri=True))

    def test_archive_and_sqlx_history(self):
        manifest = json.loads((FIXTURE / "manifest.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest["baseline"], "0bd7dd28dd5f09ed4356fd8a2df7f0eca8fe363a")
        versions = [(row["version"], row["sha384"]) for row in manifest["migrations"]]
        self.assertEqual([v for v, _ in versions], [1, 2, 3, 4, 5, 6, 7, 9, 10, 12, 13])
        for row in manifest["migrations"]:
            blob = (FIXTURE / "migrations" / row["file"]).read_bytes()
            self.assertEqual(hashlib.sha256(blob).hexdigest(), row["sha256"])
            self.assertEqual(hashlib.sha384(blob).hexdigest(), row["sha384"])
        with self.connect("representative.db") as db:
            applied = db.execute(
                "SELECT version, lower(hex(checksum)) FROM _sqlx_migrations WHERE success=1 ORDER BY version"
            ).fetchall()
            self.assertEqual(applied, versions)

    def test_crlf_checkout_matches_known_windows_ledger(self):
        manifest = json.loads((FIXTURE / "manifest.json").read_text(encoding="utf-8"))
        expected = []
        for row in manifest["migrations"]:
            blob = (FIXTURE / "migrations" / row["file"]).read_bytes()
            converted = blob.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
            self.assertEqual(hashlib.sha384(converted).hexdigest(), row["sha384_crlf"])
            expected.append((row["version"], row["sha384_crlf"]))
        with self.connect("crlf-ledger.db") as db:
            self.assertEqual(db.execute(
                "SELECT version, lower(hex(checksum)) FROM _sqlx_migrations WHERE success=1 ORDER BY version"
            ).fetchall(), expected)
            self.assertEqual(db.execute("PRAGMA foreign_key_check").fetchall(), [])

    def test_representative_source_covers_all_business_tables(self):
        with self.connect("representative.db") as db:
            self.assertEqual(db.execute("PRAGMA integrity_check").fetchall(), [("ok",)])
            self.assertEqual(db.execute("PRAGMA foreign_key_check").fetchall(), [])
            business = db.execute(
                "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT IN ('sqlite_sequence','_sqlx_migrations')"
            ).fetchall()
            self.assertGreater(len(business), 20)
            for table, in business:
                self.assertGreater(db.execute(f'SELECT count(*) FROM "{table}"').fetchone()[0], 0, table)
            rows = db.execute(
                "SELECT id,client_id,project_id FROM records WHERE wiki_id='wiki-a' ORDER BY id"
            ).fetchall()
            self.assertEqual(rows, [
                ("r-010", None, None), ("r-020", "client-a", "project-a"),
                ("r-030", None, "project-global"),
            ])
            for body, digest in db.execute("SELECT body,content_hash FROM original_sources"):
                self.assertEqual(hashlib.sha256(body.encode()).hexdigest(), digest)
            self.assertIsNone(db.execute(
                "SELECT locator FROM source_references WHERE revision_id='rev-020-2'"
            ).fetchone()[0])
            self.assertEqual(db.execute(
                "SELECT user_id,wiki_id FROM wiki_assignments ORDER BY user_id,wiki_id"
            ).fetchall(), [("editor-a","wiki-a"), ("editor-b","wiki-b")])

    def test_empty_and_rejected_source_variants(self):
        with self.connect("empty.db") as db:
            self.assertEqual(db.execute("SELECT count(*) FROM users").fetchone()[0], 0)
            self.assertEqual(db.execute("SELECT max(version) FROM _sqlx_migrations").fetchone()[0], 13)
        with self.connect("unsupported.db") as db:
            self.assertEqual(db.execute("SELECT max(version) FROM _sqlx_migrations").fetchone()[0], 12)
        with self.connect("broken-reference.db") as db:
            self.assertEqual(db.execute("PRAGMA foreign_key_check").fetchone()[0], "records")
        with self.connect("legacy-author.db") as db:
            self.assertEqual(db.execute(
                "SELECT u.active,u.insight_technical_author FROM users u JOIN insight_principals p ON p.author_id=u.id"
            ).fetchall(), [(0, 0)])
        with self.connect("corrupt.db") as db:
            with self.assertRaises(sqlite3.DatabaseError):
                db.execute("PRAGMA integrity_check").fetchall()

    def test_generation_refuses_an_existing_destination(self):
        with self.assertRaises(FileExistsError):
            generate(self.output)
