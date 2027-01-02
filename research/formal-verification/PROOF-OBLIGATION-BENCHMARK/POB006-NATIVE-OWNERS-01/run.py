"""Replay POB-006 through ordinary Toolchain owned cleanup and an inert observer."""

import argparse
from collections import Counter
from hashlib import file_digest, sha256
from itertools import product
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))

from associated_operations_target import PLAIN, borrow, function, publish_as, version
from c_import_target import binding, declaration, make_archive
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons, stop_suite_daemon

BASELINE = "4e70cf996ef4598521c62f59b98af55f22967a6c"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
BINARY = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
EDITION = "2.5.8.1.1"
NAME = "pob_cleanup"
RECORD = f"{NAME}.Owner"
OWNER = f"Structure<{RECORD}>"
OPERATION_SIGNATURE = "(count: I32, fail: I32) -> I32"
SIGNATURES = {
    "acquire": f"(id: I32) -> {OWNER}",
    "dispose": f"safe (self: {borrow(OWNER, 'exclusive')}) -> Unit",
    "finish": "(fail: I32) -> I32",
    "reference_scope": OPERATION_SIGNATURE,
    "defer_final": f"(count: I32) -> {OWNER}",
    "reference": OPERATION_SIGNATURE,
    "deferred": OPERATION_SIGNATURE,
}
DOMAIN = tuple(product(range(4), (False, True)))


def digest(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def history(count, fail, deferred):
    """Write the expected trace directly from the observation boundary."""
    scopes = list(range(count - int(deferred and fail and count > 0)))
    return [*range(100, 100 + count), 900 + int(fail),
            *(200 + tag for tag in reversed(scopes)), 950,
            *([200 + count - 1] if len(scopes) != count else [])]


def ownership(events):
    """Check unique creation, no invalid release, and the final live owner set."""
    live, created = set(), set()
    for value in events:
        if 100 <= value <= 102:
            tag = value - 100
            assert tag not in created
            created.add(tag)
            live.add(tag)
        elif 200 <= value <= 202:
            tag = value - 200
            assert tag in live
            live.remove(tag)
        else:
            assert value in (900, 901, 950)
    return {"created": sorted(created), "live": sorted(live)}


def publication(client, directory, bodies, archive):
    workspace = client.call("create_package", {"name": NAME, "language_version": EDITION})
    functions = [
        version("1"), PLAIN,
        {"op": "put_structure", "id": "owner", "name": RECORD, "parents": [],
         "fields": [{"name": "tag", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": RECORD, "structure": local("owner"), "expected_structure": None},
        declaration("event_c", "observe_cleanup_event", archive), *binding("event_c", target=True),
        function("event", "(event: I32) -> I32", f"{{ {NAME}::event_c(event) }}"),
        *publish_as("event"),
    ]
    for label, signature in SIGNATURES.items():
        functions.append(function(label, signature, bodies[label]))
        if label in {"reference", "deferred"}:
            functions.extend(binding(label, exported=True))
        else:
            functions.extend(publish_as(label, f"{RECORD}.dispose" if label == "dispose" else None))
    applied = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "pob006-real-owned-cleanup", functions,
    ))
    identities = applied["identities"]
    source_row_pins = {}
    for label, body in bodies.items():
        implementation = identities[label]
        node = read_object(client, f"llmlang://workspace/{applied['workspace_id']}/object/functions/{implementation}")
        source = node["row"]["canonical_body"]
        expected = body.replace(f"record::{NAME}::Owner", f"Record_{identities['owner']}")
        assert "".join(source.split()) == "".join(expected.split()), (label, source)
        source_row_pins[label] = {"implementation": implementation, "source_sha256": sha256(source.encode()).hexdigest()}

    client.install_archives(archive)
    verified = client.call("verify_workspace", scope(applied))["report"]
    assert verified["ok"], verified
    details = verified["report"]
    committed = client.call("commit_workspace", scope(applied))
    package = Path(committed["package_path"])
    assert package == directory / NAME / "1"
    obligations = json.loads((package / "verification_obligations.json").read_text())
    runs = json.loads((package / "verification_runs.json").read_text())
    known = {row["obligationHash"]: row["kind"] for row in obligations}
    classified = Counter((known[row["obligationHash"]], row["status"]) for row in runs)
    return committed, {
        "status": details["status"],
        "report_keys": sorted(details),
        "unsupported": details.get("unsupported", []),
        "reported_assumption_count": len(details.get("primitive_boundaries", [])),
        "obligation_kinds": dict(Counter(known.values())),
        "run_roles": [{"kind": kind, "status": status, "count": n} for (kind, status), n in sorted(classified.items())],
        "source_rows": source_row_pins,
        "cleanup_record": identities["owner"],
        "foreign_observer": identities["event_c"],
    }


def native(artifact, label, count, fail):
    code = """import ctypes, sys
module = ctypes.CDLL(sys.argv[1])
function = getattr(module, "llmlang_c_" + sys.argv[2])
function.argtypes = (ctypes.c_int32, ctypes.c_int32)
function.restype = ctypes.c_int32
print("r:" + str(function(int(sys.argv[3]), int(sys.argv[4]))))
"""
    parsed = subprocess.run([sys.executable, "-B", "-c", code, str(artifact), label, str(count),
                             str(int(fail))], text=True, capture_output=True, timeout=8, check=True)
    assert not parsed.stderr
    lines = parsed.stdout.splitlines()
    assert lines[-1] == f"r:{17 if fail else 0}", parsed
    assert all(line.startswith("e:") for line in lines[:-1]), lines
    return [int(line[2:]) for line in lines[:-1]], int(lines[-1][2:])


def compare_cases(artifact):
    corpus = HERE.parent
    sys.path.insert(0, str(corpus))
    from oracles import cleanup

    rows = []
    for label, deferred in (("reference", False), ("deferred", True)):
        independently_archived = dict(cleanup(deferred))
        assert set(independently_archived) == set(DOMAIN)
        for count, fail in DOMAIN:
            events, result = native(artifact, label, count, fail)
            assert events == history(count, fail, deferred), (label, count, fail, events)
            boundary = events.index(950)
            scoped = ownership(events[:boundary])
            complete = ownership(events)
            assert scoped["created"] == complete["created"] == list(range(count))
            assert complete["live"] == []
            assert (not scoped["live"]) == independently_archived[count, fail]
            rows.append({"route": label, "acquisitions": count, "failure": fail, "result": result,
                         "native_events": events, "live_at_scope_boundary": scoped["live"],
                         "live_after_export": complete["live"], "scoped_o1": not scoped["live"]})
    return rows


def source_ids():
    paths = (
        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock",
        "draft/build/server/tests/associated_operations_target.py",
        "draft/build/server/tests/c_import_target.py",
    )
    pins = {path: subprocess.check_output(["git", "rev-parse", f"{BASELINE}:{path}"],
                                         cwd=ROOT, text=True).strip() for path in paths}
    assert pins == {path: subprocess.check_output(["git", "rev-parse", f"{SERVER_SOURCE}:{path}"],
                                                  cwd=ROOT, text=True).strip() for path in paths}
    return pins


def case(executable, root):
    bodies = {name: item["canonicalBody"] for name, item in json.loads((HERE / "bodies.json").read_bytes()).items()}
    subject = json.loads((HERE.parent / "cases/POB-006.json").read_bytes())
    assert subject["id"] == "POB-006" and subject["revision"] == 1 and subject["oracle"] == "cleanup"
    archive = make_archive(root, "pob006_events", (HERE / "observer.c").read_text(), "-O2")
    initial = root / "author"
    with server(executable, initial) as client:
        committed, verification = publication(client, initial / "packages", bodies, archive)
    stop_suite_daemon(initial)

    downstream = root / "consumer"
    with server(executable, downstream) as client:
        client.install_archives(archive)
        restored = client.call("import_package", {"path": committed["package_path"]})
        assert restored["snapshot_id"] == committed["snapshot_id"]
        native_result = client.call("build_package", {
            "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64", "artifact_kind": "c_shared",
            "optimize": True,
        })
        assert native_result["snapshot_id"] == committed["snapshot_id"]
        library = Path(native_result["artifact"])
        observed = compare_cases(library)
        files = {role: {"sha256": digest(Path(native_result[role])), "bytes": Path(native_result[role]).stat().st_size}
                 for role in ("artifact", "header")}
        assert not {"debug_artifact", "runtime_provider"} & native_result.keys()
        import_status = restored["verification_status"]
    stop_suite_daemon(downstream)
    return {
        "pob_case_revision": subject["revision"], "ordinary_verification": verification,
        "checked_fresh_package_identity": True, "fresh_import_status": import_status,
        "build_status": native_result["verification_status"], "outputs": files, "observations": observed,
        "observer_archive_sha256": digest(archive),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    assert digest(args.server) == BINARY
    pins = source_ids()
    with TemporaryDirectory(prefix="llmlang-ordinary-pob006-") as temp:
        try:
            result = case(args.server, Path(temp))
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "baseline": BASELINE, "server_sha256": BINARY, "distinct_source_pins": pins,
        "python": platform.python_version(), "environment": f"{platform.system()} {platform.machine()}",
    } | result, sort_keys=True, indent=2))


if __name__ == "__main__":
    assert __debug__
    main()
