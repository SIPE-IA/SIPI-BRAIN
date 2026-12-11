"""Precision of similarity links on the synthetic set, per threshold.

Usage (from the repository root, with SIPIBRAIN_SEMANTIC_MODEL_DIR set):
    <venv python> specs/012-semantic-record-links/evaluation/measure.py
"""

import json
import subprocess
import sys
from itertools import combinations
from pathlib import Path

here = Path(__file__).resolve().parent
server = here.parents[2] / "scripts" / "semantic-inference" / "server.py"
records = json.loads((here / "records.json").read_text(encoding="utf-8"))
texts = [f"passage: {r['title']}\n{r['body']}" for r in records]
out = subprocess.run(
    [sys.executable, "-I", "-B", str(server)],
    input=json.dumps({"op": "embed", "kind": "passage", "texts": texts}) + "\n",
    capture_output=True, text=True, encoding="utf-8", check=True,
).stdout
vectors = json.loads(out)["vectors"]
scored = sorted(
    ((sum(a * b for a, b in zip(vectors[i], vectors[j])), i, j) for i, j in combinations(range(len(records)), 2)),
    reverse=True,
)

print("threshold  lines  correct  precision  records_linked")
for step in range(84, 95):
    threshold = step / 100
    used, shown = {}, []
    for score, i, j in scored:  # same rule as the server: closest first, at most 3 per record
        if score >= threshold and used.get(i, 0) < 3 and used.get(j, 0) < 3:
            used[i], used[j] = used.get(i, 0) + 1, used.get(j, 0) + 1
            shown.append((i, j))
    good = sum(records[i]["topic"] == records[j]["topic"] for i, j in shown)
    precision = good / len(shown) if shown else 0
    print(f"{threshold:9.2f}  {len(shown):5}  {good:7}  {precision:9.2f}  {len(used):14}")
