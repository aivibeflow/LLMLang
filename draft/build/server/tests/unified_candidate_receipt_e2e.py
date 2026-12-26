"""Small cold-store control for candidate evidence. Never emits a maintained roster."""
import argparse
from copy import deepcopy
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import current_linux_publication_roster as roster
from unified_cycle_e2e import author, check_publication_links
import check_unified_acceptance as audit
import unified_roster_receipt as receipt


def exercise(args, work):
    pins = dict(candidate=args.candidate, pr_head=args.pr_head, main=args.main)
    context = receipt.context(pins, args.server, args.server_sha256)
    with roster.session(args.server, work / "author") as client:
        provider, consumer = author(client)
        graph = {pub["package_name"]: dict(pub, package_path=roster.clean_git_package(work / pub["package_name"], pub))
                 for pub in (provider, consumer)}
        expected = {name: roster.read_active_package(client, name, pub) for name, pub in graph.items()}
    active = {name: pair[0] for name, pair in expected.items()}
    stores = {}
    for store in receipt.STORES:
        with roster.session(args.server, work / store, store) as client:
            roster.restore(client, graph)
            check_publication_links(client, consumer)
            stores[store] = {}
            for name, pub in graph.items():
                record = stores[store][name] = {}

                def execute(artifact, level):
                    if name == provider["package_name"]:
                        assert Path(artifact["artifact"]).suffix == ".rlib"
                        assert subprocess.check_output(["ar", "t", artifact["artifact"]], timeout=10).strip()
                    else:
                        run = subprocess.run([artifact["artifact"]], capture_output=True, timeout=10)
                        assert run.returncode == 3, (name, level, run)

                assert roster.read_active_package(client, name, pub, expected[name][1], execute,
                                                  observation=record) == expected[name]
    assert context == receipt.context(pins, args.server, args.server_sha256)
    # These test package names have no historical correspondence. The
    # maintained-inventory validator must reject them even with valid pins.
    source = {name: {"historical_rows": {}} for name in graph}
    data, witness = roster.candidate_receipt(source, active, context, stores)
    data, witness = json.loads(json.dumps([data, witness]), object_pairs_hook=audit.unique)

    def verify(summary, observations):
        return receipt.verify(summary, observations, pins, context["parents"], context["tree"],
                              context["cargo_lock_sha256"], args.server_sha256)

    assert verify(data, witness)["levels"] == ["O0", "O3"]
    try:
        audit.roster_summary(data, roster.source_roster(), roster.attach_candidates)
    except ValueError as error:
        assert "correspondence drift" in str(error)
    else:
        raise AssertionError("synthetic packages counted as maintained publications")
    name = consumer["package_name"]
    caller = data["packages"][name]["current"]
    assert len(caller["outside_manifest"]) == 1
    assert len(caller["omitted_as_binding"]["O0"]) == 2
    pin, = [key for key, row in caller["rows"].items() if row["selected_as_binding"]]
    assert caller["rows"][pin]["caller_obligations"]
    for field in ("candidate", "main", "pr_head", "toolchain", "source", "premise", "binding", "build",
                  "omitted", "status", "store", "archive", "ast", "artifact", "interface"):
        changed, cold = deepcopy(data), deepcopy(witness)
        package = changed["packages"][name]["current"]
        obs = cold["stores"]["sqlite"][name]
        if field in pins:
            changed["context"]["pins"][field] = "0" * 40
        elif field == "toolchain":
            changed["context"]["server_sha256"] = "0" * 64
        elif field == "source":
            package["rows"][pin]["source_sha256"] = "0" * 64
        elif field == "premise":
            package["rows"][pin]["premises_sha256"] = "0" * 64
        elif field == "binding":
            package["build_inputs"]["O3"]["bindings"][0]["impl_hash"] = "0" * 64
        elif field == "build":
            package["build_inputs"]["O0"]["generated_source_sha256"] = "0" * 64
        elif field == "omitted":
            package["outside_manifest"] = []
        elif field == "interface":
            package["rows"][pin]["interfaces"][0]["name"] = "substituted"
        elif field == "status":
            package["verification_status"] = "checked"
        elif field == "store":
            del cold["stores"]["file"]
        elif field == "archive":
            obs["archive_files"]["functions.dump"] = "0" * 64
        elif field == "ast":
            obs["tables"]["functions"][pin]["semanticBody"] = {}
            package["cold_sha256"]["sqlite"] = receipt.digest(obs)
        else:
            obs["builds"]["O3"]["artifact_sha256"] = "0" * 64
        try:
            verify(changed, cold)
        except ValueError:
            continue
        raise AssertionError("accepted substituted " + field)
    print("File and SQLite cold O0/O3 controls passed, 15 substitutions refused, no maintained package credit")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    for option in ("candidate", "pr-head", "main", "server-sha256"):
        parser.add_argument("--" + option, required=True)
    if not __debug__:
        parser.error("requires assertions")
    with TemporaryDirectory() as root:
        exercise(parser.parse_args(), Path(root))
