"""One-time download of the local semantic model, verified by SHA-256.

Usage: python download_model.py <target-dir>
       python download_model.py --self-check
"""

import hashlib
import sys
import tempfile
import urllib.request
from pathlib import Path

REVISION = "614241f622f53c4eeff9890bdc4f31cfecc418b3"
BASE = f"https://huggingface.co/intfloat/multilingual-e5-small/resolve/{REVISION}/onnx/"
FILES = {
    "model.onnx": "ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665",
    "tokenizer.json": "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
}


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(1 << 20):
            digest.update(chunk)
    return digest.hexdigest()


def fetch(url: str, target: Path, expected: str) -> None:
    """Downloads to a temporary name; the file only gets its real name once the hash matches."""
    if target.exists() and sha256(target) == expected:
        print(f"already verified: {target.name}")
        return
    partial = target.with_name(target.name + ".part")
    try:
        with urllib.request.urlopen(url) as response, partial.open("wb") as handle:
            while chunk := response.read(1 << 20):
                handle.write(chunk)
        actual = sha256(partial)
        if actual != expected:
            raise ValueError(f"{target.name}: SHA-256 mismatch ({actual})")
        partial.replace(target)
        print(f"verified: {target.name}")
    finally:
        partial.unlink(missing_ok=True)


def self_check() -> None:
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "source"
        source.write_bytes(b"payload")
        target = Path(folder) / "target"
        try:
            fetch(source.as_uri(), target, "0" * 64)
        except ValueError:
            pass
        else:
            raise AssertionError("a wrong hash was accepted")
        assert not target.exists() and not target.with_name("target.part").exists()
        fetch(source.as_uri(), target, sha256(source))
        assert target.read_bytes() == b"payload"
    print("self-check ok")


def main() -> None:
    if sys.argv[1:] == ["--self-check"]:
        self_check()
        return
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name, digest in FILES.items():
        fetch(BASE + name, folder / name, digest)


if __name__ == "__main__":
    main()
