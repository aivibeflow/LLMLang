"""Produce private native observations on a frozen T07 stock-policy cohort."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory
import traceback

from custody import AXES, HERE, private_read, private_write, restricted

SPEC = importlib.util.spec_from_file_location("public_t07", HERE.parent / "T07-STOCK-LEDGER-01/run.py")
public = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(public)
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
from state_mutation_target import bind, function

PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
TEMPLATES = json.loads((HERE / "bodies.json").read_bytes())
FIELDS = (*public.NAMES, "pending", "policy", "limit")
FUNCTIONS = ("initialize", "enable", "hold", "release", "sell")


def body_for(name, variant, package):
    body = TEMPLATES[name]["canonicalBody"].replace("@PACKAGE@", package)
    changes = {"@SHORT_HOLD@": "hold_backorder", "@POLICY_HOLD@": "hold_policy",
               "@POLICY_RELEASE@": "release_policy", "@POLICY_SELL@": "sale_policy"}
    for marker, label in changes.items():
        body = body.replace(marker, TEMPLATES[label]["canonicalBody"] if variant == "reference" else "")
    return " ".join(body.split())


def author(client, variant):
    package = "t07_sealed_" + variant
    record = package + ".Stock"
    owned_type = f"Structure<{record}>"
    receiver = json.dumps({"borrow": "exclusive", "type": owned_type}, separators=(",", ":"))
    fields = [{"name": name, "type": "I64"} for name in FIELDS]
    created = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    ops = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_structure", "id": "stock", "name": record, "parents": [],
         "fields": fields, "copy_policy": "forbidden"},
        {"op": "bind_structure", "name": record, "structure": local("stock"), "expected_structure": None},
    ]
    signatures = {
        "initialize": f"(units: I64) -> {owned_type}",
        "enable": f"(self: {receiver}, policy: I64, limit: I64) -> I64",
        **{name: f"(self: {receiver}, q: I64) -> I64" for name in FUNCTIONS[2:]},
    }
    for name in FUNCTIONS:
        ops.extend((function(name, signatures[name], body_for(name, variant, package)), *bind(name)))
    updated = client.call("apply_change_set", apply_request(created["workspace_id"], 0, "stock-policies", ops))
    uri = f"llmlang://workspace/{updated['workspace_id']}/object/functions/"
    for name in FUNCTIONS:
        row = read_object(client, uri + updated["identities"][name])["row"]
        expected = body_for(name, variant, package)
        actual = row["canonical_body"]
        if name == "initialize":
            resolved = "Record_" + updated["identities"]["stock"]
            expected = expected.replace(f"record::{package}::Stock", resolved)
            assert "".join(actual.split()) == "".join(expected.split())
        else:
            assert actual == expected
    return updated, package


def native(client, snapshot, package, optimize, cases, scratch, rustc):
    artifact = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": optimize})
    template = (HERE / "drive.rs").read_text()
    for name in FUNCTIONS:
        template = template.replace(f"@{name}@", artifact["exports"][f"{package}.{name}"])
    source = scratch / "driver.rs"
    program = source.with_suffix("")
    source.write_text(template)
    try:
        subprocess.run([rustc, "--edition=2021", source, "--extern", f"llmlang_native={artifact['artifact']}",
                        "-o", program], check=True, capture_output=True, timeout=45)
        lines = []
        for case in cases:
            inputs = [case["total"], case["prior_hold"], AXES.index(case["axis"]) + 1, case["limit"]]
            for row in case["script"]:
                inputs.extend(row)
            lines.append(",".join(str(value) for value in inputs))
        raw = subprocess.run([program], input="\n".join(lines) + "\n", text=True,
                             capture_output=True, check=True, timeout=20)
        assert not raw.stderr
        return [[int(v) for v in line.split(",")] for line in raw.stdout.splitlines()]
    finally:
        program.unlink(missing_ok=True)
        source.unlink(missing_ok=True)


def formal_boundary(client):
    # Keep the prior exact parent invariant probe separate from new native policy evidence.
    contracted = public.author(client, "reference", True)
    result = client.call("verify_workspace", scope(contracted))
    status = result["report"]["report"]["status"]
    failures = [row["kind"] for row in result["failures"]]
    denied = client.call("commit_workspace", scope(contracted), succeeds=False)["code"]
    assert status == "UNSUPPORTED" and failures == ["unsupported-state-contract"] * 3
    assert denied == "VerificationFailed"
    return {"subject": "parent invariant", "status": status, "failures": failures, "publication": denied}


def observe(root, llmlang_server, suffix):
    cases = [entry["case"] for entry in private_read(root, "manifest.json")]
    binary = public.digest(llmlang_server.read_bytes())
    assert binary == PROTOCOL["server_sha256"]
    rustc = os.environ.get("RUSTC", "rustc")
    with TemporaryDirectory(dir=root, prefix="scratch-") as folder:
        scratch = Path(folder)
        rows = {}
        try:
            with server(llmlang_server, scratch / "server") as client:
                for variant in ("reference", "omitted_policy"):
                    updated, package = author(client, variant)
                    status = client.call("verify_workspace", scope(updated))["report"]["report"]["status"]
                    assert status == "NO_OBLIGATIONS"
                    snapshot = client.call("commit_workspace", scope(updated))["snapshot_id"]
                    rows[variant] = {"verifier": status, "functions": updated["identities"],
                                     "optimized": native(client, snapshot, package, True, cases, scratch, rustc),
                                     "unoptimized": native(client, snapshot, package, False, cases, scratch, rustc)}
                proof = formal_boundary(client)
        finally:
            shutdown_suite_daemons()
    private_write(root, f"observation-{suffix}.json", {
        "base": (HERE / "baseline").read_text().strip(),
        "server_sha256": binary,
        "python": platform.python_version(),
        "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
        "rows": rows, "formal_boundary": proof,
    })


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", required=True, type=restricted)
    parser.add_argument("--server", required=True, type=lambda p: Path(p).resolve(strict=True))
    parser.add_argument("--label", required=True, choices=("first", "second"))
    args = parser.parse_args()
    try:
        observe(args.private_root, args.server, args.label)
    except Exception as error:
        frames = [{"name": entry.name, "line": entry.lineno, "file": Path(entry.filename).name}
                  for entry in traceback.extract_tb(error.__traceback__)]
        private_write(args.private_root, f"failure-{args.label}.json", {"class": type(error).__name__, "frames": frames})
        raise SystemExit("Private T07 native observation failed. The restricted workspace holds the failure location.") from None
