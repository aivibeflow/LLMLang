"""Build ordinary T15 tagged choices and replay actual native stock composition."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
from shutil import rmtree
import subprocess
from tempfile import TemporaryDirectory
import traceback

from case_storage import BASELINE, HERE, PROTOCOL, private_read, private_write, restricted, sealed_roster

ROOT = HERE.parent
STOCK = runpy.run_path(str(ROOT / "T07-STOCK-LEDGER-01/run.py"))
from mcp_e2e import stop_suite_daemon

BODIES = json.loads((HERE / "bodies.json").read_bytes())
TYPES = "(gross: I64, member: Bool, bonus: Bool, exclusive: Bool)"
TAG_NAMES = ("Exclusive", "Bonus", "Base")


def template(name, fields):
    text = BODIES[name]["canonicalBody"]
    for field, value in fields.items():
        text = text.replace("@" + field + "@", str(value))
    return text


def choose_body(policy):
    def clip(value):
        if "cap" not in policy:
            return value
        cap = policy["cap"]
        return f"if {value} > {cap}i64 {{ {cap}i64 }} else {{ {value} }}"

    threshold = policy.get("threshold", 600)
    return template("choose", {
        "RAW_BONUS": "if member { base + 75i64 } else { 75i64 }" if policy.get("members_stack") else "base + 75i64",
        "BASE_OFFER": clip("base"), "BONUS_OFFER": clip("raw_bonus"), "EXCLUSIVE_OFFER": clip("180i64"),
        "BONUS_ELIGIBLE": f"bonus && gross >= {threshold}i64" + (" && member" if policy.get("members_bonus") else ""),
        "BONUS_COMPARE": ">" if policy.get("bonus_wins_tie") else ">=",
    })


def change(client, workspace, label, operations):
    return client.call("apply_change_set", STOCK["apply_request"](
        workspace["workspace_id"], workspace["revision"], label, operations))


def author(client, modified, optimise):
    local, scope = STOCK["local"], STOCK["scope"]
    workspace = client.call("create_package", {"name": "sealed_promotion", "language_version": "2.5.8.1.1"})
    chosen = {
        "choose_reference": choose_body(modified),
        "choose_omission": choose_body({}),
    }
    steps = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_enum", "id": "decision", "name": "sealed_promotion.Decision", "copy_policy": "copyable",
         "variants": [{"name": tag, "payload": ["I64"]} for tag in TAG_NAMES]},
    ]
    for item, code in chosen.items():
        steps += [{"op": "put_function", "id": item, "signature": TYPES + " -> Enum<sealed_promotion.Decision>",
                   "provided_contract": local("plain"), "canonical_body": code}]
    authored = change(client, workspace, "tagged-choice", steps)
    plain = authored["identities"]["plain"]
    wrappers, wrapper_bodies = [], {}
    for kind in ("reference", "omission"):
        label = "project_" + kind
        bound = template("observe", {"CHOOSE": authored["identities"]["choose_" + kind], "PLAIN": plain})
        wrapper_bodies[label] = bound
        wrappers.extend([
            {"op": "put_function", "id": label, "signature": TYPES + " -> I64",
             "provided_contract": plain, "canonical_body": bound},
            {"op": "put_interface", "id": label + "_api", "name": label, "public_contract": plain},
            {"op": "bind", "interface": local(label + "_api"), "implementation": local(label),
             "expected_implementation": None},
            {"op": "put_export", "interface": local(label + "_api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_sealed_{kind}"}},
        ])
    wrapped = change(client, authored, "project-enum", wrappers)
    report = client.call("verify_workspace", scope(wrapped))["report"]["report"]
    assert report["status"] == "NO_OBLIGATIONS"
    publication = client.call("commit_workspace", scope(wrapped))
    snapshot = publication["snapshot_id"]
    assert client.call("import_package", {"path": publication["package_path"]})["snapshot_id"] == snapshot
    ids = authored["identities"] | wrapped["identities"]
    observed_bodies = {}
    for item, source in (chosen | wrapper_bodies).items():
        uri = f"llmlang://snapshot/{snapshot}/object/functions/{ids[item]}"
        saved = STOCK["read_object"](client, uri)["row"]["canonical_body"]
        expected = source.replace("constant::sealed_promotion::Decision", "Constant_" + ids["decision"])
        assert "".join(saved.split()) == "".join(expected.split())
        observed_bodies[item] = saved
    build = client.call("build_package", {"snapshot_id": snapshot, "artifact_kind": "c_shared",
                                           "target": "linux-x86_64", "optimize": optimise})
    assert build["snapshot_id"] == snapshot and build["verification_status"] == "unchecked"
    library = Path(build["artifact"])
    return library, {"snapshot": snapshot, "library_sha256": sha256(library.read_bytes()).hexdigest(),
                     "canonical_bodies": observed_bodies, "ids": ids, "verifier": report["status"],
                     "build_verification": build["verification_status"]}


def run_host(case, stock, chooser, scratch, rustc, optimise):
    driver = (HERE / "native.rs").read_text()
    for name in ("construct", *STOCK["OPERATIONS"]):
        driver = driver.replace(f"@{name}@", stock["exports"][f"t07_reference.{name}"])
    source = scratch / "basket.rs"
    binary = source.with_suffix("")
    source.write_text(driver)
    try:
        subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={3 if optimise else 0}", source,
                        "--extern", f"stock_native={stock['artifact']}", "-L", f"native={chooser.parent}",
                        "-l", f"dylib:+verbatim={chooser.name}", "-C", f"link-arg=-Wl,-rpath,{chooser.parent}",
                        "-o", binary], check=True, capture_output=True, timeout=60)
        rows = [[0, *probe] for probe in case["probes"]]
        basket = [1, *case["prices"], *case["totals"]]
        for event in case["history"]:
            basket.extend((event["key"], event["action"], event["order"], *event["flags"], len(event["lines"])))
            basket.extend(value for line in event["lines"] for value in line)
        rows.append(basket)
        stdin = ("\n".join(",".join(map(str, row)) for row in rows) + "\n").encode()
        outputs = {}
        for variant in ("reference", "omission"):
            result = subprocess.run([binary, variant], input=stdin, capture_output=True, check=True, timeout=20)
            assert not result.stderr
            outputs[variant] = [[int(word) for word in line.split(",")]
                                for line in result.stdout.decode("ascii").splitlines()]
        return outputs
    finally:
        binary.unlink(missing_ok=True)
        source.unlink(missing_ok=True)


def observe(root, executable, label):
    records = private_read(root, "manifest.json")
    assert sealed_roster(records) == private_read(root, "frozen-commitments.json")
    server_sha = sha256(executable.read_bytes()).hexdigest()
    assert server_sha == PROTOCOL["server_sha256"]
    optimise = label == "second"
    rustc = os.environ.get("RUSTC", "rustc")
    with TemporaryDirectory(dir=root, prefix="scratch-") as directory:
        scratch = Path(directory)
        rows = []
        try:
            with STOCK["server"](executable, scratch / "stock-catalog") as client:
                stock = STOCK["author"](client, "reference", False)
                archive = json.loads((ROOT / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
                assert archive["stock_ids"] == stock["identities"]
                committed = client.call("commit_workspace", STOCK["scope"](stock))
                rlib = client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                                    "target": "linux-x86_64", "optimize": optimise})
                for record in records:
                    case = record["case"]
                    catalog = scratch / "case-catalog"
                    try:
                        with STOCK["server"](executable, catalog) as subject:
                            library, proof = author(subject, case["policy"], optimise)
                            outputs = run_host(case, rlib, library, scratch, rustc, optimise)
                            rows.append({"ordinary": proof, "observed": outputs})
                    finally:
                        stop_suite_daemon(catalog)
                        if catalog.exists():
                            rmtree(catalog)
        finally:
            STOCK["shutdown_suite_daemons"]()
    private_write(root, f"observation-{label}.json", {"baseline": BASELINE, "server_sha256": server_sha,
                  "optimization": "O3" if optimise else "O0", "stock_ids": stock["identities"], "cases": rows,
                  "python": platform.python_version(), "rustc": subprocess.check_output([rustc, "--version"], text=True).strip()})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted, required=True)
    parser.add_argument("--server", type=lambda path: Path(path).resolve(strict=True), required=True)
    parser.add_argument("--label", choices=("first", "second"), required=True)
    args = parser.parse_args()
    try:
        observe(args.private_root, args.server, args.label)
    except Exception as error:
        frames = [{"name": frame.name, "file": Path(frame.filename).name, "line": frame.lineno}
                  for frame in traceback.extract_tb(error.__traceback__)]
        private_write(args.private_root, f"failure-{args.label}.json", {"class": type(error).__name__, "frames": frames})
        raise SystemExit("T15 organizer run failed. The failure location remains private.") from None
