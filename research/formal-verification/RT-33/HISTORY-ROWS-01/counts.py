"""Post-observation accounting for the archived prefix only. No daemon or solver."""
import gzip
import hashlib
import json
from pathlib import Path

evidence = Path(__file__).resolve().parent / "evidence"
raw = (evidence / "raw.jsonl.gz").read_bytes()
events = [json.loads(line) for line in gzip.decompress(raw).splitlines()]
phase = json.loads((evidence / "collect.json").read_bytes())
print("capture", hashlib.sha256(raw).hexdigest(), "bytes", len(raw))
print("phase exit", phase["exit"], "ns", phase["ns"])
print("header", events[0])
calls = [e for e in events if "method" in e]
for e in calls:
    reply = e.get("reply", {})
    data = reply.get("structuredContent", {})
    print(e["arm"], e["params"].get("name", e["method"]), e["ns"],
          e.get("error", reply.get("isError", "ok")), data.get("revision", ""))
    if reply.get("isError"):
        print(e["params"]["arguments"]["required_boolean_replay"], reply["content"])
print("application RPCs", len(calls), "ns", sum(e["ns"] for e in calls))
print("local", [e for e in events if "result" in e])
