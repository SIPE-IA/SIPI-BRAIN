
import hashlib
import http.client
import json
import os
import secrets
import shutil
import sqlite3
from contextlib import closing
import pathlib
import socket
import ssl
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
PROBE = ROOT / "scripts/local_mtls_probe.py"
OPENSSL = pathlib.Path(r"C:\Program Files\Git\mingw64\bin\openssl.exe")


class PilotIdentity(unittest.TestCase):
    def test_real_insight_certificate_and_client_authentication(self):
        source = pathlib.Path(os.environ["SIPI_MTLS_TEST_INSIGHT_SRC"]).resolve(strict=True)
        with tempfile.TemporaryDirectory(prefix="sipi-mtls-") as tmp:
            d = pathlib.Path(tmp)
            def openssl(*args):
                return subprocess.check_output([OPENSSL, *args], cwd=d, stderr=subprocess.DEVNULL)
            openssl("req","-x509","-newkey","rsa:2048","-nodes","-days","1","-subj","/CN=Synthetic Local CA","-keyout","ca.key","-out","ca.pem")
            for name, ext in (("server","subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n"), ("client","extendedKeyUsage=clientAuth\n")):
                (d/"extensions").write_text(ext, encoding="ascii")
                openssl("req","-new","-newkey","rsa:2048","-nodes","-subj",f"/CN={name}","-keyout",f"{name}.key","-out",f"{name}.csr")
                openssl("x509","-req","-in",f"{name}.csr","-CA","ca.pem","-CAkey","ca.key","-CAcreateserial","-days","1","-extfile","extensions","-out",f"{name}.pem")
            thumb = hashlib.sha256(ssl.PEM_cert_to_DER_cert((d/"server.pem").read_text())).hexdigest()
            with socket.socket() as reserved:
                reserved.bind(("127.0.0.1",0))
                port=reserved.getsockname()[1]
            proc = subprocess.Popen([sys.executable,"-B","-m","uvicorn","--app-dir",str(source),
                "--host","127.0.0.1","--port",str(port),"--log-level","error",
                "--ssl-keyfile",str(d/"server.key"),"--ssl-certfile",str(d/"server.pem"),
                "--ssl-ca-certs",str(d/"ca.pem"),"--ssl-cert-reqs",str(int(ssl.CERT_REQUIRED)),
                "sipi_insight.infrastructure.api:app"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try:
                for _ in range(100):
                    assert proc.poll() is None, "Insight did not start"
                    try:
                        with socket.create_connection(("127.0.0.1",port),timeout=0.2): break
                    except OSError: time.sleep(0.05)
                else: self.fail("Insight did not listen")
                args=[sys.executable,"-I","-B",str(PROBE),str(port),str(d/"ca.pem"),str(d/"client.pem"),str(d/"client.key")]
                self.assertEqual(subprocess.run([*args,"0"*64],capture_output=True,timeout=8).returncode,3)
                self.assertEqual(subprocess.run([*args,thumb],capture_output=True,timeout=8).returncode,0)
                context=ssl.create_default_context(cafile=str(d/"ca.pem"))
                conn=http.client.HTTPSConnection("127.0.0.1",port,context=context,timeout=3)
                with self.assertRaises((OSError,http.client.HTTPException)):
                    conn.request("GET","/health/live")
                    conn.getresponse()
                conn.close()
                if os.environ.get("SIPI_MTLS_TEST_SERVER"):
                    self.check_catalog(d, port, thumb)
            finally:
                proc.terminate()
                proc.wait(timeout=10)


    def check_catalog(self, d, port, fingerprint):
        import httpx

        binary = pathlib.Path(os.environ["SIPI_MTLS_TEST_SERVER"])
        hasher = pathlib.Path(os.environ["SIPI_MTLS_TEST_HASHER"])
        catalog = d / "catalog.json"
        config = d / "mtls.json"
        static = d / "static"
        frontend = os.environ.get("SIPI_MTLS_TEST_FRONTEND")
        if frontend:
            shutil.copytree(frontend, static)
        else:
            static.mkdir()
            (static / "index.html").write_text("<title>Local API check</title>")
        catalog.write_text(json.dumps({"version": 1, "destinations": [{
            "id": "insight-local", "label": "Local SIPI Insight", "port": port, "version": "1",
            "identity": "insight-local", "fingerprint": fingerprint,
        }]}))
        config.write_text(json.dumps({
            "catalog": str(catalog), "python": sys.executable, "probe": str(PROBE),
            "ca": str(d/"ca.pem"), "client_cert": str(d/"client.pem"), "client_key": str(d/"client.key"),
        }))
        data = d / "data"
        env = {k:v for k,v in os.environ.items() if not k.startswith("SIPIBRAIN_")}
        env.update(SIPIBRAIN_DATA_DIR=str(data), SIPIBRAIN_LOCAL_MTLS_CONFIG=str(config))
        subprocess.run([binary,"init-db"],env=env,check=True,capture_output=True)
        password = secrets.token_urlsafe(32)
        digest = subprocess.check_output([hasher],input=password,text=True).strip()
        with closing(sqlite3.connect(data/"sipibrain.db")) as db, db:
            db.execute("INSERT INTO users(id,username,password_hash,active,role) VALUES(?,?,?,1,'admin')",
                       ("pilot-admin","pilot-admin",digest))
        process = subprocess.Popen([binary,"serve","--bind","127.0.0.1:0","--static-dir",static],
                       env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
        try:
            # The isolated server prints its selected loopback address on startup.
            for line in process.stderr:
                if "Local server:" in line:
                    break
            else:
                self.fail("LLMwiki did not start")
            self.assertTrue(line.startswith("Synthetic data only. Local server: http://127.0.0.1:"),line)
            origin = line.split("Local server: ",1)[1].strip()
            with httpx.Client(base_url=origin,trust_env=False,timeout=12) as client:
                def call(method, path, expected=200, **kw):
                    response=client.request(method,path,**kw)
                    self.assertEqual(response.status_code,expected,path)
                    return response.json()
                pre=call("GET","/api/session")
                headers={"Origin":origin,"X-CSRF-Token":pre["csrf_token"]}
                session=call("POST","/api/login",headers=headers,json={"username":"pilot-admin","password":password})
                headers["X-CSRF-Token"]=session["csrf_token"]
                call("POST","/api/admin/agents",201,headers=headers,json={"id":"insight-local","name":"Synthetic SIPI Insight"})
                self.assertEqual(call("GET","/api/admin/connection-destinations")["items"][0]["port"],port)
                path="/api/admin/agents/insight-local/connection"
                def verify(identity):
                    settings=call("PUT",path,headers=headers,json={"destination_id":"insight-local","expected_identity":identity})
                    return call("POST",path+"/test",headers=headers,json={"revision":settings["revision"]})["status"]
                self.assertEqual(verify("wrong-agent"),"identity_unverified")
                self.assertEqual(verify("insight-local"),"verified")
                print("LLMwiki Test connection: identity_unverified for wrong identity; verified for insight-local")
            if frontend:
                self.check_panel(origin, password)
        finally:
            process.terminate()
            process.wait(timeout=10)
            process.stderr.close()


    def check_panel(self, origin, password):
        from playwright.sync_api import sync_playwright, expect

        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(executable_path=os.environ["SIPI_MTLS_TEST_BROWSER"], args=[
                "--disable-background-networking", "--disable-sync",
                "--disable-component-update", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
            ])
            with browser.new_context(service_workers="block", offline=False) as context:
                context.route("**/*", lambda route: route.continue_() if route.request.url.startswith(origin+"/") else route.abort())
                page=context.new_page()
                page.goto(origin)
                page.get_by_label("Username").fill("pilot-admin")
                page.get_by_label("Password").fill(password)
                page.get_by_role("button",name="Sign in",exact=True).click()
                page.get_by_role("button",name="Manage wikis").click()
                page.get_by_role("button",name="Configure connections").click()
                page.get_by_label("Connection agent").select_option("insight-local")
                expect(page.get_by_label("Expected identity")).to_have_value("insight-local")
                page.get_by_role("button",name="Test connection").click()
                expect(page.get_by_text("Connection verified.",exact=True)).to_be_visible(timeout=12_000)
                print("Browser panel: Connection verified.")
            browser.close()


if __name__ == "__main__":
    unittest.main()

