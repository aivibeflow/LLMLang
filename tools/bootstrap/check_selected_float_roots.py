"""Measure selected wide square roots without changing any published row."""
import argparse
import json
import os
from pathlib import Path

from check_selected_float_groups import closure, lib, session, verify
from compare_selected_float_groups import REPORTS, read


def exercise(binary, directory, store, name):
    pins = read(REPORTS / "implementation-080-extended-float.json")["inventory"]["bindings"]
    remaining = read(REPORTS / "implementation-080-selected-groups.json")["still_open"]
    root = pins[name][0]
    edges = {v["calleeImplHash"] for v in remaining.values()
             if v["callerImplHash"] == root and v["kind"] == "call_compatibility"}
    assert len(edges) == 4
    selected = edges | {root}
    os.environ["LLMLANG_FLOAT_PROOF_FOCUS"] = ",".join(sorted(selected))
    directory.mkdir(parents=True)
    with session(binary, directory / "state", store) as (c, _):
        lib.check_publication(c.call("import_package", dict(path=str(lib.CORE / "libm"))))
        tables = lib.package_tables(c, "libm")
        assert closure(tables, [name]) == selected
        (directory / "tables.json").write_text(json.dumps(tables, sort_keys=True))
        obligations = tables["verification_obligations"]
        assert all(obligations[k] == v for k, v in remaining.items())
        (directory / "obligations.json").write_text(json.dumps(obligations, sort_keys=True))
        ws = c.call("open_workspace", dict(package_name="libm"))
        (directory / "ws.json").write_text(json.dumps(ws))
        # A separate launcher can change the receipt scope. Keep one
        # daemon and the exact revision for the bounded continuation.
        seen = set()
        for phase in ("cold", "resume", "finish"):
            result = verify(c, ws, directory, phase, tables)
            pending = [r for r in result["rows"] if r["implementation_hash"] == root
                       and r["kind"] == "body_conformance" and r["status"] == "UNKNOWN"
                       and "time limit" in r.get("diagnostic", "")]
            if not pending:
                break
            rule = pending[0].get("rule_hash")
            if not rule or rule in seen or not result["cache"]["direct_z3_checks_started"]:
                break
            if seen and not result["cache"]["verdicts"]["hits"]:
                break
            seen.add(rule)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("name", choices=("sqrt_f64", "sqrt_f80"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    exercise(args.binary.resolve(), args.out.resolve() / args.store / args.name, args.store, args.name)
