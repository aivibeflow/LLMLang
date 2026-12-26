"""Run only the five preregistered ordinary Toolchain profiles."""
import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import runpy
import shlex
import shutil
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def commit(client, request):
    result = client.client.call_tool("commit_workspace", request)
    content = result.get("structuredContent") or json.loads(result["content"][0]["text"])
    return {"tool_error": result.get("isError", False), "result": content}


def trace_boogie(root):
    binary = shutil.which(os.environ.get("BOOGIE", "boogie"))
    if not binary:
        raise FileNotFoundError("Boogie is required")
    logs = root / "boogie-input"
    logs.mkdir()
    wrapper = root / "boogie"
    wrapper.write_text(
        "#!/bin/sh\n"
        "if [ -f obligations.bpl ]; then\n"
        f"    cp obligations.bpl {shlex.quote(str(logs))}/$$.bpl || exit 1\n"
        "fi\n"
        f"exec {shlex.quote(binary)} \"$@\"\n"
    )
    wrapper.chmod(0o700)
    return wrapper, logs


def run_candidate(executable, scratch, author, archive=None):
    from mcp_e2e import scope, server, stop_suite_daemon
    from package_certificates_target import traced_z3

    scratch.mkdir()
    z3, z3_logs = traced_z3(scratch)
    boogie, boogie_logs = trace_boogie(scratch)
    catalog = scratch / "catalog"
    def traces():
        return {
            "z3": [path.read_text() for path in sorted(z3_logs.iterdir())],
            "boogie": [path.read_text() for path in sorted(boogie_logs.iterdir())],
        }

    try:
        with patch.dict(os.environ, Z3=str(z3), BOOGIE=str(boogie)):
            with server(executable, catalog) as client:
                if archive is not None:
                    client.install_archives(archive)
                work, inputs = author(client)
                request = scope(work)
                verification = client.call("verify_workspace", request)
                verify_inputs = traces()
                publication = commit(client, request)
                return {
                    "inputs": inputs,
                    "request": request,
                    "verify": verification,
                    "verify_backend_inputs": verify_inputs,
                    "commit": publication,
                    "verify_and_commit_backend_inputs": traces(),
                }
    finally:
        stop_suite_daemon(catalog)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("scratch", type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    args.scratch.mkdir()

    sys.path.insert(0, str(TESTS))
    from c_import_target import make_archive
    from mcp_e2e import shutdown_suite_daemons

    owners = BENCH / "POB006-NATIVE-OWNERS-01/bodies.json"
    cleanup_dir = BENCH / "POB006-ORDERED-PROCESS-01"
    typed_dir = BENCH / "POB-025-TYPED-INDEX-WITNESSES-01"
    cleanup = runpy.run_path(str(cleanup_dir / "check.py"))
    typed = runpy.run_path(str(typed_dir / "check.py"))
    prior = {name: entry["canonicalBody"] for name, entry in json.loads(owners.read_text()).items()}
    archive = make_archive(args.scratch, "pob006_process_events",
                           (cleanup_dir / "observer.c").read_text(), "-O2")

    def author_cleanup(client, label):
        work, pins = cleanup["author"](client, label, "reference", prior, archive)
        return work, {"pins": pins, "identities": work["identities"]}

    def author_typed(client, label):
        work = typed["author_direct"](client, "typed_" + label, (label,), True)
        if "authoring_error" in work:
            raise RuntimeError(work["authoring_error"])
        ids = typed["inspect"](client, work, (label,))
        tables = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})["tables"]
        rules = [row for row in tables["contract_rules"].values() if row["contractHash"] == ids["lookup"]]
        assert sorted((row["kind"], row["predicate"]["expression"]) for row in rules) == sorted(
            (row["kind"], row["predicate"]) for row in typed["RULES"]
        ), rules
        return work, {
            "identities": ids, "canonical_body": typed["BODIES"][label],
            "rules": sorted(rules, key=lambda row: row["ruleHash"]),
        }

    candidates = {
        "cleanup_reference": (lambda client: author_cleanup(client, "reference"), archive),
        "cleanup_deferred": (lambda client: author_cleanup(client, "deferred"), archive),
        **{label: (lambda client, label=label: author_typed(client, label), None)
           for label in typed["DIRECT"]},
    }
    paths = [
        owners, BENCH / "cases/POB-006.json", BENCH / "cases/POB-025.json",
        *(cleanup_dir / name for name in ("check.py", "bodies.json", "observer.c")),
        *(typed_dir / name for name in ("check.py", "bodies.json")),
    ]
    rows = {}
    try:
        for label, (author, attachment) in candidates.items():
            rows[label] = run_candidate(args.server, args.scratch / label, author, attachment)
    finally:
        shutdown_suite_daemons()
    print(json.dumps({
        "server_sha256": digest(args.server), "archive_sha256": digest(archive),
        "fixture_sha256": {str(path.relative_to(ROOT)): digest(path) for path in paths},
        "cases": rows,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
