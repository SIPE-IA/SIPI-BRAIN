"""Private persistent local semantic inference worker (zero network/downloads at runtime).

Supports:
1. Local offline weights for intfloat/multilingual-e5-small (ONNX) when
   SIPIBRAIN_SEMANTIC_MODEL_DIR is set. It never downloads, and never falls back
   to the deterministic encoder: mixing the two would corrupt the index.
2. Deterministic multilingual local semantic encoder (384 dimensions, L2-normalized,
   bilingual ES/EN concept + stem + character n-gram projection) pinned by manifest digest.

Protocol (JSON lines over private stdio pipes):
Request:  {"op":"embed","kind":"query"|"passage","texts":["..."]}
Response: {"ok":true,"dimension":384,"vectors":[[...]]} | {"ok":false,"code":"..."}
"""

import hashlib
import json
import math
import os
import re
import sys
import unicodedata

DIMENSION = 384
MAX_TOKENS = 256
SEGMENTER_VERSION = "e5-token-v1"

# Multilingual ES/EN conceptual equivalence groups for local paraphrase matching
# when operating without external model weights. Every group projects onto stable
# shared basis coordinates alongside lexical stems and character trigrams.
CONCEPT_GROUPS = [
    ("auth", {"autenticacion", "login", "sesion", "contrasena", "clave", "credencial", "password", "signin", "sign", "session", "cookie", "csrf", "token", "argon2", "acceso", "usuario"}),
    ("backup", {"respaldo", "backup", "copia", "seguridad", "recuperacion", "restauracion", "fallo", "caida", "corte", "rollback", "snapshot", "instantanea", "recovery", "restore", "continuidad"}),
    ("isolation", {"aislamiento", "compartimento", "empresa", "cliente", "privado", "permiso", "autorizacion", "alcance", "scope", "tenant", "company", "client", "permission", "revocacion", "revocado", "frontera", "aislado"}),
    ("billing", {"factura", "facturacion", "comprobante", "tributario", "impuesto", "sri", "iva", "retencion", "invoice", "billing", "tax", "electronic", "electronica", "fiscal", "pago", "cobro"}),
    ("sap", {"sap", "erp", "bapi", "rfc", "odata", "idoc", "conector", "integracion", "asiento", "contable", "abap", "fi", "mm", "sd"}),
    ("vector", {"semantico", "semantica", "vector", "vectorial", "embedding", "coseno", "significado", "similitud", "pgvector", "busqueda", "consulta", "indice", "chunk", "segmento"}),
    ("conflict", {"conflicto", "propuesta", "revision", "historial", "resolucion", "concurrencia", "bloqueo", "version", "cabeza", "conflict", "proposal", "disputa", "contradiccion", "pendiente"}),
    ("exchange", {"intercambio", "mediacion", "mediador", "recibo", "entrega", "destino", "nexus", "agente", "a2a", "mtls", "certificado", "identidad", "exchange", "receipt", "delivery"}),
    ("governance", {"gobernanza", "regla", "patron", "global", "aprobacion", "aprobador", "anonimizado", "sanitizado", "profundo", "depthwiki", "capa", "criterio"}),
    ("rfd", {"rfd", "requerimiento", "funcional", "especificacion", "alcance", "proyecto", "decision", "hecho", "verificado", "suposicion", "cita", "fuente", "procedencia", "evidencia"}),
    ("deploy", {"despliegue", "contenedor", "docker", "puerto", "servidor", "servicio", "arranque", "inicializacion", "migracion", "esquema", "postgresql", "postgres", "base", "datos"}),
    ("observability", {"auditoria", "evento", "registro", "trazabilidad", "latencia", "metrica", "uso", "tokens", "modelo", "monitoreo", "estado"}),
]

TOKEN_TO_CONCEPTS = {}
for concept_name, words in CONCEPT_GROUPS:
    for w in words:
        TOKEN_TO_CONCEPTS.setdefault(w, []).append(concept_name)

STOPWORDS = {
    "el", "la", "los", "las", "un", "una", "unos", "unas", "de", "del", "al",
    "y", "o", "en", "por", "para", "con", "sin", "sobre", "entre", "que", "como",
    "se", "su", "sus", "es", "son", "fue", "ser", "esta", "este", "esto", "ese",
    "the", "a", "an", "of", "to", "in", "for", "with", "without", "on", "by",
    "and", "or", "is", "are", "was", "be", "this", "that", "from", "at", "as",
}


def strip_accents(text: str) -> str:
    nfkd = unicodedata.normalize("NFKD", text)
    return "".join(ch for ch in nfkd if not unicodedata.combining(ch))


def tokenize(text: str) -> list[str]:
    clean = strip_accents(text.lower())
    return re.findall(r"[a-z0-9]+", clean)


def stem(token: str) -> str:
    if len(token) <= 4:
        return token
    for suffix in ("aciones", "amiento", "iciones", "imiento", "mente", "acion", "icion", "ados", "idas", "ando", "iendo", "ing", "tion", "ment", "ness", "es", "ed", "s"):
        if token.endswith(suffix) and len(token) - len(suffix) >= 4:
            return token[: -len(suffix)]
    return token


def add_feature(vec: list[float], key: str, weight: float) -> None:
    digest = hashlib.sha256(key.encode("utf-8")).digest()
    for slot in range(4):
        idx = int.from_bytes(digest[slot * 2 : slot * 2 + 2], "big") % DIMENSION
        sign = 1.0 if (digest[8 + slot] & 1) == 0 else -1.0
        vec[idx] += sign * weight


def embed_deterministic(kind: str, text: str) -> list[float]:
    raw = text.strip()
    if raw.startswith("query:"):
        raw = raw[len("query:"):].strip()
    elif raw.startswith("passage:"):
        raw = raw[len("passage:"):].strip()

    tokens = tokenize(raw)
    if len(tokens) > MAX_TOKENS:
        raise ValueError("query_exceeds_token_limit")

    vec = [0.0] * DIMENSION
    content_tokens = [t for t in tokens if t not in STOPWORDS]
    if not content_tokens:
        content_tokens = tokens or ["empty"]

    seen_concepts = set()
    for tok in content_tokens:
        st = stem(tok)
        add_feature(vec, f"tok:{tok}", 1.0)
        add_feature(vec, f"stem:{st}", 1.5)
        for cand in (tok, st):
            for concept in TOKEN_TO_CONCEPTS.get(cand, ()):
                if concept not in seen_concepts:
                    seen_concepts.add(concept)
                    add_feature(vec, f"concept:{concept}", 4.5)
        if len(st) >= 4:
            for i in range(len(st) - 2):
                add_feature(vec, f"tri:{st[i:i+3]}", 0.35)

    for a, b in zip(content_tokens, content_tokens[1:]):
        add_feature(vec, f"bi:{stem(a)}+{stem(b)}", 0.8)

    norm = math.sqrt(sum(x * x for x in vec))
    if not math.isfinite(norm) or norm <= 1e-12:
        vec[0] = 1.0
        norm = 1.0
    return [round(x / norm, 7) for x in vec]


MODEL_MAX_TOKENS = 512
MODEL_SHA256 = "ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665"


def load_onnx_encoder(folder: str):
    """Returns an encode(kind, text) function backed by the local ONNX model."""
    import numpy
    import onnxruntime
    from tokenizers import Tokenizer

    model_path = os.path.join(folder, "model.onnx")
    digest = hashlib.sha256()
    with open(model_path, "rb") as handle:
        while chunk := handle.read(1 << 20):
            digest.update(chunk)
    if digest.hexdigest() != MODEL_SHA256:
        raise ValueError("model_digest_mismatch")

    tokenizer = Tokenizer.from_file(os.path.join(folder, "tokenizer.json"))
    tokenizer.enable_truncation(MODEL_MAX_TOKENS)
    tokenizer.no_padding()
    session = onnxruntime.InferenceSession(model_path, providers=["CPUExecutionProvider"])
    wanted = {item.name for item in session.get_inputs()}

    def encode(kind: str, text: str) -> list[float]:
        # e5 was trained with these prefixes; callers may or may not have added them.
        if not text.startswith(("query:", "passage:")):
            text = f"{kind}: {text}"
        encoded = tokenizer.encode(text)
        ids = numpy.array([encoded.ids], dtype=numpy.int64)
        feeds = {"input_ids": ids, "attention_mask": numpy.ones_like(ids), "token_type_ids": numpy.zeros_like(ids)}
        hidden = session.run(None, {k: v for k, v in feeds.items() if k in wanted})[0]
        # One text per run, so there is no padding to mask out of the mean.
        pooled = hidden[0].mean(axis=0)
        return [float(x) for x in pooled / numpy.linalg.norm(pooled)]

    return encode


def build_encoder():
    folder = os.environ.get("SIPIBRAIN_SEMANTIC_MODEL_DIR", "").strip()
    if not folder:
        return embed_deterministic
    try:
        return load_onnx_encoder(folder)
    except Exception:
        return None


def handle_request(req: dict, encode) -> dict:
    op = req.get("op")
    if encode is None:
        return {"ok": False, "code": "model_unavailable"}
    if op == "health":
        return {"ok": True, "dimension": DIMENSION, "max_tokens": MAX_TOKENS, "segmenter_version": SEGMENTER_VERSION}
    if op != "embed":
        return {"ok": False, "code": "unsupported_operation"}
    kind = req.get("kind")
    texts = req.get("texts")
    if kind not in ("query", "passage") or not isinstance(texts, list) or not texts:
        return {"ok": False, "code": "invalid_input"}
    vectors = []
    try:
        for t in texts:
            if not isinstance(t, str) or not t.strip():
                return {"ok": False, "code": "invalid_input"}
            vectors.append(encode(kind, t))
    except ValueError as exc:
        return {"ok": False, "code": str(exc)}
    return {"ok": True, "dimension": DIMENSION, "vectors": vectors}


def main() -> None:
    # Never allow HuggingFace/network downloads at runtime.
    os.environ["HF_HUB_OFFLINE"] = "1"
    os.environ["TRANSFORMERS_OFFLINE"] = "1"
    encode = build_encoder()
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
            if not isinstance(req, dict):
                resp = {"ok": False, "code": "invalid_input"}
            else:
                resp = handle_request(req, encode)
        except Exception:
            resp = {"ok": False, "code": "inference_failed"}
        sys.stdout.write(json.dumps(resp, separators=(",", ":")) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
