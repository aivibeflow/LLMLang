"""Keep one trace per ordinary focused discovery request, including failures."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import time

from unified_active_options import (
    CONTRACT, DRAFT, FEATURES, OPEN_STDLIB, apply, create, consumer, exact, numerical_plan, query, scope, stage,
)
from unified_parameter_discovery import TOOL, LINUX
from bootstrap_stock_launcher_process_e2e import session
from rebuild_function_features import INDEX, hashes

VERSION = "5a9755dcaac7b39d1ff65b0e45958cddb26da50fe8e9ef4ed3b76ffb4a56e666"
FEATURE_DIGEST = "cc4bd4ff434dd63fedbb1c29d07bdc21e7fb7235f8ed18f014be068eb4af7e62"
I64 = "libm.try_to_i64_f80"


def expected():
    names = numerical_plan()[6]
    ledger = DRAFT / "reports/implementation-073-075-libm-lane-b1ae6e0d.json"
    mapping = json.loads(ledger.read_bytes())["implementations"]
    leaves = [f"try_to_{kind}{bits}_f80" for kind in "iu" for bits in (8, 16, 32, 64)]
    return {"libm." + leaf: mapping[names[leaf]] for leaf in leaves}


def save(path, data):
    with path.open("x") as stream:
        json.dump(data, stream, indent=2, sort_keys=True)
        stream.write("\n")


def reject_mutations(server, work, store):
    ops, _, _, _, _, functions, names, _ = numerical_plan()
    # Incorrect payload specifically at the signed minimum, and a dropped
    # zero result for the unsigned provider. Both are defined inputs.
    for ty, original, wrong in (
        ("i64", "Some(0x8000000000000000u64 as I64)", "Some(0i64)"),
        ("u64", "Some(0u64)", "None"),
    ):
        name = f"try_to_{ty}_f80"
        op = functions[names[name]]
        assert op["canonical_body"].count(original) == 1
        bad = dict(op, canonical_body=op["canonical_body"].replace(original, wrong))
        rule, = [o for o in ops if o.get("id") == op["provided_contract"]["local"]]
        api, = [o for o in ops if o.get("name") == "libm." + name]
        binding, = [o for o in ops if o["op"] == "bind" and o["interface"]["local"] == api["id"]]
        label = store + "-reject-" + ty
        with session(server, work / label, store) as client:
            change = [rule, bad, dict(api, signature=op["signature"]), binding]
            ws = apply(client, create(client, "libm"), "reject", change)
            report = client.call("verify_workspace", scope(ws))["report"]
            save(work / (label + ".json"), report)
            check, = [r for r in report["report"]["floating_checks"] if r["kind"] == "body_conformance"]
            assert not report["ok"] and check["status"] == "REJECTED"
            assert check["failed"] == "body-postcondition" and check["counterexample"]
            assert not query(client, scope(ws), [exact("F80")], runtime_profile="auto")["matches"]
            error = client.call("commit_workspace", scope(ws), succeeds=False)
            assert error["code"] == "VerificationFailed"


def exercise(server, work, libm, stores):
    work.mkdir()
    pins = expected()
    if libm is None:
        with session(server, work / "author") as client:
            pub = stage(client)
            assert pub["version_hash"] == VERSION
            libm = Path(pub["package_path"])
    graph = {"libm": libm.resolve()}
    shared = DRAFT / "packages/profiles/linux-framing"
    graph.update({name: shared / name for name in ("builtin", "syscalls", "stdlib")})
    manifest = Path(__file__).with_name("fixtures") / "maintained_feature_profiles.json"
    versions = json.loads(manifest.read_bytes())["pins"]
    selected = {key: versions[str(path.relative_to(DRAFT))] for key, path in graph.items() if key != "libm"}
    selected["libm"] = VERSION
    assert selected["stdlib"] == OPEN_STDLIB
    files = {name: dict(hashes(path), **{INDEX: sha256((path / INDEX).read_bytes()).hexdigest()})
             for name, path in graph.items()}
    assert files["libm"][INDEX] == FEATURE_DIGEST
    save(work / "inputs.json", dict(server=sha256(server.read_bytes()).hexdigest(),
         stores=stores, selected=selected, files=files, expected=pins, affinity=sorted(os.sched_getaffinity(0))))
    failures = []
    baseline = {}
    for store in stores:
        state = work / store
        for start in ("cold", "restart"):
            # Reopening the stored graph validates publications before the
            # daemon starts listening. Keep the request and proof budgets.
            with session(server, state, store, startup_timeout=900 if start == "restart" else 10) as c:
                if start == "cold":
                    pubs = [c.call("import_package", dict(path=str(path))) for path in graph.values()]
                    assert {p["package_name"]: p["version_hash"] for p in pubs} == selected
                # A fresh consumer in each process selects the same durable providers.
                address = scope(consumer(c, pubs))
                for phase in (("plain", "first", "warm") if start == "cold" else ("restart", "without-i64")):
                    label = store + "-" + phase
                    if phase == "plain":
                        request = {}
                        want = pins
                        tag = "plain"
                    else:
                        request = dict(runtime_profile="auto", only_features=FEATURES)
                        want = pins
                        tag = "all"
                    if phase == "without-i64":
                        request["only_features"] = [f for f in FEATURES if f != "lang.type.i64"]
                        want = {k: v for k, v in pins.items() if k != I64}
                        tag = "subset"
                    begin = time.monotonic()
                    response = query(c, address, [exact("F80")], **request)
                    save(work / (label + ".json"), dict(request=request, response=response,
                                                       seconds=time.monotonic() - begin))
                    rows = response["matches"]
                    got = {r["interface_name"]: r["impl_hash"] for r in rows}
                    print(label, len(rows), "missing", sorted(want.keys() - got.keys()), flush=True)
                    if len(rows) != len(want) or got != want:
                        failures.append(label)
                        continue
                    assert rows == baseline.setdefault(tag, rows)
                    for row in rows:
                        ty = row["interface_name"].split("_")[-2].upper()
                        assert row["function_signature_content"] == f"(value: F80) -> Option<{ty}>"
                        assert row["binding_target"] == {"arch": "", "os": ""}
                        assert row["binding_version"] == row["version_hash"] == VERSION
                        assert row["contract_hash"] == CONTRACT
                        if tag != "plain":
                            assert row["eligibility"]["required_features"] == [
                                f for f in FEATURES if row["interface_name"] == I64 or f != "lang.type.i64"]
                for name in graph:
                    live = state / "packages" / name / "@unified"
                    assert dict(hashes(live), **{INDEX: sha256((live / INDEX).read_bytes()).hexdigest()}) == files[name]
                if start == "restart":
                    live = state / "packages/libm/@unified" / INDEX
                    original = live.read_bytes()
                    try:
                        live.write_bytes(original.replace(VERSION.encode(), b"0" * 64))
                        error = c.call(TOOL, dict(scope=address, parameters=[exact("F80")], target=LINUX,
                                                  runtime_profile="auto", only_features=FEATURES), succeeds=False)
                        assert "function feature index" in error["message"]
                    finally:
                        live.write_bytes(original)
        reject_mutations(server, work, store)
    assert not failures, failures


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--libm", type=Path)
    parser.add_argument("--sqlite-first", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    order = ["sqlite", "file"] if args.sqlite_first else ["file", "sqlite"]
    exercise(args.server.resolve(), args.output.resolve(), args.libm, order)
