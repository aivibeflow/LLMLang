"""Exercise the exact stock build_package selector with a benign mutation journal."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE / "bodies.json").read_bytes())
PACKAGE = PROTOCOL["package"]
POSITIVE = ("make", "direct", "aliased")
VARIANTS = ("positive", "invalid_shared", "invalid_overlap")
TIMEOUT = PROTOCOL["budgets"]["request_timeout_seconds"]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))

from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def command(argv, timeout=60):
    return subprocess.run(argv, check=True, capture_output=True, timeout=timeout).stdout


def value_id(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def quote_git(*argv):
    return command(["git", "-C", str(ROOT), *argv]).decode().strip()


def validate_pins():
    baseline = PROTOCOL["baseline"]
    for name, oid in PROTOCOL["pins"].items():
        assert quote_git("rev-parse", f"{baseline}:{name}") == oid, name
        report = "research/compiler-and-translation/RT-13/RT-13-TARGET-SUPPORT-EVIDENCE-MATRIX-2026-11-25.md"
        if name == report:
            archived = command(["git", "-C", str(ROOT), "show", f"{baseline}:{name}"])
            current = (ROOT / name).read_bytes()
            assert current == archived or current.startswith(
                archived + b"\n## Stock alias and ordered-effect portability slice\n"
            ), name
        else:
            assert not quote_git("diff", "--name-only", baseline, "--", name), name


def invoke(client, name, request):
    response = client.client.call_tool(name, request)
    if "structuredContent" in response:
        payload = response["structuredContent"]
    else:
        payload = json.loads(response["content"][0]["text"])
    return not response.get("isError", False), payload


def diagnostic(payload, scratch):
    message = payload.get("message", str(payload)).replace(str(scratch), "<scratch>")
    message = re.sub(r"\.tmp[A-Za-z0-9]+/package\.rs", "<emission>/package.rs", message)
    return {"code": payload.get("code", "unknown"), "message": message}


def author(client, variant, scratch):
    name = "aliased" if variant == "positive" else variant
    selected = {"make": "make", "direct": "direct", "aliased": name}
    operation = [
        {"op": "set_version", "version": variant, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_structure", "id": "frame", "name": f"{PACKAGE}.Frame",
         "parents": [], "copy_policy": "forbidden",
         "fields": [{"name": field, "type": "I64"} for field in ("cell", "first", "middle", "last")]},
        {"op": "bind_structure", "name": f"{PACKAGE}.Frame", "structure": local("frame"),
         "expected_structure": None},
    ]
    for public, body in selected.items():
        operation.extend([
            {"op": "put_function", "id": public, "signature": BODIES[body]["signature"],
             "canonical_body": BODIES[body]["canonicalBody"], "provided_contract": local("plain")},
            {"op": "put_interface", "id": f"{public}_api", "name": public, "public_contract": local("plain")},
            {"op": "bind", "interface": local(f"{public}_api"), "implementation": local(public),
             "expected_implementation": None},
        ])
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": PROTOCOL["edition"]})
    ok, edited = invoke(client, "apply_change_set", apply_request(workspace["workspace_id"], 0, variant, operation))
    if not ok:
        return {"stage": "author", **diagnostic(edited, scratch)}
    names = {function: edited["identities"][function] for function in POSITIVE}
    assert len(set(names.values())) == 3
    verified, verification = invoke(client, "verify_workspace", scope(edited))
    ok, published = invoke(client, "commit_workspace", scope(edited))
    report = verification.get("report", {})
    state = report.get("report", {}).get("status", "unavailable")
    prefixed = {"implementations": names, "verify_rpc_ok": verified, "verification_status": state,
                "verification_ok": report.get("ok")}
    if not ok:
        prefixed.update(stage="publication", **diagnostic(published, scratch))
        prefixed["failure_kinds"] = [
            row.get("kind", "unknown") for row in published.get("verification", {}).get("failures", [])
        ]
        return prefixed
    path = Path(published["package_path"])
    records = json.loads((path / "functions.json").read_bytes())
    stored = {k: next(record["canonicalBody"] for record in records if record["implHash"] == oid)
              for k, oid in names.items()}
    record_implementation = edited["identities"]["frame"]
    intended = {public: BODIES[source]["canonicalBody"] for public, source in selected.items()}
    intended["make"] = intended["make"].replace(
        "record::rt13_alias_portability::Frame", f"Record_{record_implementation}"
    )
    # No literals contain whitespace. Preserve the exact lexical token sequence,
    # including compound punctuation, across the server's body printer.
    token = re.compile(r"::|!=|==|[A-Za-z0-9_]+|[^\s]")
    assert {key: token.findall(value) for key, value in stored.items()} == {
        key: token.findall(value) for key, value in intended.items()
    }, (stored, intended)
    metadata = json.loads((path / "package.json").read_bytes())
    assert metadata["snapshot_id"] == published["snapshot_id"]
    return {**prefixed, "stage": "published", "snapshot": published["snapshot_id"],
            "version": published["version"], "source_roles": selected, "stored_bodies": stored,
            "record_implementation": record_implementation}, path


def object_type(binary):
    if binary.startswith(b"\x7fELF"):
        assert binary[4:6] == b"\x02\x01"
        assert int.from_bytes(binary[18:20], "little") == 62
        return "ELF64-X86_64"
    if binary.startswith(b"\xcf\xfa\xed\xfe"):
        assert int.from_bytes(binary[4:8], "little") == 0x100000C
        return "Mach-O64-ARM64"
    raise ValueError("unrecognized target object header")


def archive_metadata(artifact):
    members = command(["ar", "t", str(artifact)]).decode().splitlines()
    objects = []
    for name in members:
        if name.endswith(".o"):
            data = command(["ar", "p", str(artifact), name])
            objects.append({"name": name, "bytes": len(data), "header": data[:20].hex(), "type": object_type(data)})
    assert objects, artifact
    assert "lib.rmeta" in members
    return {"bytes": artifact.stat().st_size, "sha256": value_id(artifact), "objects": objects,
            "members": members}


def observe(artifact, exports, scratch, rustc):
    scratch.mkdir()
    probe = scratch / "observer.rs"
    executable = scratch / "observer"
    text = (HERE / "probe.rs").read_text()
    for name in POSITIVE:
        symbol = exports[f"{PACKAGE}.{name}"]
        assert re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", symbol), symbol
        text = text.replace(f"__{name.upper()}__", symbol)
    probe.write_text(text)
    command([str(rustc), "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
             str(probe), "--extern", f"llmlang_native={artifact}", "-o", str(executable)])
    output = command([str(executable)], timeout=20).decode().splitlines()
    rows = []
    for line in output:
        route, *values = line.split()
        numbers = list(map(int, values))
        assert len(numbers) == 8
        rows.append({"route": route, "input": numbers[:3], "observations": numbers[3:]})
    return {"consumer_sha256": value_id(executable), "consumer_source_sha256": value_id(probe),
            "consumer_bytes": executable.stat().st_size, "rows": rows}


def lanes(args, authoring, packages, scratch):
    results = []
    for profile in PROTOCOL["matrix"]:
        target = profile["target"]
        for optimization in profile["optimizations"]:
            options = {"target": target, "optimize": bool(optimization), "artifact_kind": "native"}
            label = f"{target}-O{optimization}"
            state = scratch / label
            with server(args.server, state, timeout=TIMEOUT) as client:
                for variant in VARIANTS:
                    row = {"target": target, "optimization": optimization, "variant": variant,
                           "stock_request": options.copy(), "route": profile["expected"]}
                    results.append(row)
                    if variant not in packages:
                        row.update(stage=authoring[variant]["stage"], status="source-refused")
                        continue
                    if variant != "positive" and profile["expected"] == "unsupported-target":
                        row.update(stage="selector", status="selector-control-uses-positive")
                        continue
                    imported = client.call("import_package", {"path": str(packages[variant])})
                    snapshot = imported["snapshot_id"]
                    assert snapshot == authoring[variant]["snapshot"]
                    assert imported["verification_status"] == "unchecked"
                    row["stock_request"]["snapshot_id"] = snapshot
                    ok, built = invoke(client, "build_package", row["stock_request"])
                    if not ok:
                        row.update(stage="build", status="build-refused", **diagnostic(built, scratch))
                        continue
                    assert built["snapshot_id"] == snapshot and built["verification_status"] == "unchecked"
                    artifact = Path(built["artifact"])
                    row.update(stage="artifact", status="emit-only", artifact=archive_metadata(artifact),
                               exports=built["exports"], verification_status=built["verification_status"])
                    if variant != "positive":
                        row["status"] = "invalid-source-emitted"
                        continue
                    if target == "linux-x86_64" and platform.system() == "Linux" and platform.machine() == "x86_64":
                        row.update(stage="consumer", status="native-executed",
                                   **observe(artifact, built["exports"], state / "probe", args.rustc))
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--rustc", type=Path, required=True)
    args = parser.parse_args()
    args.server = args.server.resolve(strict=True)
    args.rustc = args.rustc.absolute()
    os.environ["RUSTC"] = str(args.rustc)
    validate_pins()
    compiler = command([str(args.rustc), "-vV"]).decode().splitlines()
    target_libs = {}
    for profile in PROTOCOL["matrix"]:
        if "rust_target" in profile:
            triple = profile["rust_target"]
            libdir = Path(command([str(args.rustc), "--print", "target-libdir", "--target", triple])
                          .decode().strip())
            core = sorted(libdir.glob("libcore-*.rlib"))
            target_libs[triple] = [{"name": lib.name, "sha256": value_id(lib)} for lib in core]
    with TemporaryDirectory(prefix="rt13-stock-alias-") as directory:
        scratch = Path(directory)
        authoring, packages = {}, {}
        try:
            for variant in VARIANTS:
                with server(args.server, scratch / f"author-{variant}", timeout=TIMEOUT) as client:
                    result = author(client, variant, scratch)
                    if isinstance(result, tuple):
                        authoring[variant], packages[variant] = result
                    else:
                        authoring[variant] = result
            rows = lanes(args, authoring, packages, scratch)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "experiment": PROTOCOL["id"], "baseline": PROTOCOL["baseline"],
        "host": [platform.system(), platform.machine()], "server_sha256": value_id(args.server),
        "rustc": compiler, "rust_target_libcores": target_libs,
        "authoring": authoring, "matrix": rows,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
