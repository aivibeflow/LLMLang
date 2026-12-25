"""Independent accounting. A failed or unobserved check never adds to the successful roster."""

from collections import Counter
from copy import deepcopy
import gzip, hashlib, json, os, signal, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ORDER = "Ordered Trace Strict Wire Dimacs Guards Bridge Main".split()
REF = HERE.parent / "LRAT-PARSER-CORRESPONDENCE-01/raw.json.gz"


def load(path):
    return json.load(gzip.open(path))


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


archived = load(REF)["modules"]
roots = {line.split("'")[1]: m for m, x in archived.items() for line in x["log"].splitlines()}
assert len(roots) == 25
imports = {
    "Ordered": ["Std"],
    "Trace": ["Ordered"],
    "Strict": ["Std.Tactic.BVDecide.LRAT.Checker", "Std.Tactic.BVDecide.LRAT.Parser"],
    "Wire": ["Trace", "Strict"],
    "Dimacs": ["Wire"],
    "Guards": ["Dimacs"],
    "Bridge": ["Guards"],
    "Main": ["Bridge", "Lean.Data.Json"],
}


def index(receipt):
    assert "failure" not in receipt
    rows = {x["label"]: x for x in receipt["rows"]}
    assert len(rows) == len(receipt["rows"])
    for x in rows.values():
        rc = os.waitstatus_to_exitcode(x["status"])
        assert x["return"] == rc and (signal.Signals(-rc).name if rc < 0 else None) == x["signal"]
        assert x["peak_KiB"] > 0 and x["elapsed"] > 0
    return rows


def passed(x):
    assert x["return"] == 0 and x["stop"] is None and x["signal"] is None


def coverage(data):
    rows = index(data)
    assert data["previous"] == sha(REF)
    assert data["tools"]["bin/lean"] == load(REF)["pins"]["lean"]
    for name, key in data["inputs"].items():
        assert sha(HERE / name) == key
    assert set(data["A"]) == {m + ".olean" for m in ORDER}
    for m in ORDER:
        rec = archived[m]
        assert sha(HERE.parents[3] / rec["path"]) == rec["sha256"]
        row = rows["A-" + m]
        passed(row)
        assert row["source"] == rec["sha256"] and row["stdout"] == rec["log"] and row["stderr"] == ""
        assert row["c"] == rec["c"] and row["after"][m + ".olean"] == data["A"][m + ".olean"]
        x = rows["single-" + m]
        passed(x)
        assert (
            x["argv"] == ["leanchecker", "-v", m]
            and x["stdout"] == "replaying " + m + "\n"
            and not x["stderr"]
        )
        assert x["before"] == data["A"] == x["after"]
    passed(rows["inventory"])
    assert rows["inventory"]["before"] == rows["inventory"]["after"] == data["A"]
    records = [json.loads(s) for s in rows["inventory"]["stdout"].splitlines()]
    modules = {r["name"]: r for r in records}
    assert len(records) == len(modules)
    pending = ["Main"]
    seen = set()
    while pending:
        m = pending.pop()
        if m in seen:
            continue
        seen.add(m)
        pending.extend(modules[m]["imports"])
    assert seen == modules.keys()
    assert {m for m, v in modules.items() if v["local"]} == set(ORDER)
    for m in ORDER:
        record = modules[m]
        details = record["local"]
        assert [v for v in record["imports"] if v != "Init"] == imports[m]
        assert record["count"] == len(details["names"])
        assert record["theorems"] == len(details["theoremNames"])
        assert record["excluded"] == len(details["skipped"])
        for root, module in roots.items():
            if m == module:
                assert (
                    root in details["theoremNames"]
                    and root in details["names"]
                    and root not in details["skipped"]
                )
    assert "Bridge.decoder_history" in modules["Bridge"]["local"]["theoremNames"]
    objects = {m.replace(".", "/") + ".olean" for m in seen - set(ORDER)}
    assert {p for p in data["imports"] if p.endswith(".olean")} == objects
    assert set(data["imports"]) == {obj + s for obj in objects for s in ("", ".private", ".server")}
    return modules


def show(label, rows):
    print(
        label,
        len(rows),
        "sum seconds",
        round(sum(r["elapsed"] for r in rows), 3),
        "max KiB",
        max(r["peak_KiB"] for r in rows),
        "status",
        dict(Counter(r["return"] for r in rows)),
    )


def totals(modules):
    return {k: sum(r[k] for r in modules) for k in ["count", "theorems", "excluded"]}


def summarize(data):
    rows = index(data)
    modules = coverage(data)
    assert data["A"] == data["B"]
    for m in ORDER:
        x, y = rows["A-" + m], rows["B-" + m]
        passed(y)
        assert all(x[k] == y[k] for k in ["argv", "source", "c", "stdout", "stderr", "after"])
    print("Module closure", len(modules), "library files", len(data["imports"]), totals(modules.values()))
    print("Local", totals([modules[k] for k in ORDER]), "audited", len(roots))
    for m in ORDER:
        print(m, totals([modules[m]]), len(modules[m]["axioms"]))
    for key in ["all", "reverse", "larger", "one", "repeat", "opposite", "fresh", "alternate-fresh"]:
        show(key, [rows[key]])
    for group in ["single-", "alternate-"]:
        show(group, [rows[group + m] for m in ORDER])
    for tag, targets in [("full", ORDER), ("boundary", data["boundary"])]:
        for mode in ["serial", "task"]:
            for lifetime in ["release", "retain"]:
                k = "-".join([tag, mode, lifetime])
                x = rows[k]
                assert x["before"] == x["after"] == data["A"]
                assert x["argv"] == ["../probe", mode, lifetime, *targets]
                if not x["return"]:
                    for m in targets:
                        for stage in ["load", "import", "finalize", "kernel", "replayed", "done"]:
                            assert m + " " + stage in x["stderr"]
                show(k, [x])
    print("Cgroup events", rows["version"]["events"], data["rows"][-1]["events_after"])


def controls(data):
    for label in ["module", "shard", "import", "axiom", "theorem"]:
        clone = deepcopy(data)
        rows = index(clone)
        if label == "module":
            rows["A-Bridge"]["source"] = "0" * 64
        if label == "shard":
            clone["rows"].remove(rows["single-Ordered"])
        if label == "import":
            clone["imports"].pop("Std.olean")
        if label == "axiom":
            rows["A-Trace"]["stdout"] += "sorryAx"
        if label == "theorem":
            rows["inventory"]["stdout"] = rows["inventory"]["stdout"].replace(
                "Bridge.decoder_history", "Other.name"
            )
        try:
            coverage(clone)
        except (AssertionError, KeyError):
            continue
        raise ValueError(label)
    print("Rejected five mutated ledgers")
