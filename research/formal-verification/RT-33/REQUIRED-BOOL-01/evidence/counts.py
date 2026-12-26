"""Cost and response inventory for the saved run. Does not invoke the verifier."""

from pathlib import Path
import json
import gzip

root = Path(__file__).resolve().parent
cap = root / "capture"
setup = json.loads((cap/"setup.json").read_text())
print("setup calls", len(setup), "ns", sum(r["ns"] for r in setup))
cost = 0
for name in ("first", "zip", "run_id", "implementation_hash", "obligation_hash", "query_digest",
             "stale", "damaged", "fallback"):
    path = cap/(name+".json.gz")
    if not path.exists():
        print(name, "missing")
        continue
    row = json.loads(gzip.decompress(path.read_bytes()))
    cost += row["ns"]
    reply = row.get("reply", {})
    if "failure" in row:
        status = row["failure"]
    elif reply["isError"]:
        status = json.loads(reply["content"][0]["text"])["code"]
    else:
        report = reply["structuredContent"]["report"]
        status = report["report"]["status"]
    print(name, status, "unchanged" if row["before"] == row["after"] else "changed", row["ns"])
print("case ns",cost)
for stage in ("build","collector","audit"):
    print(stage, "exit", (root/(stage+".exit")).read_text().strip(), "wall ns",
          (root/(stage+".ns")).read_text().strip())

from collections import Counter

for name in ("first", "zip", "fallback"):
    row = json.loads(gzip.decompress((cap/(name+".json.gz")).read_bytes()))
    seq = row["reply"]["structuredContent"]["report"]["report"]["sequence_checks"]
    print(name, len(seq), Counter((x["status"], x.get("solver_check"),
                                  x.get("certificate_evidence", {}).get("source")) for x in seq))
