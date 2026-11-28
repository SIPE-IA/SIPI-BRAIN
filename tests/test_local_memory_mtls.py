
import hashlib
import http.client
import os
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import tempfile
import time
import unittest
from contextlib import closing

ROOT = Path(__file__).resolve().parents[1]
GATEWAY = ROOT / "scripts/local_memory_mtls.py"
OPENSSL = Path(r"C:\Program Files\Git\mingw64\bin\openssl.exe")
BACKEND = Path(os.environ["SIPI_MTLS_TEST_SERVER"])


class MemoryGateway(unittest.TestCase):
    def test_untrusted_and_ungranted_memory_requests(self):
        with tempfile.TemporaryDirectory(prefix="sipi-memory-gateway-") as temp:
            d = Path(temp)
            def openssl(*args):
                subprocess.run([OPENSSL, *args], cwd=d, stdout=subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, check=True)
            openssl("req","-x509","-newkey","rsa:2048","-nodes","-days","1","-subj","/CN=Synthetic memory CA","-addext","keyUsage=critical,keyCertSign,cRLSign","-keyout","ca.key","-out","ca.pem")
            for name, ext in (("server", "subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n"),
                              ("client", "extendedKeyUsage=clientAuth\n"), ("other", "extendedKeyUsage=clientAuth\n")):
                (d / "extensions").write_text(ext, encoding="ascii")
                openssl("req","-new","-newkey","rsa:2048","-nodes","-subj",f"/CN={name}","-keyout",f"{name}.key","-out",f"{name}.csr")
                openssl("x509","-req","-in",f"{name}.csr","-CA","ca.pem","-CAkey","ca.key","-CAcreateserial","-days","1","-extfile","extensions","-out",f"{name}.pem")
            client_pin = hashlib.sha256(ssl.PEM_cert_to_DER_cert((d/"client.pem").read_text())).hexdigest()
            data = d / "data"
            subprocess.run([BACKEND, "init-db"], env={**os.environ, "SIPIBRAIN_DATA_DIR":str(data)},
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
            with socket.socket() as reserve:
                reserve.bind(("127.0.0.1", 0))
                port = reserve.getsockname()[1]
            process = subprocess.Popen([sys.executable,"-B",GATEWAY,"--port",str(port),"--backend",BACKEND,
                "--data-dir",data,"--server-cert",d/"server.pem","--server-key",d/"server.key",
                "--client-ca",d/"ca.pem","--client-sha256",client_pin,"--principal","insight-local"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try:
                for _ in range(100):
                    self.assertIsNone(process.poll(), "Memory gateway stopped before listening")
                    try:
                        with socket.create_connection(("127.0.0.1",port),timeout=0.2):
                            break
                    except OSError:
                        time.sleep(0.05)
                else:
                    self.fail("Memory gateway did not start")
                path = "/api/agent-memory/v1/context?client_id=client-a&project_id=project-a"
                def send(name):
                    context = ssl.create_default_context(cafile=str(d/"ca.pem"))
                    if name:
                        context.load_cert_chain(d/f"{name}.pem",d/f"{name}.key")
                    with closing(http.client.HTTPSConnection("127.0.0.1",port,context=context,timeout=6)) as conn:
                        conn.request("GET",path)
                        with conn.getresponse() as response:
                            return response.status, response.read()
                with self.assertRaises((OSError,http.client.HTTPException)):
                    send(None)
                status, body = send("other")
                self.assertEqual(status, 403)
                self.assertIn(b"unverified_client", body)
                status, body = send("client")
                self.assertEqual(status, 403)
                self.assertIn(b"forbidden", body)
            finally:
                process.terminate()
                process.wait(timeout=10)


if __name__ == "__main__":
    unittest.main()


