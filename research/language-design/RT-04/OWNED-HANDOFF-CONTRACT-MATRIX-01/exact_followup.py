"""Compare exact matched and crossed receiver calls after a public rebind."""
import argparse
import gzip
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from check import (HERE, ROOT, binding, body, borrow, case, digest, edit, function, observe,
                   publish_as, run_lane, server, shutdown_suite_daemons, verify_commit, version)

FOLLOWUP = json.loads((HERE / "exact-followup.json").read_bytes())


def successful_row(row, method):
    result, = [call["result"] for call in row["calls"] if call["method"] == method]
    assert not result.get("isError", False), (method, result)
    return result["structuredContent"]


def run_pairs(author, fresh, evidence, layout, mask, scratch):
    original = {"trials": []}
    setup = evidence["setup"]
    try:
        run_lane(author, fresh, original, layout, mask, scratch, setup_only=True)
    finally:
        setup.extend(row for row in original["trials"] if row["case"] in ("1", "2"))
    first, second = [row for row in setup if row["layout"] == layout and row["mask"] == mask]
    initial = successful_row(first, "apply_change_set")
    old = successful_row(second, "apply_change_set")["identities"]["second"]
    prior = successful_row(second, "commit_workspace")["snapshot_id"]
    required = initial["identities"]["plain"]
    package = initial["package"]
    signatures = {name: f"(self: {borrow(f'Structure<{package}.{name}>', 'exclusive')}) -> Unit"
                  for name in ("Open", "Sealed")}
    rebound = case(evidence, layout, mask, "rebound")
    workspace = observe(author, rebound, "open_workspace", {"snapshot_id": prior})
    candidate = edit(author, rebound, workspace, "sealed-interface", [
        version("sealed-interface", "2"),
        function("sealed_receiver", signatures["Sealed"], body("wrong", package, layout == "extended"), required),
        binding(initial["identities"]["advance_api"], "sealed_receiver", old)])
    snapshot = verify_commit(author, rebound, candidate)
    if snapshot is None:
        return
    pins = {"Open": old, "Sealed": candidate["identities"]["sealed_receiver"]}
    for receiver, callee in FOLLOWUP["pairs"]:
        tag = f"{receiver.lower()}_to_{callee.lower()}"
        row = case(evidence, layout, mask, tag)
        workspace = observe(author, row, "open_workspace", {"snapshot_id": snapshot["snapshot_id"]})
        source = FOLLOWUP["body"]["canonicalBody"].replace("@CALLEE@", pins[callee]).replace("@REQUIRED@", required)
        authored = edit(author, row, workspace, tag, [
            version(tag, "sealed-interface"), function("exact_caller", signatures[receiver], source, required),
            *publish_as("exact_caller", contract=required)])
        published = verify_commit(author, row, authored)
        if published is not None:
            imported = observe(fresh, row, "import_package", {"path": published["package_path"]})
            if imported is not None:
                built = observe(fresh, row, "build_package", {"snapshot_id": imported["snapshot_id"],
                                                             "target": "linux-x86_64", "optimize": False})
                if built is not None:
                    row["artifact_sha256"] = digest(built["artifact"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    evidence = {"baseline": FOLLOWUP["baseline"], "server_sha256": digest(args.server),
                "inputs_sha256": {name: digest(HERE / name) for name in
                                  ("exact-followup.json", "exact_followup.py", "check.py", "bodies.json")},
                "head": subprocess.check_output(["git", "-C", ROOT, "rev-parse", "HEAD"], text=True).strip(),
                "setup": [], "trials": []}
    try:
        with TemporaryDirectory(prefix="rt04-exact-", dir=ROOT.parent) as folder:
            scratch = Path(folder)
            with server(args.server.resolve(strict=True), scratch / "author", timeout=90) as author:
                with server(args.server.resolve(strict=True), scratch / "fresh", timeout=90) as fresh:
                    for layout in FOLLOWUP["layouts"]:
                        for mask in FOLLOWUP["masks"]:
                            run_pairs(author, fresh, evidence, layout, mask, scratch)
    except BaseException as failure:
        evidence["interruption"] = repr(failure)
        raise
    finally:
        try:
            shutdown_suite_daemons()
        finally:
            with args.output.open("wb") as output:
                with gzip.GzipFile(fileobj=output, mode="wb", filename="", mtime=0) as archive:
                    archive.write(json.dumps(evidence, sort_keys=True, indent=2).encode() + b"\n")


if __name__ == "__main__":
    main()
