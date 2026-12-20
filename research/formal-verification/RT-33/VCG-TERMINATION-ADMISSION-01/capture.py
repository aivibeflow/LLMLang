"""Record ordinary Toolchain source and admission probes over disposable catalogs."""

from argparse import ArgumentParser
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
FIXTURE = json.loads((HERE / "fixtures.json").read_bytes())
WAVE = runpy.run_path(str(HERE.parent / "VCG-MODULAR-WAVE-01" / "capture.py"))
Transcript, digest = WAVE["Transcript"], WAVE["digest"]

from associated_operations_target import function, publish_as, version
from mcp_e2e import local, read_object, scope, server, shutdown_suite_daemons, stop_suite_daemon
from package_certificates_target import traced_z3


def author(log, fixture, name, body, rules):
    workspace = log.call("create_package", {"name": fixture["package"], "language_version": FIXTURE["languageVersion"]})
    contract = local("contract")
    edited = log.apply(workspace, name, [
        version("1"), {"op": "put_contract", "id": "contract", "rules": rules},
        function("subject", fixture["signature"], body, contract), *publish_as("subject", contract=contract),
    ])
    return workspace, edited


def loop_case(log, label):
    fixture = FIXTURE["loop"]
    source = {"explicit_rank": "reference", "unrecognized_ensures": "straight"}.get(label, label)
    rules = list(fixture["functionalRules"])
    if label == "explicit_rank":
        rules.append(fixture["rankRule"])
    if label == "unrecognized_ensures":
        rules.append(fixture["opaqueRule"])
    workspace, edited = author(log, fixture, label, fixture["bodies"][source]["canonicalBody"], rules)
    if "identities" not in edited:
        log.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        return
    log.inspect(edited)
    log.call("verify_workspace", scope(edited))
    log.inspect(edited)
    log.call("commit_workspace", scope(edited))


def body_history(state, workspace, subject):
    tables = state["workspaces"][workspace]["program"]["tables"]
    key, = [key for key, value in tables["verification_obligations"].items()
            if value["caller_impl_hash"] == subject and value["kind"] == "body_conformance"]
    return key, tables["verification_obligations"][key], {
        key_run: run for key_run, run in tables["verification_runs"].items()
        if run["obligation_hash"] == key
    }


def prepare_destination(name, base, workspace, subject, reference):
    """Remove exact selected rows. Keep all copied honest rows under their own IDs."""
    state = deepcopy(base)
    tables = state["workspaces"][workspace]["program"]["tables"]
    key, row, runs = body_history(state, workspace, subject)
    removed = None
    added = None
    if name not in ("reference_cold", "retained_bad_cold"):
        removed = {"id": key, "row": tables["verification_obligations"].pop(key), "runs": runs}
        for run_key in runs:
            tables["verification_runs"].pop(run_key)
    if name == "bad_stale":
        id_other, row_other, runs_other = reference
        assert id_other not in tables["verification_obligations"]
        assert not tables["verification_runs"].keys() & runs_other.keys()
        tables["verification_obligations"][id_other] = row_other
        tables["verification_runs"].update(runs_other)
        added = {"id": id_other, "row": row_other, "runs": runs_other}
    if name == "retained_bad_stale":
        retired_keys = [id_old for id_old, candidate in tables["verification_obligations"].items()
                        if candidate["kind"] == "body_conformance" and id_old != key
                        and candidate["caller_impl_hash"] in tables["functions"]]
        retired, = retired_keys
        added = {"retainedId": retired, "row": tables["verification_obligations"][retired],
                 "runs": {key_run: run for key_run, run in tables["verification_runs"].items()
                          if run["obligation_hash"] == retired}}
        assert added["runs"] and all(run["status"] == "VERIFIED" for run in added["runs"].values())
    assert all(tables[table] == rows for table, rows in base["workspaces"][workspace]["program"]["tables"].items()
               if table not in ("verification_obligations", "verification_runs"))
    identity_tables = {table: rows for table, rows in tables.items()
                       if table not in ("verification_obligations", "verification_runs")}
    source_bytes = json.dumps(identity_tables, sort_keys=True, separators=(",", ":")).encode()
    record = {"initialId": key, "initialRow": row, "initialRuns": runs, "removed": removed, "added": added,
              "sourceTablesSha256": sha256(source_bytes).hexdigest()}
    return state, record


def call_in_catalog(executable, root, streams, out, func):
    try:
        with server(executable, root, state_store="json", timeout=30) as client:
            log = Transcript(client, streams)
            out["transcript"] = log.entries
            return func(log)
    except Exception as error:
        out["captureError"] = f"{type(error).__name__}: {error}"
        return None
    finally:
        stop_suite_daemon(root)


def retained_origin(log):
    fixture = FIXTURE["admission"]
    workspace = log.call("create_package", {"name": fixture["package"], "language_version": FIXTURE["languageVersion"]})
    contract = local("contract")
    edited = log.apply(workspace, "retained-origin", [
        version("1"), {"op": "put_contract", "id": "contract", "rules": fixture["rules"]},
        function("retired", fixture["signature"], fixture["reference"]["canonicalBody"], contract),
        function("subject", fixture["signature"], fixture["bad"]["canonicalBody"], contract),
        *publish_as("subject", contract=contract),
    ])
    assert "identities" in edited, edited
    log.call("verify_workspace", scope(edited))
    log.inspect(edited)
    return edited


def origin_case(log, name, delete):
    fixture = FIXTURE["admission"]
    _, edited = author(log, fixture, name, fixture[name]["canonicalBody"], fixture["rules"])
    assert "identities" in edited, edited
    log.call("verify_workspace", scope(edited))
    tables = log.inspect(edited)["tables"]
    subject = edited["identities"]["subject"]
    if delete is not None:
        key, = [key for key, row in tables["verification_obligations"].items()
                if row["kind"] == "body_conformance" and row["callerImplHash"] == subject]
        uri = f"llmlang://workspace/{edited['workspace_id']}/object/verification_obligations/{key}"
        record = read_object(log.session, uri)
        delete["resource"] = {"uri": uri, "contents": record}
        start = len(log.entries)
        log.apply(edited, "delete-obligation", [{"op": "remove_object", "table": "verification_obligations",
                                                "identity": key, "expected_hash": record.get("hash", key)}])
        log.inspect(edited)
        delete["transcript"] = log.entries[start:]
        del log.entries[start:]
    return edited


def admission(executable, scratch, streams, out):
    origins = {}
    for subject in ("reference", "bad"):
        name = subject + "_origin"
        entry = out[name] = {}
        catalog = scratch / name
        deletion = out.setdefault("delete_api", {}) if subject == "reference" else None
        edited = call_in_catalog(executable, catalog, streams, entry, lambda log: origin_case(log, subject, deletion))
        if edited is None:
            return
        state = json.loads((catalog / "state.json").read_bytes())
        origins[subject] = (state, edited)
    reference_state, reference_edit = origins["reference"]
    reference = body_history(reference_state, reference_edit["workspace_id"], reference_edit["identities"]["subject"])
    retained = out["retained_origin"] = {}
    catalog = scratch / "retained_origin"
    edited = call_in_catalog(executable, catalog, streams, retained, retained_origin)
    if edited is None:
        return
    origins["retained"] = (json.loads((catalog / "state.json").read_bytes()), edited)
    for name in ("reference_cold", "reference_omitted", "bad_omitted", "bad_stale",
                 "retained_bad_cold", "retained_bad_stale"):
        record = out[name] = {}
        catalog = scratch / name
        state, edited = origins[name.split("_")[0]]
        subject = edited["identities"]["subject"]
        destination, record["fault"] = prepare_destination(name, state, edited["workspace_id"], subject, reference)
        catalog.mkdir(mode=0o700)
        (catalog / "state.json").write_text(json.dumps(destination))
        assert {item.name for item in catalog.iterdir()} == {"state.json"}

        def trial(log):
            log.inspect(edited)
            log.call("verify_workspace", scope(edited))
            log.inspect(edited)
            log.call("commit_workspace", scope(edited))

        call_in_catalog(executable, catalog, streams, record, trial)


def main():
    parser = ArgumentParser(description=__doc__)
    for name in ("server", "z3", "boogie", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("registration")
    args = parser.parse_args()
    paths = {"server": args.server, "z3": args.z3, "boogieLauncher": args.boogie}
    tools = {key: digest(path.resolve(strict=True)) for key, path in paths.items()}
    assert tools == {name: PLAN["toolchain"][name + "Sha256"] for name in tools}, tools
    assert platform.python_version() == PLAN["toolchain"]["python"] and platform.machine() == "x86_64"
    baseline = PLAN["integratedHead"]
    for path, expected in (("draft/src/server", "serverTree"), ("draft/src/library", "libraryTree"),
                           ("draft/build/server/Cargo.lock", "cargoLockBlob")):
        identity = subprocess.check_output(["git", "-C", ROOT, "rev-parse", f"{baseline}:{path}"], text=True).strip()
        assert identity == PLAN[expected]
    subprocess.run(["git", "-C", ROOT, "diff", "--exit-code", baseline, "--", "draft/src", "draft/build/server",
                    "draft/build/library"], check=True)
    result = {"integratedHead": baseline, "registration": args.registration, "seed": os.environ["PYTHONHASHSEED"],
              "tools": tools, "fixtureSha256": digest(HERE / "fixtures.json"), "protocolSha256": digest(HERE / "protocol.json"),
              "captureSha256": digest(__file__), "loop": {}, "admission": {}}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.output.parent, prefix="admission-") as path:
        scratch = Path(path)
        try:
            with patch.dict(os.environ, Z3=str(args.z3.resolve()), BOOGIE=str(args.boogie.resolve()), LC_ALL="C"):
                observer, streams = traced_z3(scratch)
                with patch.dict(os.environ, Z3=str(observer)):
                    for label in PLAN["ordinaryLoop"]["order"]:
                        out = result["loop"][label] = {}
                        call_in_catalog(args.server.resolve(), scratch / label, streams, out,
                                        lambda log: loop_case(log, label))
                    admission(args.server.resolve(), scratch, streams, result["admission"])
        finally:
            shutdown_suite_daemons()
            args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
