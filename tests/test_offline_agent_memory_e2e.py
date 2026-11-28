
"""No-mock end-to-end probe against isolated SIPI processes and the local model."""

import contextlib
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import shutil
import socket
import sqlite3
import ssl
import subprocess
import sys
import tempfile
import time

import httpx

ROOT = Path(__file__).resolve().parents[1]
OPENSSL = Path(r"C:\Program Files\Git\mingw64\bin\openssl.exe")
MODEL = "qwen2.5-coder:1.5b"
SOURCE_TEXT = "The synthetic RFD review window is exactly 17 minutes."
PROMPT_SAVE = "Documented decision from source-a: " + SOURCE_TEXT + " Save this confirmed decision as RFD memory."
PROMPT_READ = "Continue the RFD using the previous confirmed decision. State the review window and cite the source."


def port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def wait_for(proc, test, seconds=25):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        if proc.poll() is not None:
            raise RuntimeError("An isolated service exited before becoming ready.")
        try:
            if result := test():
                return result
        except (OSError, httpx.TransportError):
            pass
        time.sleep(.15)
    raise RuntimeError("The isolated service did not become ready.")


def run_background(stack, args, env, cwd, log, tree=False):
    f = stack.enter_context(log.open("w", encoding="utf-8"))
    child = subprocess.Popen(args, env=env, cwd=cwd, stdin=subprocess.DEVNULL, stdout=f, stderr=f,
                             creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    def stop():
        if child.poll() is None:
            if tree:
                subprocess.run(["taskkill", "/PID", str(child.pid), "/T", "/F"],
                               capture_output=True, timeout=10)
            if child.poll() is None:
                child.terminate()
            child.wait(timeout=10)
    stack.callback(stop)
    return child


def certificates(d):
    def openssl(*args):
        subprocess.run([OPENSSL, *args], cwd=d, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1", "-subj", "/CN=Synthetic Local CA",
            "-keyout", "ca.key", "-out", "ca.pem", "-addext", "keyUsage=critical,keyCertSign,cRLSign")
    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1", "-subj", "/CN=Synthetic Operator CA",
            "-keyout", "operator-ca.key", "-out", "operator-ca.pem", "-addext", "keyUsage=critical,keyCertSign,cRLSign")
    for name, ext in (
        ("wiki", "subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n"),
        ("insight", "extendedKeyUsage=clientAuth\n"),
        ("unapproved", "extendedKeyUsage=clientAuth\n"),
        ("agent-ingress", "subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n"),
        ("operator", "extendedKeyUsage=clientAuth\n"),
    ):
        (d/"extensions").write_text(ext, encoding="ascii")
        openssl("req", "-new", "-newkey", "rsa:2048", "-nodes", "-subj", f"/CN={name}",
                "-keyout", f"{name}.key", "-out", f"{name}.csr")
        issuer = "operator-ca" if name in {"agent-ingress", "operator"} else "ca"
        openssl("x509", "-req", "-in", f"{name}.csr", "-CA", f"{issuer}.pem", "-CAkey", f"{issuer}.key",
                "-CAcreateserial", "-days", "1", "-extfile", "extensions", "-out", f"{name}.pem")
    return hashlib.sha256(ssl.PEM_cert_to_DER_cert((d/"insight.pem").read_text())).hexdigest()


def seed(binary, d, env):
    subprocess.run([binary, "init-db"], env=env, cwd=d, check=True, capture_output=True)
    db = Path(env["SIPIBRAIN_DATA_DIR"])/"sipibrain.db"
    with contextlib.closing(sqlite3.connect(db)) as conn, conn:
        conn.execute("PRAGMA foreign_keys=ON")
        conn.executescript("""
            INSERT INTO agents(id,name,active) VALUES('insight-local','SIPI Insight local',1);
            INSERT INTO wikis(id,agent_id,name) VALUES('insight-local','insight-local','Synthetic pilot');
            INSERT INTO users(id,username,password_hash,active,role,insight_technical_author)
                VALUES('technical','technical','not-a-login-hash',0,'programmer',1),
                      ('source-author','source-author','not-a-login-hash',0,'programmer',0);
            INSERT INTO clients(id,display_name) VALUES('client-a','Synthetic client');
            INSERT INTO projects(id,name,client_id) VALUES('project-a','Synthetic project','client-a');
            INSERT INTO insight_principals VALUES('insight-local','technical');
            INSERT INTO insight_grants(agent_id,client_id,project_id,can_read,can_write)
                VALUES('insight-local','client-a','project-a',1,1);
            INSERT INTO insight_tasks (id,agent_id,wiki_id,client_id,project_id) VALUES
                ('synthetic-rfd-a','insight-local','insight-local','client-a','project-a'),
                ('fresh-rfd-b','insight-local','insight-local','client-a','project-a');
        """)
        conn.execute("""INSERT INTO original_sources
            (id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at)
            VALUES('source-a','insight-local',?,?,'pilot','local-source-a','project-a','source-author','2026-11-23')""",
                     (SOURCE_TEXT,hashlib.sha256(SOURCE_TEXT.encode()).hexdigest()))
    return db


def minimal_environment():
    needed = {"SYSTEMROOT","WINDIR","PATH","PATHEXT","COMSPEC","TEMP","TMP","PROGRAMFILES","PROGRAMFILES(X86)",
              "PROCESSOR_ARCHITECTURE","SYSTEMDRIVE","LOCALAPPDATA","APPDATA","USERPROFILE"}
    return {k:v for k,v in os.environ.items() if k.upper() in needed}


def model_copy(cache, d):
    manifest_relative = Path("manifests/registry.ollama.ai/library/qwen2.5-coder/1.5b")
    manifest = json.loads((cache/manifest_relative).read_text())
    (d/manifest_relative).parent.mkdir(parents=True)
    shutil.copyfile(cache/manifest_relative,d/manifest_relative)
    (d/"blobs").mkdir()
    for descriptor in [manifest["config"],*manifest["layers"]]:
        blob = descriptor["digest"].replace(":","-")
        if not re.fullmatch(r"sha256-[0-9a-f]{64}",blob) or (cache/"blobs"/blob).stat().st_size != descriptor["size"]:
            raise RuntimeError("The existing model cache is incomplete.")
        os.link(cache/"blobs"/blob, d/"blobs"/blob)


def main(binary):
    insight_src = Path(os.environ["SIPI_MTLS_TEST_INSIGHT_SRC"]).resolve(strict=True)
    ollama = shutil.which("ollama")
    if not ollama:
        raise RuntimeError("A local Ollama installation is required. No downloads were attempted.")
    with tempfile.TemporaryDirectory(prefix="sipi-e2e-offline-") as tmp, contextlib.ExitStack() as stack:
        d = Path(tmp).resolve()
        pins = certificates(d)
        env = minimal_environment()
        env["SIPIBRAIN_DATA_DIR"] = str(d/"wiki-data")
        db = seed(binary, d, env)
        gateway_log=d/"gateway.log"
        gateway = run_background(stack, [sys.executable,"-I","-B",ROOT/"scripts/local_memory_mtls.py",
                           "--port","0","--backend",binary,"--data-dir",d/"wiki-data",
                           "--server-cert",d/"wiki.pem","--server-key",d/"wiki.key","--client-ca",d/"ca.pem",
                           "--client-sha256",pins,"--principal","insight-local"], env, d, gateway_log)
        def address():
            return re.search(r"Local memory mTLS server: https://127\.0\.0\.1:(\d+)", gateway_log.read_text(encoding="utf-8",errors="ignore"))
        gateway_port = int(wait_for(gateway,address).group(1))
        addr = f"https://127.0.0.1:{gateway_port}"
        query = "/api/agent-memory/v1/context?client_id=client-a&project_id=project-a"
        wiki_context = ssl.create_default_context(cafile=str(d/"ca.pem"))
        wiki_context.load_cert_chain(d/"insight.pem", d/"insight.key")
        reject_context = ssl.create_default_context(cafile=str(d/"ca.pem"))
        with httpx.Client(verify=reject_context,trust_env=False,timeout=10) as unauthorized:
            try:
                unauthorized.get(addr+query)
            except httpx.TransportError:
                pass
            else:
                raise AssertionError("Missing certificate was accepted.")
        reject_context.load_cert_chain(d/"unapproved.pem",d/"unapproved.key")
        with httpx.Client(verify=reject_context,trust_env=False,timeout=10) as unauthorized:
            rejected=unauthorized.get(addr+query)
            assert rejected.status_code in {401,403}, "An unpinned CA client certificate was accepted."
        with httpx.Client(verify=wiki_context,trust_env=False,timeout=10) as wiki:
            response=wiki.get(addr+query)
            assert response.status_code == 200 and response.json()["antecedentes"] == [], "Pilot wiki was not empty."
            with contextlib.closing(sqlite3.connect(db)) as conn, conn:
                conn.execute("UPDATE insight_grants SET can_read=0 WHERE agent_id='insight-local'")
            denied=wiki.get(addr+query)
            assert denied.status_code == 403, "Read grant was not enforced."
            with contextlib.closing(sqlite3.connect(db)) as conn, conn:
                conn.execute("UPDATE insight_grants SET can_read=1 WHERE agent_id='insight-local'")

            model_port=port()
            isolated_home=d/"ollama-home"
            isolated_home.mkdir()
            model_copy(Path.home()/".ollama/models", d/"models")
            # No cloud, ambient provider variables, pulls, or requests to non-loopback hosts.
            ollama_env=env | {"HOME":str(isolated_home),"USERPROFILE":str(isolated_home),
                              "OLLAMA_MODELS":str(d/"models"),"OLLAMA_HOST":f"127.0.0.1:{model_port}",
                              "OLLAMA_NO_CLOUD":"1","HTTP_PROXY":"http://127.0.0.1:1",
                              "HTTPS_PROXY":"http://127.0.0.1:1","ALL_PROXY":"http://127.0.0.1:1","NO_PROXY":"127.0.0.1"}
            ollama_log=d/"ollama.log"
            model=run_background(stack,[ollama,"serve"],ollama_env,d,ollama_log,tree=True)
            client=stack.enter_context(httpx.Client(timeout=210,trust_env=False))
            tags=wait_for(model,lambda: client.get(f"http://127.0.0.1:{model_port}/api/tags").json())
            assert any(item["name"]==MODEL for item in tags["models"]), "Expected local model is unavailable."
            print("Isolated mTLS service and local model ready; untrusted certificates and missing read grant denied.",flush=True)

            operator_tls = ssl.create_default_context(cafile=str(d/"operator-ca.pem"))
            operator_tls.load_cert_chain(d/"operator.pem",d/"operator.key")
            no_operator = ssl.create_default_context(cafile=str(d/"operator-ca.pem"))
            operator = stack.enter_context(httpx.Client(verify=operator_tls,trust_env=False,timeout=210))

            def converse(task, prompt):
                agent_port = port()
                agent_env=env | {
                    "PYTHONPATH":str(insight_src),"SIPI_AGENT_HOST":"127.0.0.1","SIPI_AGENT_PORT":str(agent_port),
                    "SIPI_LOCAL_MEMORY":"1","SIPI_LOCAL_MEMORY_PORT":str(gateway_port),
                    "SIPI_LOCAL_MEMORY_CA":str(d/"ca.pem"),"SIPI_LOCAL_MEMORY_CERT":str(d/"insight.pem"),
                    "SIPI_LOCAL_MEMORY_KEY":str(d/"insight.key"),"SIPI_LOCAL_MEMORY_CLIENT_ID":"client-a",
                    "SIPI_LOCAL_MEMORY_PROJECT_ID":"project-a","SIPI_LOCAL_MEMORY_TASK_ID":task,
                    "SIPI_LOCAL_MEMORY_SOURCE_ID":"source-a","SIPI_LOCAL_OLLAMA_PORT":str(model_port),
                    "SIPI_LOCAL_INGRESS_CA":str(d/"operator-ca.pem"),
                    "SIPI_LOCAL_INGRESS_CERT":str(d/"agent-ingress.pem"),
                    "SIPI_LOCAL_INGRESS_KEY":str(d/"agent-ingress.key"),
                }
                with contextlib.ExitStack() as agent_stack:
                    agent = run_background(agent_stack, [sys.executable,"-B","-m","sipi_insight","serve"],
                                           agent_env,d,d/f"{task}.log")
                    url=f"https://127.0.0.1:{agent_port}"
                    wait_for(agent,lambda: operator.get(url+"/health/live").status_code == 200)
                    with httpx.Client(verify=no_operator,trust_env=False,timeout=6) as unauthorized:
                        try:
                            unauthorized.post(url+"/api/pedido",json={"pedido":""})
                        except httpx.TransportError:
                            pass
                        else:
                            raise AssertionError("Insight accepted a caller without an operator certificate.")
                    response=operator.post(url+"/api/pedido",json={"pedido":prompt})
                    if response.status_code != 200:
                        raise AssertionError(f"Insight returned HTTP {response.status_code}: {response.text[:280]}")
                    return response.json()["respuesta"]

            first=converse("synthetic-rfd-a",PROMPT_SAVE)
            result=wiki.get(addr+query).json()["antecedentes"]
            assert len(result)==1 and "17" in result[0]["body_markdown"] and result[0]["source_ids"]==["source-a"], (first,result)
            saved=result[0]
            assert saved["epistemic_kind"] == "decision" and saved["revision_id"]
            print("Decision persisted via the real agent and mTLS gateway.",flush=True)

            second=converse("fresh-rfd-b",PROMPT_READ)
            assert re.search(r"\b17\b",second), f"Fresh agent did not recover decision: {second}"
            assert "source-a" in second or saved["revision_id"] in second, f"Fresh agent did not cite record: {second}"
            assert wiki.get(addr+query).json()["antecedentes"] == [saved], "Read fabricated another decision."
            print(f"Fresh Insight process (no history): {second}")
            print("Stored source:", saved["source_ids"][0], "| confirmed revision:", saved["revision_id"])


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(strict=True))

