
"""Private LLMwiki helper: authenticate an approved loopback Insight endpoint."""

import hashlib
import hmac
import http.client
import ssl
import sys


def probe(port: int, ca: str, cert: str, key: str, fingerprint: str) -> int:
    if not 1 <= port <= 65535 or len(fingerprint) != 64:
        return 4
    try:
        expected = bytes.fromhex(fingerprint)
        if len(expected) != 32:
            return 4
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        context.minimum_version = ssl.TLSVersion.TLSv1_2
        context.load_verify_locations(cafile=ca)
        context.load_cert_chain(cert, key)
    except (OSError, ValueError):
        return 4

    connection = http.client.HTTPSConnection("127.0.0.1", port, context=context, timeout=3)
    try:
        connection.connect()
        digest = hashlib.sha256(connection.sock.getpeercert(binary_form=True)).digest()
        if not hmac.compare_digest(digest, expected):
            return 3
        connection.request("GET", "/health/live")
        with connection.getresponse() as response:
            if 300 <= response.status < 400:
                return 4
            return 0 if response.status == 200 else 3
    except (ssl.SSLError, http.client.RemoteDisconnected):
        return 3
    except (OSError, http.client.HTTPException):
        return 2
    finally:
        connection.close()


if __name__ == "__main__":
    if len(sys.argv) != 6 or not sys.argv[1].isascii() or not sys.argv[1].isdecimal():
        raise SystemExit(4)
    raise SystemExit(probe(int(sys.argv[1]), *sys.argv[2:]))

