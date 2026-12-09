
"""Opt-in local mTLS listener for the PostgreSQL-backed Insight memory routes."""

import argparse
import hashlib
import hmac
import http.server
import json
import os
from pathlib import Path
import re
import ssl
import subprocess

CONTEXT = "/api/agent-memory/v1/context"
RECORDS = "/api/agent-memory/v1/records"
PENDING_QUESTIONS = "/api/agent-memory/v1/pending-questions"
SEMANTIC_SEARCH = "/api/agent-memory/v1/semantic-search"
HYBRID_CONTEXT = "/api/agent-memory/v1/hybrid-context"
GRAPH_ENTITIES = "/api/agent-memory/v1/graph/entities"
GRAPH_EDGES = "/api/agent-memory/v1/graph/edges"
GRAPH_LINKS = "/api/agent-memory/v1/graph/links"
RECORD_DETAIL_RE = re.compile(r"^/api/agent-memory/v1/records/[A-Za-z0-9._:-]{1,128}$")
RECORD_REVISIONS_RE = re.compile(r"^/api/agent-memory/v1/records/[A-Za-z0-9._:-]{1,128}/revisions$")
TASK_USAGE_RE = re.compile(r"^/api/agent-memory/v1/tasks/[A-Za-z0-9._:-]{1,128}/usage$")
GRAPH_IMPACT_RE = re.compile(r"^/api/agent-memory/v1/graph/entities/[A-Za-z0-9._:-]{1,128}/impact$")
MAX_BODY = 128 * 1024
MAX_RESPONSE = 2 * 1024 * 1024 + 256


def one_local_path(value):
    path = Path(value)
    if not path.is_absolute() or str(path).startswith("\\\\"):
        raise argparse.ArgumentTypeError("Use an absolute local path.")
    try:
        path = path.resolve(strict=True)
    except OSError:
        raise argparse.ArgumentTypeError("The local path does not exist.") from None
    if str(path).startswith("\\\\"):
        raise argparse.ArgumentTypeError("Use an absolute local path.")
    return path


def client_fingerprint(value):
    if re.fullmatch(r"[0-9a-fA-F]{64}", value) is None:
        raise argparse.ArgumentTypeError("Expected a SHA-256 certificate digest.")
    return bytes.fromhex(value)


def principal_id(value):
    if re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}", value) is None:
        raise argparse.ArgumentTypeError("Invalid local service identity.")
    return value


class MemoryServer(http.server.HTTPServer):
    def __init__(self, options):
        self.context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.context.minimum_version = ssl.TLSVersion.TLSv1_2
        self.context.load_cert_chain(options.server_cert, options.server_key)
        self.context.load_verify_locations(cafile=str(options.client_ca))
        self.context.verify_mode = ssl.CERT_REQUIRED
        self.pin = options.client_sha256
        self.command = [options.backend, "memory-local-stdio", "--principal", options.principal]
        self.env = {**os.environ}
        super().__init__(("127.0.0.1", options.port), MemoryHandler)

    def get_request(self):
        raw, addr = super().get_request()
        try:
            raw.settimeout(4)
            return self.context.wrap_socket(raw, server_side=True), addr
        except OSError:
            raw.close()
            raise

    def handle_error(self, request, client_address):
        # Do not echo request data, paths, certificate material or private subprocess errors.
        pass


class MemoryHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reject(self, status, code):
        self.reply(status, {"code": code})

    def reply(self, status, body):
        content = json.dumps(body, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(content)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(content)

    def do_GET(self):
        self.dispatch()

    def do_POST(self):
        self.dispatch()

    def do_PUT(self):
        self.dispatch()

    def dispatch(self):
        peer = self.connection.getpeercert(binary_form=True)
        if not peer or not hmac.compare_digest(hashlib.sha256(peer).digest(), self.server.pin):
            return self.reject(403, "unverified_client")

        path, sep, _ = self.path.partition("?")
        allowed_route = (
            (self.command, path, sep)
            in (
                ("GET", CONTEXT, "?"),
                ("POST", RECORDS, ""),
                ("POST", PENDING_QUESTIONS, ""),
                ("POST", SEMANTIC_SEARCH, ""),
                ("POST", HYBRID_CONTEXT, ""),
                ("POST", GRAPH_ENTITIES, ""),
                ("POST", GRAPH_EDGES, ""),
                ("POST", GRAPH_LINKS, ""),
            )
            or (
                self.command == "GET"
                and sep == "?"
                and (
                    GRAPH_IMPACT_RE.fullmatch(path) is not None
                    or RECORD_DETAIL_RE.fullmatch(path) is not None
                )
            )
            or (
                self.command == "POST"
                and sep == ""
                and RECORD_REVISIONS_RE.fullmatch(path) is not None
            )
            or (
                self.command == "PUT"
                and sep == ""
                and TASK_USAGE_RE.fullmatch(path) is not None
            )
        )
        if not allowed_route or len(self.path) > 2048:
            return self.reject(404, "not_found")

        lengths = self.headers.get_all("Content-Length") or []
        if self.headers.get_all("Transfer-Encoding"):
            return self.reject(400, "invalid_input")
        body = None
        if self.command == "GET":
            if lengths not in ([], ["0"]):
                return self.reject(400, "invalid_input")
        else:
            if len(lengths) != 1 or re.fullmatch(r"[0-9]{1,6}", lengths[0]) is None:
                return self.reject(400, "invalid_input")
            size = int(lengths[0])
            if size == 0 or size > MAX_BODY:
                return self.reject(413, "invalid_input")
            if len(self.headers.get_all("Content-Type") or []) != 1 or self.headers.get_content_type() != "application/json":
                return self.reject(415, "invalid_input")
            try:
                data = self.rfile.read(size)
                if len(data) != size:
                    return self.reject(400, "invalid_input")
                body = json.loads(data.decode("utf-8"))
                if not isinstance(body, dict):
                    return self.reject(400, "invalid_input")
            except (ValueError, UnicodeError, OSError, RecursionError):
                return self.reject(400, "invalid_input")

        try:
            request = (json.dumps({"method": self.command, "path": self.path, "body": body},
                                  ensure_ascii=False, separators=(",", ":"), allow_nan=False) + "\n").encode("utf-8")
        except (ValueError, RecursionError):
            return self.reject(400, "invalid_input")
        try:
            child = subprocess.run(self.server.command, input=request, env=self.server.env,
                                   stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                   check=True, timeout=8)
            if len(child.stdout) > MAX_RESPONSE:
                return self.reject(502, "memory_unavailable")
            result = json.loads(child.stdout)
            if (not isinstance(result, dict) or set(result) != {"status", "body"}
                or type(result["status"]) is not int
                or result["status"] not in (200, 201, 400, 401, 403, 404, 409, 422, 429, 500, 503)
                or not isinstance(result["body"], dict)):
                return self.reject(502, "memory_unavailable")
        except (OSError, ValueError, subprocess.SubprocessError, RecursionError):
            return self.reject(502, "memory_unavailable")
        self.reply(result["status"], result["body"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--backend", required=True, type=one_local_path)
    parser.add_argument("--server-cert", required=True, type=one_local_path)
    parser.add_argument("--server-key", required=True, type=one_local_path)
    parser.add_argument("--client-ca", required=True, type=one_local_path)
    parser.add_argument("--client-sha256", required=True, type=client_fingerprint)
    parser.add_argument("--principal", required=True, type=principal_id)
    options = parser.parse_args()
    db_url = os.environ.get("SIPIBRAIN_DATABASE_URL", "").strip()
    if not 0 <= options.port <= 65535 or not options.backend.is_file() or not db_url:
        parser.exit(2, "Invalid local memory listener configuration.\n")
    try:
        with MemoryServer(options) as server:
            print(f"Local memory mTLS server: https://127.0.0.1:{server.server_port}", flush=True)
            server.serve_forever()
    except OSError:
        parser.exit(1, "Cannot start local memory mTLS listener.\n")


if __name__ == "__main__":
    main()

