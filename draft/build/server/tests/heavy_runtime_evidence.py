"""Independent ADR-040/v3 and scheduling replay for the hosted pinned experiment.

The native comparisons are local test observations. They confer no proof authority.
Run against a single server, or against the six isolated builds described in
implementation-071-runtime-evidence.md.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_duplicates_e2e import session
from atomic_builtins import publish
from libc_fixtures import publish_scoped_errno
from mcp_e2e import scope
from pinned_fiber_target import author as author_fibers
from pinned_heavy_loop_target import author, generated_policy, generated_quantum, recording_compiler
from resume_context_e2e import verify

SRC = Path(__file__).resolve().parents[3] / "src/server"
# The ordered list is literal, independent of the producer's include_str! calls.
V3 = """native.rs native_runtime.rs native_runtime_std.rs native_small_float.rs
native_f80.rs native_simd.rs builtin.rs native_atomic_runtime.rs native_host_thread.rs
native_pthread.rs native_local_tasks.rs c_abi.rs native_errno.rs native_errno_provider.rs
native_errno_start.rs native_start.rs""".split()
TARGET = {"arch": "x86_64", "os": "linux"}
LOOP = """{
    let mut left: U64 = 2_000_000u64;
    while left > 0u64 { left = left - 1u64; }
    19i64
}"""


def sha(data):
    return hashlib.sha256(data).hexdigest()


def digest(value):
    return sha(json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True).encode())


def check(ok, message):
    if not ok:
        raise ValueError(message)


def verify_observation(server_sha, snapshots, evidence, runtime, name="budget"):
    view, rows = evidence
    packages = [Path(s["package_path"]) for s in snapshots]
    manifest = json.loads((packages[-1] / "manifest.json").read_bytes())
    check(view["native"] == "UNCHECKED" and view["target"] == "linux-x86_64", "target")
    check(view["scope"] == "hosted_source_calls", "scope")
    calls = {}
    for package in packages:
        for edge in json.loads((package / "verification_obligations.json").read_bytes()):
            if edge["kind"] != "call_compatibility" or edge["callerImplHash"] not in view["functions"]:
                continue
            call = {re.sub("([A-Z])", r"_\1", k).lower(): v for k, v in edge.items()}
            check(calls.setdefault(edge["obligationHash"], call) == call, "call collision")
    ordered = [calls[k] for k in sorted(calls)]
    context = digest(["llmlang-source-scheduling/v1", name, manifest["dependencies"],
                      view["scope"], view["target"], ordered, server_sha, view["functions"]])
    check(view["context"] == context, "scheduling context")
    check(any(row["primitive"] == "builtin__task_run_cancellable_fiber_pair_i64" for row in rows), "runner")
    for row in rows:
        check(row["target"] == TARGET and row["status"] == "ASSUMED", "provider status")
        check(row["primitive_runtime_digest"] == runtime, "v3 runtime")
        schema = "llmlang-host-thread-primitive/v1"
        if row["primitive"] == "unsafe_source":
            schema = "llmlang-unsafe-source-boundary/v1"
        elif row["primitive"].startswith("builtin__libc_"):
            schema = "llmlang-libc-io-primitive/v1"
        expected = digest([schema, TARGET, row["implementation_hash"],
                           runtime, manifest["language_version"], manifest["language_component_registry_digest"],
                           row["primitive_contract"]])
        check(row["primitive_contract_hash"] == "sha256:" + expected, "provider identity")
        for edge in row["calls"]:
            check(calls.get(edge["obligation_hash"]) == edge, "provider obligation")
            check(edge["callee_impl_hash"] == row["implementation_hash"]
                  and edge["caller_required_contract_hash"] == row["contract_hash"], "provider call")
    return len(ordered)


def refused(reason, fn, *args):
    try:
        fn(*args)
    except ValueError as exc:
        check(str(exc) == reason, str(exc))
    else:
        raise ValueError("unexpected acceptance of " + reason)


def build(client, selected, capture, policy, quantum):
    options = {"pinned_heavy_loop": "budget.countdown", "target": "linux-x86_64",
               "pinned_heavy_policy": policy, "pinned_heavy_quantum_ns": quantum}
    if policy is None:
        del options["pinned_heavy_policy"]
    capture.unlink(missing_ok=True)
    built = client.call("build_package", {**selected, **options})
    check(built["verification_status"] == "unchecked" and "build_inputs" not in built, "legacy build")
    if policy is None:
        check(generated_quantum(capture) == [quantum], "implicit policy")
    else:
        check(generated_policy(capture) == [(policy.title(), quantum)], "placement")
    source = capture.read_bytes()
    artifact = Path(built["artifact"])
    observed = artifact.read_bytes()
    check(subprocess.run([artifact], timeout=15).returncode == 0, "native observation")
    # Historical builds have no unified input receipt. A replay request
    # must fail before compiling or replacing the prior observed image.
    capture.unlink()
    unsupported = client.call("build_package", {**selected, **options,
        "expected_build_inputs": {"generated_source_sha256": sha(source)}}, succeeds=False)
    check("requires a unified package" in unsupported["message"], "unsupported receipt")
    check(not capture.exists() and artifact.read_bytes() == observed, "changed artifact")
    return source, artifact, sha(observed)


def replay_fibers(root, store, binaries, runtime, archive):
    """Replay a frozen publication or author the same fixture with fresh run history."""
    if archive:
        snapshots = json.loads(archive.read_bytes())[:3]
        app = snapshots[-1]
        check(app["snapshot_id"] == "afabcfa5cb0928fbb1b52a1616454b35d18a0adfa87e9e24afa263b06be4fad6",
              "wrong archived publication")
    else:
        with session(binaries["baseline"], root / "fiber-author", store) as client:
            builtin = publish(client.call, pinned_fiber=True, libc=True, movable_scope=True,
                              stackful_timer=True, mixed_movable_fiber=True)
            libc = publish_scoped_errno(client.call, builtin)
            app = author_fibers(client, builtin, libc)
        snapshots = [builtin, libc, app]
    observations = {}
    for name in ("baseline", "stack"):
        if name not in binaries:
            continue
        server = binaries[name]
        with session(server, root / ("fiber-" + name), store) as client:
            for snapshot in snapshots:
                restore = client.call("import_package", {"path": snapshot["package_path"]})
                check(restore["snapshot_id"] == snapshot["snapshot_id"], "fiber restore")
            edit = client.call("open_workspace", {"snapshot_id": app["snapshot_id"]})
            view, rows = verify(client, edit)
            count = verify_observation(sha(server.read_bytes()), snapshots, (view, rows),
                                       runtime, "pinned_fiber")
            check((count, len(view["functions"]), len(rows), sum(len(r["calls"]) for r in rows))
                  == (117, 36, 37, 79), "fiber evidence coverage")
            observations[name] = view, rows
            if name == "stack":
                old, providers = observations["baseline"]
                check(rows == providers and old["functions"] == view["functions"]
                      and old["context"] != view["context"], "fiber context separation")
            print(store, name, "pinned_fiber", count, view["context"], flush=True)
    return observations


def reviewed_completion(root, store, builds, runtime):
    """The unified caller actually consumes the reviewed live-grant transition."""
    from synchronization_checks import check_synchronization
    from unified_completion_contracts_e2e import ROOT, author as author_completion

    state = root / "unified"
    with session(builds["baseline"], state, store) as client:
        builtin = client.call("import_package", {"path": str(ROOT / "builtin")})
        publication, prior, _ = author_completion(client, builtin)
        request = {"package_name": "waits", "target": "linux-x86_64",
                   "expected_version_hash": publication["version_hash"], "optimize": False}
        built = client.call("build_package", request)
        artifact = Path(built["artifact"])
        check(built["verification_status"] == "unchecked"
              and subprocess.run([artifact], timeout=15).returncode == 0, "unified observation")
        image = sha(artifact.read_bytes())
        stale = dict(built["build_inputs"], generated_source_sha256="0" * 64)
        failed = client.call("build_package", dict(request, expected_build_inputs=stale), succeeds=False)
        check(failed["code"] == "MissingDependency" and "recorded build inputs differ" in failed["message"]
              and sha(artifact.read_bytes()) == image, "forged unified input")
        edit = client.call("open_workspace", {"package_name": "waits"})
        report = prior["report"]["report"]
        protocol = report["completion_protocol"]
        check_synchronization(protocol)
        check(all(row["primitive_runtime_digest"] == runtime
                  for row in report["primitive_boundaries"]), "unified runtime")
        check(client.call("verify_workspace", scope(edit))["report"]["ok"], "warm verification")
    if "invalid" in builds:
        with session(builds["invalid"], state, store) as client:
            result = client.call("verify_workspace", scope(edit))["report"]
            check(not result["ok"] and "hosted completion protocol differs" in result["message"],
                  "missing grant insertion")
            error = client.call("commit_workspace", scope(edit), succeeds=False)
            check(error["code"] == "VerificationFailed", "invalid grant commit")
    with session(builds["baseline"], state, store) as client:
        refreshed = client.call("verify_workspace", scope(edit))
        check(refreshed["report"]["ok"] and refreshed["scheduling_projection"] == prior["scheduling_projection"],
              "restored scheduling projection")
        for key in ("completion_protocol", "primitive_boundaries", "concurrency_checks"):
            check(refreshed["report"]["report"][key] == report[key], "restored " + key)
    print(store, "completion", len(report["concurrency_checks"]), protocol["model_hash"], flush=True)
    return protocol


def exercise(root, store, binaries, runtime, archive):
    root.mkdir()
    wrapper, capture = recording_compiler(root)
    baseline = binaries["baseline"]
    with session(baseline, root / "author", store) as client:
        builtin = publish(client.call, pinned_fiber=True)
        app = author(client, builtin, "budget", LOOP, cancel_while_parked=True)
    snapshots = [builtin, app]
    selected = {"snapshot_id": app["snapshot_id"]}
    hashes = {name: sha(binary.read_bytes()) for name, binary in binaries.items()}
    state = root / "restore"
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}), session(baseline, state, store) as client:
        for snapshot in snapshots:
            restored = client.call("import_package", {"path": snapshot["package_path"]})
            check(restored["snapshot_id"] == snapshot["snapshot_id"], "snapshot")
        opened = client.call("open_workspace", selected)
        original = verify(client, opened)
        count = verify_observation(hashes["baseline"], snapshots, original, runtime)
        refused("scheduling context", verify_observation, "0" * 64, snapshots, original, runtime)
        refused("v3 runtime", verify_observation, hashes["baseline"], snapshots, original, "sha256:" + "0"*64)
        forged = [dict(original[1][0], primitive_contract={}), *original[1][1:]]
        refused("provider identity", verify_observation, hashes["baseline"], snapshots,
                (original[0], forged), runtime)
        source, artifact, image = build(client, selected, capture, "uniform", 100_000)
        alternate, path, _ = build(client, selected, capture, "uniform", 200_000)
        check(source != alternate and path != artifact, "quantum separation")
        check(sha(artifact.read_bytes()) == image, "alternate overwrote original")
        artifact.write_bytes(b"damaged test image")
        check(build(client, selected, capture, "uniform", 100_000)[0] == source, "repair")
        implicit = build(client, selected, capture, None, 100_000)[0]
        check(verify(client, opened) == original, "configuration changed source evidence")
        print(store, "baseline", count, "calls", len(original[1]), "providers", sha(source), flush=True)

    evidence = {"baseline": original}
    for name, binary in binaries.items():
        if name in ("baseline", "invalid"):
            continue
        with patch.dict(os.environ, {"RUSTC": str(wrapper)}), session(binary, state, store) as client:
            if hashes[name] != hashes["baseline"]:
                refused("scheduling context", verify_observation, hashes[name], snapshots, original, runtime)
            if name != "unrelated":
                error = client.call("commit_workspace", scope(opened), succeeds=False)
                check("scheduling inputs changed" in error["message"], "stale commit")
            current = verify(client, opened)
            verify_observation(hashes[name], snapshots, current, runtime)
            check(current[1] == original[1] and current[0]["functions"] == original[0]["functions"],
                  "source premises changed")
            emitted, _, _ = build(client, selected, capture, "uniform", 100_000)
            check((source == emitted) == (name == "unrelated"), "generated input " + name)
            check((current == original) == (name == "unrelated"), "context " + name)
            print(store, name, sha(emitted), current[0]["context"], flush=True)
            if name == "policy":
                check(build(client, selected, capture, None, 100_000)[0] == implicit, "unconsumed policy")
            evidence[name] = current
    return (evidence, replay_fibers(root, store, binaries, runtime, archive),
            reviewed_completion(root, store, binaries, runtime))


if __name__ == "__main__":
    supplied = Path(sys.argv[1]).resolve()
    names = ["baseline", "unrelated", "placement", "policy", "stack", "invalid"]
    builds = {name: supplied / name for name in names} if supplied.is_dir() else {"baseline": supplied}
    runtime = "sha256:" + digest(["llmlang-primitive-runtime/v3", *((SRC / name).read_text() for name in V3)])
    if supplied.is_dir():
        identities = {k: sha(v.read_bytes()) for k, v in builds.items()}
        check(identities["baseline"] == identities["unrelated"] and len(set(identities.values())) == 5,
              "expected four distinct code changes and an unchanged documentation control")
    archive = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    with TemporaryDirectory() as tmp:
        results = [exercise(Path(tmp) / store, store, builds, runtime, archive) for store in ("file", "sqlite")]
        check(results[0] == results[1], "store disagreement")
