"""Freeze benchmark demands independently of the server or any captured outcomes."""
import json
from pathlib import Path

bench = Path(__file__).resolve().parent.parent
routes = {
    2: "z3.sequence", 5: "z3.state", 6: "cleanup.trace",
    20: "bounded.concurrency", 25: "typed.index", 28: "z3.state", 36: "z3.f64",
}
rows = []
for n in range(1, 41):
    key = f"POB-{n:03}"
    case = json.loads((bench / "cases" / (key + ".json")).read_bytes())
    assert case["id"] == key
    rows.append(dict(case=key, revision=case["revision"], scope=case["scope"],
                     obligations=case["obligations"], route=routes.get(n, "boogie.scalar"),
                     controls={v["id"]: v["expected"] for v in case["variants"]}))
print(json.dumps(rows, indent=2, ensure_ascii=False))
