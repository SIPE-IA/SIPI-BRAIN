"""Candidate pairs of spec 014 on the synthetic set of spec 012, per threshold.

Usage (from the repository root, with SIPIBRAIN_SEMANTIC_MODEL_DIR set):
    <venv python> specs/014-llm-record-relations/evaluation/candidates.py
"""

import json
import subprocess
import sys
from itertools import combinations
from pathlib import Path

root = Path(__file__).resolve().parents[3]
records = json.loads((root / "specs/012-semantic-record-links/evaluation/records.json").read_text(encoding="utf-8"))
texts = [f"passage: {r['title']}\n{r['body']}" for r in records]
out = subprocess.run(
    [sys.executable, "-I", "-B", str(root / "scripts/semantic-inference/server.py")],
    input=json.dumps({"op": "embed", "kind": "passage", "texts": texts}) + "\n",
    capture_output=True, text=True, encoding="utf-8", check=True,
).stdout
vectors = json.loads(out)["vectors"]
n = len(records)
score = {(i, j): sum(a * b for a, b in zip(vectors[i], vectors[j])) for i, j in combinations(range(n), 2)}
same = {p for p in score if records[p[0]]["topic"] == records[p[1]]["topic"]}

print(f"{n} records, {len(same)} pairs of the same topic")
print("threshold  candidates  same_topic  found")
for step in range(80, 91):
    threshold = step / 100
    picked = set()
    for i in range(n):
        near = sorted(((score[tuple(sorted((i, j)))], j) for j in range(n) if j != i), reverse=True)[:5]
        picked |= {tuple(sorted((i, j))) for s, j in near if s >= threshold}
    good = len(picked & same)
    print(f"{threshold:9.2f}  {len(picked):10}  {good:10}  {good / len(same):5.0%}")
