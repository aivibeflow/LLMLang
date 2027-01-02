"""Capture ordinary F16 widening verification, publication and native loaded results."""

import argparse
from gzip import compress
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
SUBJECTS = json.loads((HERE / "subjects.json").read_bytes())
TESTS = "draft/build/server/tests"
PINS = {"server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
        "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
        "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed"}


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def queries(logs):
    files = list(logs.iterdir())
    file, = files
    text = file.read_text()
    found = re.findall(r"^\(reset\)\n.*?^\(check-sat\)\n", text, re.M | re.S)
    assert len(found) == len(re.findall(r"^\(check-sat\)\n", text, re.M))
    return [re.sub(r"^\(set-option :timeout \d+\)$", "(set-option :timeout 15000)", item, flags=re.M)
            for item in found]


def operations(label):
    from fp8_widening_target import declare
    from mcp_e2e import local
    ensures = {"kind": "ensures", "predicate": SUBJECTS["ensures"]}
    requires = {"kind": "requires", "predicate": SUBJECTS["requires"]}
    conditional = label in ("restricted", "broadened_public")
    body = SUBJECTS["reference" if label == "reference" else "lost_sign"]["canonicalBody"]
    ops = declare("widen", "(value: F16) -> F64", body, [requires, ensures] if conditional else [ensures])
    if label == "broadened_public":
        ops[2]["public_contract"] = local("broad")
        ops.append({"op": "put_contract", "id": "broad", "rules": [ensures]})
    return [{"op": "set_version", "version": "1", "expected_version": None}, *ops], body


def native(client, label, published, root, rustc, output):
    captures = []
    for optimize in (False, True):
        level = 3 if optimize else 0
        built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                              "optimize": optimize})
        symbol = built["exports"][f"f16_claim_{label}.widen"]
        artifact = Path(built["artifact"])
        probe = root / "probe.rs"
        binary = root / "probe"
        skip = "if bits == 0x8000 { continue; }" if label == "restricted" else ""
        probe.write_text(f"""use std::io::{{self, Write}};
fn main() {{
    let mut output = io::BufWriter::new(io::stdout().lock());
    for bits in 0u16..=u16::MAX {{
        {skip}
        let widened = llmlang_native::{symbol}(llmlang_native::F16::from_bits(bits));
        output.write_all(&widened.to_bits().to_le_bytes()).unwrap();
    }}
}}
""")
        subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={level}", "--extern", f"llmlang_native={artifact}",
                        probe, "-o", binary], check=True, timeout=35)
        raw = subprocess.check_output([binary], timeout=15)
        name = f"{label}-O{level}.bin.gz"
        (output / name).write_bytes(compress(raw, mtime=0))
        assert len(raw) == (65535 if label == "restricted" else 65536) * 8
        captures.append({"optimization": level, "artifact_sha256": digest(artifact.read_bytes()),
                         "artifact_size": artifact.stat().st_size, "probe_sha256": digest(probe.read_bytes()),
                         "export": symbol, "stream_sha256": digest(raw), "stream_file": name})
    return captures


def case(client, label, logs, root, rustc, output):
    from mcp_e2e import apply_request, scope, read_object
    ws = client.call("create_package", {"name": f"f16_claim_{label}", "language_version": "2.5.8.1.1"})
    operations_list, wanted = operations(label)
    authored = client.call("apply_change_set", apply_request(ws["workspace_id"], ws["revision"], label, operations_list))
    ids = authored["identities"]
    graph = client.call("inspect_spg", {"workspace_id": ws["workspace_id"]})["tables"]
    source = graph["functions"][ids["widen"]]
    assert source["canonicalBody"] == wanted and source["providedContractHash"] == ids["widen_contract"]
    request = scope(authored)
    report = client.call("verify_workspace", request)
    checks = {row["kind"]: row for row in report["report"]["report"]["floating_checks"]}
    assert set(checks) == {"body_conformance", "public_refinement"}
    assert all(row["implementation_hash"] == ids["widen"] for row in checks.values())
    runs = []
    for run_id in report["run_ids"]:
        base = f"llmlang://workspace/{ws['workspace_id']}/object"
        run = read_object(client, f"{base}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{base}/verification_obligations/{run['obligation_hash']}")["row"]
        runs.append({"status": run["status"], "obligation": obligation, "certificate": run.get("certificate")})
    assert {entry["obligation"]["kind"] for entry in runs} == set(checks)
    wires = queries(logs)
    accepted = label in ("reference", "restricted")
    assert report["report"]["ok"] == accepted
    committed = client.call("commit_workspace", request, succeeds=accepted)
    scope_ids = [ids["widen_contract"], ids.get("broad", ids["widen_contract"])]
    return {
        "ids": ids, "source": source,
        "signature": graph["function_signatures"][source["functionSignatureHash"]],
        "stored_claims": [graph["contracts"][key] for key in scope_ids],
        "stored_rules": {key: rule for key, rule in graph["contract_rules"].items() if rule["contractHash"] in scope_ids},
        "checks": checks, "obligations": sorted(runs, key=lambda item: item["obligation"]["kind"]),
        "queries": wires, "required": "published" if accepted else committed["code"],
        "snapshot": committed.get("snapshot_id"), "failures": report["failures"],
        "observations": native(client, label, committed, root, rustc, output) if accepted else [],
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "server", "z3", "rustc", "output"):
        p.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    args = p.parse_args()
    assert {key: digest(getattr(args, key).read_bytes()) for key in PINS} == PINS
    paths = (f"{TESTS}/f16_widening_target.py", f"{TESTS}/fp8_widening_target.py",
             f"{TESTS}/package_certificates_target.py", f"{TESTS}/mcp_e2e.py", "draft/src/server/floating_terms.rs",
             "draft/src/server/float_verification.rs", "draft/src/server/floating_native.rs",
             "draft/src/server/upgrade/f16_to_f64.llm")
    sources = {}
    for name in paths:
        frozen = subprocess.check_output(["git", "-C", args.checkout, "show", f"{PLAN['baseline']}:{name}"])
        assert frozen == (args.checkout / name).read_bytes()
        sources[name] = digest(frozen)
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"],
                                        PLAN["baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(args.checkout / TESTS))
    from f16_widening_target import F16_POSTCONDITION
    from fp8_widening_target import read_body
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3
    assert (F16_POSTCONDITION, read_body("f16")) == (SUBJECTS["ensures"], SUBJECTS["reference"]["canonicalBody"])

    cases = {}
    with TemporaryDirectory(prefix="llmlang-f16-zero-") as scratch, patch.dict(os.environ, Z3=str(args.z3), RUSTC=str(args.rustc)):
        try:
            for label in ("reference", "lost_sign", "restricted", "broadened_public"):
                root = Path(scratch) / label
                root.mkdir()
                proxy, logs = traced_z3(root)
                with patch.dict(os.environ, Z3=str(proxy)), server(args.server, root / "catalog") as client:
                    cases[label] = case(client, label, logs, root, args.rustc, args.output)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"pins": PINS, "sources": sources, "cases": cases, "baseline": PLAN["baseline"],
                      "fixtures": {key: digest((HERE / key).read_bytes()) for key in ("check.py", "protocol.json", "subjects.json")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
