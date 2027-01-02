"""Compare exact native action inputs after changing a consumed dependency contract."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import shlex
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
import tomllib
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons, stop_suite_daemon

PIN = "f65b79c82e9399439205ff004d5fdf6b956442cc"
PROVIDER = "action_provider"
CONSUMER = "action_consumer"
EDITION = "2.5.8.1.1"
TARGET = "linux-x86_64"
PROMISES = {"1": "40 <= result <= 41", "2": "41 <= result <= 42", "3": "40 <= result <= 43"}
ORACLE = 41
DRAFT_BODY = "{ return 41; }"
CALLER_PROMISE = "40 <= result <= 42"


def canonical(value):
    """Encode one declared candidate field set deterministically."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    """Identify one exact byte sequence."""
    return sha256(data).hexdigest()


def file_digest(path):
    """Identify one exact file with bounded working memory."""
    hasher = sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1 << 20), b""):
            hasher.update(block)
    return hasher.hexdigest()


def git_bytes(name):
    """Read one immutable plan, source or previous receipt."""
    return subprocess.check_output(["git", "show", f"{PIN}:{name}"], cwd=ROOT)


def change(client, work, label, actions, succeeds=True):
    """Apply a regular version-checked workspace operation batch."""
    request = apply_request(work["workspace_id"], work["revision"], label, actions)
    return client.call("apply_change_set", request, succeeds=succeeds)


def new(client, name):
    """Create a fresh fixture workspace using a fixed available edition."""
    return client.call("create_package", {"name": name, "language_version": EDITION})


def version(value, previous=None):
    """Select a package binding version with its expected predecessor."""
    return {"op": "set_version", "version": value, "expected_version": previous}


def dependency(value, previous=None):
    """Select the exact dependency binding version in the consumer."""
    return {"op": "pin_dependency", "name": PROVIDER, "version": value, "expected_version": previous}


def contract(key, formula):
    """Define one exact postcondition in the established scalar grammar."""
    return {"op": "put_contract", "id": key, "rules": [{"kind": "ensures", "predicate": formula}]}


def function(key, body, provided):
    """Define one ordinary nullary signed scalar provider."""
    return {"op": "put_function", "id": key, "signature": "() -> I64", "canonical_body": body,
            "provided_contract": provided}


def export(key, package, provided):
    """Bind an interface under its exact contract and selected implementation."""
    return [{"op": "put_interface", "id": "api", "name": f"{package}.api", "public_contract": provided},
            {"op": "bind", "interface": local("api"), "implementation": local(key), "expected_implementation": None}]


def provider(client, selected):
    """Publish the same implementation in a provider carrying one required contract."""
    work = change(client, new(client, PROVIDER), f"source-{selected}", [
        version(selected), contract("provided", "result == 41"), contract("required", PROMISES[selected]),
        function("supply", DRAFT_BODY, local("provided")), *export("supply", PROVIDER, local("provided")),
    ])
    snapshot = client.call("commit_workspace", scope(work))
    return snapshot, work["identities"]


def caller_body(ids):
    """Consume the dependency's exact implementation and required contract."""
    return f'{{ return call("{ids["supply"]}", "{ids["required"]}"); }}'


def verify(client, work, caller, ids, expected):
    """Verify the exact caller/body and independently check selected edge identity."""
    answer = client.call("verify_workspace", scope(work))
    row = answer["report"]["report"]
    assert row["status"] == expected and row["calls"] == [{
        "caller_impl_hash": caller, "callee_impl_hash": ids["supply"], "required_contract_hash": ids["required"],
    }], row
    uri = f"llmlang://workspace/{work['workspace_id']}/object/functions/{caller}"
    source = read_object(client, uri)
    assert source["row"]["canonical_body"] == caller_body(ids), source
    return {"edge": row["calls"][0], "status": row["status"], "source": source["row"]["canonical_body"],
            "stored_source_content": source["content_hash"], "boogie_source_sha256": row["boogie_source_sha256"],
            "verdict_cache": answer["cache_stats"]["verdicts"]}


def author(args, directory):
    """Create the shared exact snapshots and exercise two refusal controls."""
    state = directory / "author"
    with server(args.server, state) as client:
        providers = {v: provider(client, v) for v in PROMISES}
        (_, first_ids), (_, changed_ids), (_, weak_ids) = providers.values()
        assert len({ids["required"] for _, ids in providers.values()}) == 3
        for stable in ("supply", "provided", "api"):
            assert first_ids[stable] == changed_ids[stable] == weak_ids[stable]
        base = change(client, new(client, CONSUMER), "baseline", [
            version("1"), dependency("1"), contract("goal", CALLER_PROMISE),
            function("entry", caller_body(first_ids), local("goal")), *export("entry", CONSUMER, local("goal")),
        ])
        before = verify(client, base, base["identities"]["entry"], first_ids, "VERIFIED")
        baseline = client.call("commit_workspace", scope(base))
        current = client.call("open_workspace", {"snapshot_id": baseline["snapshot_id"]})
        inspected = {"workspace_id": current["workspace_id"]}
        unaffected = client.call("inspect_workspace", inspected)
        stale = change(client, current, "stale-dependency", [dependency("2", "3")], succeeds=False)
        assert stale["code"] in ("Conflict", "ValidationFailed"), stale
        assert client.call("inspect_workspace", inspected) == unaffected
        key = base["identities"]["entry"]
        node = read_object(client, f"llmlang://workspace/{current['workspace_id']}/object/functions/{key}")
        revised = change(client, current, "consume-updated-dependency", [
            version("2", "1"), dependency("2", "1"),
            function("entry", caller_body(changed_ids), base["identities"]["goal"]),
            {"op": "bind", "interface": base["identities"]["api"], "implementation": local("entry"),
             "expected_implementation": key},
            {"op": "remove_object", "table": "functions", "identity": key, "expected_hash": node["content_hash"]},
        ])
        after = verify(client, revised, revised["identities"]["entry"], changed_ids, "VERIFIED")
        edited = client.call("commit_workspace", scope(revised))
        weak = change(client, new(client, CONSUMER), "too-weak", [
            version("3"), dependency("3"), contract("goal", CALLER_PROMISE),
            function("entry", caller_body(weak_ids), local("goal")), *export("entry", CONSUMER, local("goal")),
        ])
        weak_verification = verify(client, weak, weak["identities"]["entry"], weak_ids, "UNKNOWN")
        denied = client.call("commit_workspace", scope(weak), succeeds=False)
        assert denied["code"] == "VerificationFailed" and "snapshot_id" not in denied, denied
        assert not (state / "packages" / CONSUMER / "3").exists()
        for item, package in ((before, baseline), (after, edited)):
            binding, = json.loads((Path(package["package_path"]) / "bindings.json").read_text())
            assert binding["interfaceHash"] == base["identities"]["api"]
            assert binding["implHash"] == item["edge"]["caller_impl_hash"]
        assert before["edge"]["caller_impl_hash"] != after["edge"]["caller_impl_hash"]
        assert before["boogie_source_sha256"] != after["boogie_source_sha256"]
    stop_suite_daemon(state)
    return providers, (baseline, edited), {"provider_identities": {v: ids for v, (_, ids) in providers.items()},
                                          "baseline": before, "edited": after, "weak": weak_verification,
                                          "stale_dependency": stale, "weak_commit": denied["code"]}


def import_exact(client, snapshot):
    """Restore the same published snapshot rather than reauthoring a lookalike."""
    result = client.call("import_package", {"path": snapshot["package_path"]})
    assert result["snapshot_id"] == snapshot["snapshot_id"]
    return result["snapshot_id"]


def observed_events(log):
    """Read the pass-through compiler tracing log without interpreting timings."""
    return [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []


def executable_sections(elf):
    """Hash each executable ELF64 section, retaining file and member identity separately."""
    assert elf[:7] == b"\x7fELF\x02\x01\x01"
    table = struct.unpack_from("<Q", elf, 40)[0]
    stride, count, string_index = struct.unpack_from("<HHH", elf, 58)
    assert stride == 64 and 0 < string_index < count
    entries = [struct.unpack_from("<IIQQQQIIQQ", elf, table + i * stride) for i in range(count)]
    string_start, string_size = entries[string_index][4:6]
    strings = elf[string_start:string_start + string_size]
    sections = {}
    for name, kind, flags, _, pos, size, *_ in entries:
        if flags & 4 and size:
            assert kind == 1 and pos + size <= len(elf)
            label = strings[name:strings.index(b"\0", name)].decode()
            assert label not in sections
            sections[label] = digest(elf[pos:pos + size])
    assert sections
    return sections


def code_members(ar, path, source_path):
    """Distinguish compiler-native ELF objects from archive metadata bytes."""
    names = subprocess.check_output([ar, "t", path], text=True).splitlines()
    assert len(names) == len(set(names)) and "lib.rmeta" in names
    data = {name: subprocess.check_output([ar, "p", path, name]) for name in names}
    members = {name: item for name, item in data.items()
               if name != "lib.rmeta" and item.startswith(b"\x7fELF")}
    assert members and len(members) == len(names) - 1, [(name, item[:8], len(item)) for name, item in data.items()]
    native = {name: executable_sections(item) for name, item in members.items()}
    scope = {"native_object_sha256": {name: digest(item) for name, item in members.items()},
             "rust_metadata_sha256": digest(data["lib.rmeta"]),
             "native_object_source_path_occurrences": sum(item.count(os.fsencode(source_path)) for item in members.values()),
             "rust_metadata_source_path_occurrences": data["lib.rmeta"].count(os.fsencode(source_path))}
    return native, scope


def build(args, client, request, scratch, log):
    """Count actual compiles, execute the exact Rust export and retain raw artifact identity."""
    count = len(observed_events(log))
    start = perf_counter_ns()
    result = client.call("build_package", request)
    elapsed = perf_counter_ns() - start
    events = observed_events(log)[count:]
    assert len(events) == 1, events
    export_name, = result["exports"].values()
    assert re.fullmatch(r"llmlang_source_[a-f0-9]+", export_name)
    assert result["verification_status"] == "unchecked"
    artifact = Path(result["artifact"])
    probe_source, probe = scratch / "probe.rs", scratch / "probe"
    probe_source.write_text(f"fn main() {{ println!(\"{{}}\", llmlang_native::{export_name}().ok().unwrap()); }}\n")
    compiler = subprocess.run([args.rustc, "--edition=2021", "-Cstrip=symbols", "--extern",
                               f"llmlang_native={artifact}", probe_source, "-o", probe], capture_output=True, timeout=30)
    assert compiler.returncode == 0 and not compiler.stderr, compiler
    measured = subprocess.run([probe], capture_output=True, text=True, timeout=10, check=True)
    assert measured.stdout == f"{ORACLE}\n" and not measured.stderr
    source_path = events[0].pop("source_path")
    code, identities = code_members(args.ar, artifact, source_path)
    raw = {"elapsed_ns": elapsed, "archive_sha256": file_digest(artifact), **identities}
    stable = {"compiler_invocations": len(events), "generated": events[0], "executable_section_sha256": code,
              "artifact_size_bytes": artifact.stat().st_size, "exports": result["exports"],
              "result": int(measured.stdout), "build_report": result["verification_status"]}
    artifact.unlink()
    probe.unlink()
    return stable, raw


def build_request(snapshot):
    """Pin the ordinary target, artifact kind, runtime profile and optimization."""
    return {"snapshot_id": snapshot, "target": TARGET, "artifact_kind": "native",
            "runtime_profile": "auto", "optimize": True}


def observe_route(args, directory, providers, snapshots, prime):
    """Exercise one fresh catalog or prime it with the exact baseline first."""
    directory.mkdir()
    wrapper, trace = directory / "rustc", directory / "rustc.jsonl"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join((sys.executable, str(HERE / "rustc_trace.py"))) + ' "$@"\n')
    wrapper.chmod(0o755)
    state = directory / "state"
    env = {"RUSTC": str(wrapper), "LLMLANG_STAGE3_REAL_RUSTC": str(args.rustc),
           "LLMLANG_STAGE3_RUSTC_TRACE": str(trace)}
    observed, raw = {}, {}
    with patch.dict(os.environ, env), server(args.server, state) as client:
        if prime:
            import_exact(client, providers["1"][0])
            base = build_request(import_exact(client, snapshots[0]))
            observed["baseline"], raw["baseline"] = build(args, client, base, directory, trace)
        import_exact(client, providers["2"][0])
        edited = build_request(import_exact(client, snapshots[1]))
        invocations = len(observed_events(trace))
        refused = client.call("build_package", edited | {"remote_offer": {"artifact": "sample", "authority": "sample"}},
                              succeeds=False)
        assert refused["code"] == "InvalidArguments" and "unknown field `remote_offer`" in refused["message"]
        assert len(observed_events(trace)) == invocations
        observed["edited"], raw["edited"] = build(args, client, edited, directory, trace)
        if prime:
            observed["repeat"], raw["repeat"] = build(args, client, edited, directory, trace)
            assert observed["edited"] == observed["repeat"]
    stop_suite_daemon(state)
    return observed, raw, refused


def action_comparison(providers, snapshots, authoring, routes, tool_digest):
    """Compare two scoped key representations without claiming remote authorization."""
    registry_source = git_bytes("language-components.toml")
    coordinates = tomllib.loads(registry_source.decode())["components"]
    declarations = {}
    for key, v in (("baseline", "1"), ("edited", "2")):
        row = authoring[key]
        observation = routes["primed"][key]["generated"]
        snapshot = snapshots[int(v) - 1]
        declarations[key] = {
            "request": build_request(snapshot["snapshot_id"]),
            "dependency_snapshot": providers[v][0]["snapshot_id"],
            "source_edge": row["edge"],
            "tool": tool_digest,
            "ordered_registry_coordinates": coordinates,
            "generated_action": observation,
        }
    altered_registry = [coordinates[1], coordinates[0], *coordinates[2:]]
    original = declarations["edited"]
    alternatives = {
        "consumed_contract": original | {"source_edge": declarations["baseline"]["source_edge"]},
        "dependency_selection": original | {"dependency_snapshot": declarations["baseline"]["dependency_snapshot"]},
        "registry_order": original | {"ordered_registry_coordinates": altered_registry},
        "tool_identity": original | {"tool": digest(b"independent comparator tool identity")},
    }
    schema = ("request", "dependency_snapshot", "source_edge", "tool", "ordered_registry_coordinates", "generated_action")

    def encode(action, positional):
        """Compare ordered typed fields with the explicitly named representation."""
        assert set(action) == set(schema)
        return digest(canonical(("llmlang-research-native-action/v1",
                                 [action[key] for key in schema] if positional else action)))

    changes = {label: {"named_changes": encode(value, False) != encode(original, False),
                       "positional_changes": encode(value, True) != encode(original, True)}
               for label, value in alternatives.items()}
    assert all(all(row.values()) for row in changes.values())
    projected_equal = authoring["provider_identities"]["1"]["supply"] == authoring["provider_identities"]["2"]["supply"]
    assert projected_equal and encode(declarations["baseline"], False) != encode(original, False)
    receipt_scope = {"action": encode(original, False), "claimed_catalog": "fixture", "policy_generation": 1}
    changed_scope = receipt_scope | {"policy_generation": 2}
    assert digest(canonical(receipt_scope)) != digest(canonical(changed_scope))
    summary = {"detached_action_encoders": changes,
            "provider_only_projection_aliases_actual_edit": projected_equal,
            "registry_source_sha256": digest(registry_source),
            "authority_claim_control": {"same_compilation_action": receipt_scope["action"] == changed_scope["action"],
                                        "different_receipt_scope": receipt_scope != changed_scope},
               "remote_authority": "unexercised; ordinary build input has no tested remote offer path"}
    return summary, declarations


def main():
    """Run three serial cold/primed pairs and keep elapsed data separate."""
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("server", "boogie", "z3", "rustc", "ar"):
        parser.add_argument(option, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--samples", type=Path, required=True)
    args = parser.parse_args()
    tools = {key: file_digest(getattr(args, key)) for key in ("server", "boogie", "z3", "rustc", "ar")}
    assert tools["server"] == "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
    refs = ["PLAN.md", "research/research-management/registry/stage-3.json", "draft/src/server/native.rs",
            "draft/src/server/main.rs", "draft/src/server/lib.rs", "draft/build/server/tests/mcp_e2e.py"]
    try:
        with patch.dict(os.environ, {"BOOGIE": str(args.boogie), "Z3": str(args.z3), "LC_ALL": "C"}):
            with TemporaryDirectory(prefix="llmlang-consumed-contract-") as work:
                root = Path(work)
                providers, snapshots, authoring = author(args, root)
                pairs = []
                for i in range(3):
                    order = ("fresh", "primed") if i % 2 == 0 else ("primed", "fresh")
                    routes, samples, refusals = {}, {}, {}
                    for role in order:
                        routes[role], samples[role], refusals[role] = observe_route(
                            args, root / f"{i}-{role}", providers, snapshots, role == "primed")
                    assert routes["fresh"]["edited"] == routes["primed"]["edited"]
                    pairs.append({"order": order, "observations": routes, "samples": samples, "refusal": refusals})
                projection = {key: pairs[0][key] for key in ("observations", "refusal")}
                assert all({key: pair[key] for key in projection} == projection for pair in pairs)
                actions, declarations = action_comparison(
                    providers, snapshots, authoring, projection["observations"], tools["rustc"])
    finally:
        shutdown_suite_daemons()
    args.samples.write_text(json.dumps({
        "unit": "ns", "boundary": "elapsed build_package request only",
        "platform": {"system": platform.platform(), "machine": platform.machine(),
                     "allowed_cpus": sorted(os.sched_getaffinity(0))},
        "exact_action_instances": declarations,
        "pairs": [{key: pair[key] for key in ("order", "samples")} for pair in pairs],
    }, sort_keys=True, indent=2) + "\n")
    print(json.dumps({
        "study_id": "RT11-CONSUMED-CONTRACT-NATIVE-ACTION-01", "pin": PIN, "python": platform.python_version(),
        "tools_sha256": tools, "sources_sha256": {name: digest(git_bytes(name)) for name in refs},
        "fixture_sha256": {name: file_digest(HERE / name) for name in ("criteria.json", "check.py", "rustc_trace.py")},
        "pairs": len(pairs), "exact_source_relationship": authoring,
        "native_comparison": projection, "action_comparison": actions,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
