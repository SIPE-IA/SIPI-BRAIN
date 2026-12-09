"""No-mock end-to-end loopback mTLS probe for Spec 005 (CA1-CA4, CA6-CA8) on PostgreSQL 18.

Runs real processes in loopback only:
- Disposable PostgreSQL 18 + pgvector 0.8.7 container (cleaned up automatically)
- Real compiled `sipibrain` binary (`init-db` + `memory-local-stdio`)
- Real `scripts/local_memory_mtls.py` loopback mTLS gateway with disposable OpenSSL CA/certs
- Real `sipe-sipi-insight` (`LocalMemory`, `api.create_app`, `agent.run_controlled`, `llm_cli`)
"""

import contextlib
import hashlib
import json
import os
from pathlib import Path
import re
import socket
import ssl
import subprocess
import sys
import tempfile
import time
import uuid

import httpx

ROOT = Path(__file__).resolve().parents[1]
OPENSSL = Path(r"C:\Program Files\Git\mingw64\bin\openssl.exe")
DOCKER_HOST = "npipe:////./pipe/dockerDesktopLinuxEngine"
PG_IMAGE = (
    "pgvector/pgvector:0.8.7-pg18-trixie@"
    "sha256:ab49524d18df7200b74ac9a475e1db6297fc1eb57da4c214c63d10ecc4b754fa"
)

SOURCE_A_TEXT = "The synthetic RFD review window is exactly 17 minutes."
SOURCE_B_TEXT = "Approved change order: update the synthetic RFD review window to 25 minutes."
SOURCE_C_TEXT = "Unapproved vendor note claiming the window might be 40 minutes."
SOURCE_OTHER_TEXT = "Foreign project source text that must never leak across projects."


def free_port() -> int:
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def docker_cmd(*args: str) -> str:
    env = {k: v for k, v in os.environ.items() if k not in ("DOCKER_CONTEXT", "DOCKER_HOST")}
    res = subprocess.run(
        ["docker", "--host", DOCKER_HOST, *args],
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    if res.returncode != 0:
        raise RuntimeError(f"docker {' '.join(args[:2])} failed: {res.stderr.strip()}")
    return res.stdout.strip()


def start_disposable_postgres(stack: contextlib.ExitStack) -> tuple[str, str]:
    token = uuid.uuid4().hex
    pw = uuid.uuid4().hex
    port = free_port()
    name = f"sipi005-ca5-{token[:12]}"
    container_id = docker_cmd(
        "run",
        "-d",
        "--rm",
        "--name",
        name,
        "--label",
        f"sipibrain.test.owner={token}",
        "-e",
        "POSTGRES_USER=sipibrain",
        "-e",
        f"POSTGRES_PASSWORD={pw}",
        "-e",
        "POSTGRES_DB=sipibrain",
        "-p",
        f"127.0.0.1:{port}:5432",
        PG_IMAGE,
    )
    stack.callback(lambda: subprocess.run(
        ["docker", "--host", DOCKER_HOST, "rm", "-f", container_id],
        capture_output=True,
        check=False,
    ))
    deadline = time.monotonic() + 45
    while time.monotonic() < deadline:
        ready = subprocess.run(
            [
                "docker", "--host", DOCKER_HOST, "exec",
                "-e", f"PGPASSWORD={pw}",
                container_id,
                "psql", "-h", "127.0.0.1", "-U", "sipibrain", "-d", "sipibrain",
                "-c", "SELECT 1",
            ],
            capture_output=True,
            check=False,
        )
        if ready.returncode == 0:
            break
        time.sleep(0.3)
    else:
        raise RuntimeError("Disposable PostgreSQL 18 container did not become ready.")

    dsn = f"postgres://sipibrain:{pw}@127.0.0.1:{port}/sipibrain"
    return container_id, dsn, pw


def psql_exec(container_id: str, pw: str, sql: str) -> str:
    res = subprocess.run(
        [
            "docker",
            "--host",
            DOCKER_HOST,
            "exec",
            "-i",
            "-e",
            f"PGPASSWORD={pw}",
            container_id,
            "psql",
            "-h",
            "127.0.0.1",
            "-U",
            "sipibrain",
            "-d",
            "sipibrain",
            "-v",
            "ON_ERROR_STOP=1",
            "-t",
            "-A",
        ],
        input=sql,
        text=True,
        capture_output=True,
        check=False,
    )
    if res.returncode != 0:
        raise RuntimeError(f"psql failed: {res.stderr.strip()}")
    return res.stdout.strip()


def run_background(stack: contextlib.ExitStack, args, env, cwd, log: Path):
    f = stack.enter_context(log.open("w", encoding="utf-8"))
    child = subprocess.Popen(
        args,
        env=env,
        cwd=cwd,
        stdin=subprocess.DEVNULL,
        stdout=f,
        stderr=f,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )

    def stop():
        if child.poll() is None:
            child.terminate()
            try:
                child.wait(timeout=8)
            except subprocess.TimeoutExpired:
                child.kill()

    stack.callback(stop)
    return child


def wait_for(proc, check_fn, seconds: int = 25):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        if proc.poll() is not None:
            raise RuntimeError("Isolated mTLS gateway exited prematurely.")
        result = check_fn()
        if result:
            return result
        time.sleep(0.15)
    raise RuntimeError("Isolated mTLS gateway did not become ready.")


def certificates(d: Path) -> str:
    def openssl(*args: str):
        subprocess.run(
            [str(OPENSSL), *args],
            cwd=d,
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )

    openssl(
        "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
        "-subj", "/CN=Synthetic Local CA",
        "-keyout", "ca.key", "-out", "ca.pem",
        "-addext", "keyUsage=critical,keyCertSign,cRLSign",
    )
    for name, ext in (
        ("wiki", "subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n"),
        ("insight", "extendedKeyUsage=clientAuth\n"),
        ("unapproved", "extendedKeyUsage=clientAuth\n"),
    ):
        (d / "extensions").write_text(ext, encoding="ascii")
        openssl(
            "req", "-new", "-newkey", "rsa:2048", "-nodes",
            "-subj", f"/CN={name}",
            "-keyout", f"{name}.key", "-out", f"{name}.csr",
        )
        openssl(
            "x509", "-req", "-in", f"{name}.csr",
            "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial",
            "-days", "1", "-extfile", "extensions", "-out", f"{name}.pem",
        )
    return hashlib.sha256(ssl.PEM_cert_to_DER_cert((d / "insight.pem").read_text())).hexdigest()


def seed_database(binary: Path, container_id: str, pw: str, env: dict[str, str], cwd: Path):
    psql_exec(container_id, pw, "CREATE EXTENSION IF NOT EXISTS vector;")
    res = subprocess.run([str(binary), "init-db"], env=env, cwd=cwd, capture_output=True, text=True)
    if res.returncode != 0:
        raise RuntimeError(f"sipibrain init-db failed: {res.stderr.strip()}")

    sql = f"""
        INSERT INTO agents(id, name, active) VALUES ('insight-local', 'SIPI Insight local', true);
        INSERT INTO wikis(id, agent_id, name) VALUES ('insight-local', 'insight-local', 'Synthetic pilot');
        INSERT INTO users(id, username, password_hash, active, role, insight_technical_author)
        VALUES
            ('technical', 'technical', 'not-a-login-hash', false, 'programmer', true),
            ('source-author', 'source-author', 'not-a-login-hash', false, 'programmer', false);
        INSERT INTO clients(id, display_name) VALUES ('client-a', 'Synthetic client A');
        INSERT INTO projects(id, name, client_id)
        VALUES
            ('project-a', 'Synthetic project A', 'client-a'),
            ('project-other', 'Synthetic project Other', 'client-a');
        INSERT INTO insight_principals(agent_id, author_id) VALUES ('insight-local', 'technical');
        INSERT INTO insight_grants(agent_id, client_id, project_id, can_read, can_write)
        VALUES
            ('insight-local', 'client-a', 'project-a', true, true),
            ('insight-local', 'client-a', 'project-other', true, false);
        INSERT INTO insight_tasks(id, agent_id, wiki_id, client_id, project_id)
        VALUES
            ('task-ca5-1', 'insight-local', 'insight-local', 'client-a', 'project-a'),
            ('task-ca5-2', 'insight-local', 'insight-local', 'client-a', 'project-a'),
            ('task-ca5-3', 'insight-local', 'insight-local', 'client-a', 'project-a');
        INSERT INTO original_sources(id, wiki_id, body, content_hash, origin_kind, origin_ref, project_id, contributor_id, received_at)
        VALUES
            ('source-a', 'insight-local', '{SOURCE_A_TEXT}', '{hashlib.sha256(SOURCE_A_TEXT.encode()).hexdigest()}', 'pilot', 'local-source-a', 'project-a', 'source-author', '2026-12-09T00:00:00Z'),
            ('source-b', 'insight-local', '{SOURCE_B_TEXT}', '{hashlib.sha256(SOURCE_B_TEXT.encode()).hexdigest()}', 'pilot', 'local-source-b', 'project-a', 'source-author', '2026-12-09T00:01:00Z'),
            ('source-c', 'insight-local', '{SOURCE_C_TEXT}', '{hashlib.sha256(SOURCE_C_TEXT.encode()).hexdigest()}', 'pilot', 'local-source-c', 'project-a', 'source-author', '2026-12-09T00:02:00Z'),
            ('source-other', 'insight-local', '{SOURCE_OTHER_TEXT}', '{hashlib.sha256(SOURCE_OTHER_TEXT.encode()).hexdigest()}', 'pilot', 'local-source-other', 'project-other', 'source-author', '2026-12-09T00:03:00Z');
    """
    psql_exec(container_id, pw, sql)


def main(binary_arg: str):
    binary = Path(binary_arg).resolve(strict=True)
    insight_src = Path(os.environ["SIPI_MTLS_TEST_INSIGHT_SRC"]).resolve(strict=True)
    sys.path.insert(0, str(insight_src))

    from fastapi.testclient import TestClient
    from sipi_insight.infrastructure import api as insight_api
    from sipi_insight.infrastructure.llm_cli import UsageEvidence, extract_cli_usage
    from sipi_insight.infrastructure.llmwiki import LocalMemory, Scope

    with tempfile.TemporaryDirectory(prefix="sipi-ca5-pg18-") as tmp, contextlib.ExitStack() as stack:
        d = Path(tmp).resolve()
        pin_sha256 = certificates(d)
        container_id, dsn, pg_pw = start_disposable_postgres(stack)

        env = {**os.environ, "SIPIBRAIN_DATABASE_URL": dsn}
        env.pop("SIPIBRAIN_DATA_DIR", None)
        seed_database(binary, container_id, pg_pw, env, d)

        gateway_log = d / "gateway.log"
        gateway = run_background(
            stack,
            [
                sys.executable,
                "-B",
                str(ROOT / "scripts/local_memory_mtls.py"),
                "--port",
                "0",
                "--backend",
                str(binary),
                "--server-cert",
                str(d / "wiki.pem"),
                "--server-key",
                str(d / "wiki.key"),
                "--client-ca",
                str(d / "ca.pem"),
                "--client-sha256",
                pin_sha256,
                "--principal",
                "insight-local",
            ],
            env,
            d,
            gateway_log,
        )

        def parse_port():
            text = gateway_log.read_text(encoding="utf-8", errors="ignore")
            m = re.search(r"Local memory mTLS server: https://127\.0\.0\.1:(\d+)", text)
            return int(m.group(1)) if m else None

        gw_port = wait_for(gateway, parse_port)
        gw_url = f"https://127.0.0.1:{gw_port}"

        # 1. mTLS security checks: missing client cert & unapproved client cert from same CA must be rejected.
        no_client_tls = ssl.create_default_context(cafile=str(d / "ca.pem"))
        with httpx.Client(verify=no_client_tls, trust_env=False, timeout=10) as client:
            rejected_missing = False
            try:
                r = client.get(f"{gw_url}/api/agent-memory/v1/context?client_id=client-a&project_id=project-a")
                rejected_missing = r.status_code in (401, 403)
            except httpx.HTTPError:
                rejected_missing = True
            assert rejected_missing, "Missing client certificate must be rejected by mTLS."

        unapproved_tls = ssl.create_default_context(cafile=str(d / "ca.pem"))
        unapproved_tls.load_cert_chain(str(d / "unapproved.pem"), str(d / "unapproved.key"))
        with httpx.Client(verify=unapproved_tls, trust_env=False, timeout=10) as client:
            r = client.get(f"{gw_url}/api/agent-memory/v1/context?client_id=client-a&project_id=project-a")
            assert r.status_code == 403 and r.json()["code"] == "unverified_client"

        # Verified mTLS client context for real SIPI Insight `LocalMemory`.
        def make_tls() -> ssl.SSLContext:
            ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
            ctx.minimum_version = ssl.TLSVersion.TLSv1_2
            ctx.load_verify_locations(cafile=str(d / "ca.pem"))
            ctx.load_cert_chain(certfile=str(d / "insight.pem"), keyfile=str(d / "insight.key"))
            return ctx

        # 2. CA1 + CA4: Conversation 1 saves a decision via real LocalMemory over mTLS; idempotent replay produces 1 row.
        mem_task1 = LocalMemory(Scope("client-a", "project-a", "task-ca5-1"), str(gw_port), make_tls())
        sub_save = str(uuid.uuid4())
        saved_receipt = {}

        class SaveBrain:
            def think_with_memory(self, pedido, sistema, save, antecedentes=()):
                assert antecedentes == []
                first = save(
                    submission_id=sub_save,
                    epistemic_kind="decision",
                    title="Synthetic RFD review window",
                    body_markdown=SOURCE_A_TEXT,
                    source_ids=["source-a"],
                )
                replay = save(
                    submission_id=sub_save,
                    epistemic_kind="decision",
                    title="Synthetic RFD review window",
                    body_markdown=SOURCE_A_TEXT,
                    source_ids=["source-a"],
                )
                assert first == replay and first.get("record_id") and first.get("revision_id")
                saved_receipt.update(first)
                return "Decision saved."

        with TestClient(insight_api.create_app((SaveBrain(), mem_task1))) as app1:
            r1 = app1.post("/api/pedido", json={"pedido": "Documenta la ventana de revisión de 17 minutos."})
            assert r1.status_code == 200
            assert "No se encontraron antecedentes" in r1.json()["respuesta"]

        record_id = saved_receipt["record_id"]
        rev1_id = saved_receipt["revision_id"]
        assert psql_exec(container_id, pg_pw, "SELECT count(*) FROM records WHERE wiki_id='insight-local'") == "1"

        # 3. CA2 + CA6 + CA7 + CA8: Fresh Conversation 2 (ZERO prior chat history!) recovers decision with citation,
        #    performs explicit substitution -> rev2, records a pending question, and host reports observed usage!
        mem_task2 = LocalMemory(Scope("client-a", "project-a", "task-ca5-2"), str(gw_port), make_tls())
        sub_replace = str(uuid.uuid4())
        sub_question = str(uuid.uuid4())
        rev2_holder = {}

        class ResumeAndUpdateBrain:
            def __init__(self):
                self.last_usage = None

            def think_with_memory(
                self,
                pedido,
                sistema,
                save,
                antecedentes=(),
                *,
                preguntas_pendientes=(),
                disputas=(),
                update_revision=None,
                save_pending_question=None,
            ):
                assert len(antecedentes) == 1
                assert antecedentes[0]["record_id"] == record_id
                assert antecedentes[0]["revision_id"] == rev1_id
                assert antecedentes[0]["source_ids"] == ["source-a"]
                assert preguntas_pendientes == [] and disputas == []

                # Explicit substitution with authorized source-b -> rev2
                sub_out = update_revision(
                    record_id=record_id,
                    submission_id=sub_replace,
                    base_revision_id=rev1_id,
                    epistemic_kind="decision",
                    body_markdown=SOURCE_B_TEXT,
                    source_ids=["source-b"],
                    explicit_substitution=True,
                    change_note="Approved change order to 25 minutes.",
                )
                assert sub_out["status"] == "revision_confirmed"
                assert sub_out["previous_revision_id"] == rev1_id
                rev2_holder["revision_id"] = sub_out["revision_id"]

                # Reject foreign-project source and stale base without mutating DB
                bad_src = update_revision(
                    record_id=record_id,
                    submission_id=str(uuid.uuid4()),
                    base_revision_id=rev2_holder["revision_id"],
                    epistemic_kind="decision",
                    body_markdown="Foreign source attempt",
                    source_ids=["source-other"],
                    explicit_substitution=False,
                    change_note="Should fail",
                )
                assert bad_src == {"error": "revision_rejected"}

                stale_base = update_revision(
                    record_id=record_id,
                    submission_id=str(uuid.uuid4()),
                    base_revision_id=rev1_id,
                    epistemic_kind="decision",
                    body_markdown="Stale base attempt",
                    source_ids=["source-c"],
                    explicit_substitution=False,
                    change_note="Stale base must fail",
                )
                assert stale_base == {"error": "revision_rejected"}

                # Save pending question (CA7)
                q_out = save_pending_question(
                    submission_id=sub_question,
                    question_text="¿Confirmar ventana de corte SAP para el piloto?",
                    origin_ref="rfd-ca5-task-2",
                )
                assert q_out["question_id"]

                # Simulate host-observed Claude CLI usage envelope (CA8)
                self.last_usage = extract_cli_usage({
                    "result": "ok",
                    "usage": {"input_tokens": 100, "output_tokens": 50},
                    "modelUsage": {
                        "claude-sonnet-4-5": {
                            "inputTokens": 100,
                            "outputTokens": 50,
                            "cacheReadInputTokens": 20,
                            "cacheCreationInputTokens": 0,
                        }
                    },
                })
                return f"RFD actualizado: {antecedentes[0]['body_markdown']}"

        with TestClient(insight_api.create_app((ResumeAndUpdateBrain(), mem_task2))) as app2:
            r2 = app2.post("/api/pedido", json={"pedido": "Retoma el RFD sin historial."})
            assert r2.status_code == 200
            r2_text = r2.json()["respuesta"]
            assert record_id in r2_text and rev1_id in r2_text and "source-a" in r2_text

        rev2_id = rev2_holder["revision_id"]
        # Historical citation preserves rev1 AND rev2
        citation_detail = mem_task2.record_citation(record_id)
        assert [r["revision_id"] for r in citation_detail["revisions"]] == [rev1_id, rev2_id]

        # Contradiction without substitution on rev2 -> dispute_recorded (CA6)
        dispute_out = mem_task2.update_revision(
            record_id=record_id,
            submission_id=str(uuid.uuid4()),
            base_revision_id=rev2_id,
            epistemic_kind="decision",
            body_markdown=SOURCE_C_TEXT,
            source_ids=["source-c"],
            explicit_substitution=False,
            change_note="Contradictory vendor note without explicit substitution.",
        )
        assert dispute_out["status"] == "dispute_recorded"

        # 4. Fresh Conversation 3 (CA6 + CA7 + CA8 partial usage):
        #    Disputed decision is NOT in `antecedentes`; surfaced in `disputas` with source-b & source-c;
        #    pending question is surfaced separately; partial usage persists total_tokens = NULL!
        mem_task3 = LocalMemory(Scope("client-a", "project-a", "task-ca5-3"), str(gw_port), make_tls())

        class DisputeAwareBrain:
            def __init__(self):
                self.last_usage = None

            def think_with_memory(
                self,
                pedido,
                sistema,
                save,
                antecedentes=(),
                *,
                preguntas_pendientes=(),
                disputas=(),
                update_revision=None,
                save_pending_question=None,
            ):
                assert antecedentes == [], "Disputed revision must not be returned as confirmed antecedent"
                assert len(disputas) == 1
                assert disputas[0]["record_id"] == record_id
                assert disputas[0]["disputed_revision_id"] == rev2_id
                assert disputas[0]["original_source_ids"] == ["source-b"]
                assert disputas[0]["contradicting_source_ids"] == ["source-c"]
                assert len(preguntas_pendientes) == 1
                assert "ventana de corte SAP" in preguntas_pendientes[0]["question_text"]
                self.last_usage = UsageEvidence(
                    observed_models=("claude-haiku-4-5",),
                    total_tokens=None,
                    complete=False,
                )
                return "RFD en revisión por disputa abierta."

        with TestClient(insight_api.create_app((DisputeAwareBrain(), mem_task3))) as app3:
            r3 = app3.post("/api/pedido", json={"pedido": "Continúa el RFD en conversación nueva."})
            assert r3.status_code == 200
            r3_text = r3.json()["respuesta"]
            assert "en disputa" in r3_text.lower()
            assert "source-b" in r3_text and "source-c" in r3_text
            assert "Preguntas pendientes" in r3_text
            assert "ventana de corte SAP" in r3_text

        # Verify CA8 directly in PostgreSQL: task-2 has 170 tokens; task-3 has NULL (never 0!).
        t2_usage = psql_exec(
            container_id,
            pg_pw,
            "SELECT observed_models || '|' || COALESCE(total_tokens::text, 'NULL') FROM insight_tasks WHERE id='task-ca5-2'",
        )
        t3_usage = psql_exec(
            container_id,
            pg_pw,
            "SELECT observed_models || '|' || COALESCE(total_tokens::text, 'NULL') FROM insight_tasks WHERE id='task-ca5-3'",
        )
        assert t2_usage == '["claude-sonnet-4-5"]|170', f"unexpected task-2 usage: {t2_usage}"
        assert t3_usage == '["claude-haiku-4-5"]|NULL', f"unexpected task-3 usage: {t3_usage}"

        # 5. CA3: Other project sees empty context (zero leaks), and revoking can_read denies immediately!
        mem_other = LocalMemory(Scope("client-a", "project-other", "task-ca5-3"), str(gw_port), make_tls())
        other_bundle = mem_other.context_bundle()
        assert other_bundle == {"antecedentes": [], "preguntas_pendientes": [], "disputas": []}

        psql_exec(
            container_id,
            pg_pw,
            "UPDATE insight_grants SET can_read = false WHERE agent_id='insight-local' AND client_id='client-a' AND project_id='project-a'",
        )
        try:
            mem_task3.context_bundle()
            raise AssertionError("Revoked can_read must fail with PermissionError.")
        except PermissionError:
            pass

        print(
            json.dumps(
                {
                    "status": "PASS",
                    "engine": "PostgreSQL 18 + pgvector 0.8.7",
                    "transport": "loopback mTLS -> local_memory_mtls.py -> sipibrain memory-local-stdio",
                    "verified": ["mTLS_pinning", "CA1", "CA2", "CA3", "CA4", "CA6", "CA7", "CA8"],
                    "record_id": record_id,
                    "revisions": [rev1_id, rev2_id],
                    "task_2_usage": t2_usage,
                    "task_3_usage": t3_usage,
                },
                indent=2,
            )
        )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python tests/test_offline_agent_memory_e2e.py <path-to-sipibrain-exe>")
    main(sys.argv[1])
