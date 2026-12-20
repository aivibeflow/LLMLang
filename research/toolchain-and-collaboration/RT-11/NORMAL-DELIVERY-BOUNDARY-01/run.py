"""Observe ordinary package admission versus native retained delivery."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import re
from shutil import copyfile, copytree
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch
from urllib.error import HTTPError
from urllib.request import Request, urlopen

BASE = "0bbb18f085bb698f70aa097c48a192b5d7f0ee54"
RT11 = Path("research/toolchain-and-collaboration/RT-11")
PREVIOUS = RT11 / "CONSUMED-CONTRACT-SHARED-LIBRARY-01"
ROLES = ("artifact", "header")


def load(checkout):
    """Check current executable tool and registry source against the named tree."""
    paths = [PREVIOUS / name for name in ("run.py", "trace_rustc.py", "evidence.json")]
    paths.extend(RT11 / name for name in ("CONSUMED-CONTRACT-NATIVE-ACTION-01/check.py",
                 "CONSUMED-CONTRACT-NATIVE-ACTION-01/evidence.json", "ACTION-BAZEL-CONSUMER-01/summary.json"))
    paths.extend(Path(name) for name in ("draft/src/server/lib.rs", "draft/src/server/native.rs",
                 "draft/src/server/main.rs", "draft/src/library/language_version.rs", "draft/build/server/Cargo.lock",
                 ".github/workflows/package-index.yml"))
    pins = {}
    for path in paths:
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
        assert raw == (checkout / path).read_bytes()
        pins[str(path)] = sha256(raw).hexdigest()
    spec = importlib.util.spec_from_file_location("shared_c", checkout / PREVIOUS / "run.py")
    old = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(old)
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", old.BUILD, BASE, "--",
                                       "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    return old, pins


def encode(names):
    """Preserve the current registry's declared length-prefixed domain."""
    return sha256(b"LLMLANG\0language-component-registry\0" +
                  b"".join(len(name.encode()).to_bytes(4, "big") + name.encode() for name in names)).hexdigest()


def identity(paths, old):
    return {key: old.exact_identity(paths[key]) for key in ROLES}


def unauthenticated(address, request):
    """Submit the ordinary request to the test-owned daemon without a bearer."""
    msg = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
           "params": {"name": "build_package", "arguments": request}}
    try:
        with urlopen(Request(address, data=json.dumps(msg).encode(), headers={"Content-Type": "application/json"}), timeout=10):
            raise AssertionError("expected ordinary authentication refusal")
    except HTTPError as error:
        assert error.code == 401
        return error.code


def one(args, scratch, old):
    """Compare scoped refusal, normal recompilation, and exact fresh bytes."""
    fixture = old.load_fixture()
    wrapper = scratch / "rustc"
    trace = args.checkout / PREVIOUS / "trace_rustc.py"
    disabled, denied, log = (scratch / name for name in ("disabled", "denied", "compiler.jsonl"))
    wrapper.write_text("#!/bin/sh\nif [ -e " + shlex.quote(str(disabled))
                       + " ]; then printf 'blocked\\n' >> " + shlex.quote(str(denied))
                       + "; echo 'research fixture compiler is disabled' >&2; exit 22; fi\nexec "
                       + shlex.join([sys.executable, "-B", str(trace)]) + ' "$@"\n')
    wrapper.chmod(0o700)
    env = {"BOOGIE": str(args.boogie), "Z3": str(args.z3), "RUSTC": str(wrapper),
           "LLMLANG_SHARED_REAL_RUSTC": str(args.rustc), "LLMLANG_SHARED_COMPILER_JOURNAL": str(log)}

    def build(client, req):
        before = len(old.recorded(log))
        answer = client.call("build_package", req)
        assert answer["verification_status"] == "unchecked" and answer["snapshot_id"] == req["snapshot_id"]
        files = {key: Path(answer[key]) for key in ROLES}
        checked = old.returned_value(files["artifact"])
        assert old.SYMBOL in files["header"].read_text()
        calls = old.recorded(log)[before:]
        assert len(calls) == 1
        return files, {"identity": identity(files, old), "native": checked, "compiler": calls[0]}

    def reject(client, req, expected):
        reply = client.call("build_package", req, succeeds=False)
        assert reply["code"] == expected and "artifact" not in reply and "header" not in reply, reply
        return reply["code"]

    try:
        with patch.dict(os.environ, env):
            providers, snapshots, _ = fixture.author(args, scratch)
            edited = snapshots[1]
            request = {"snapshot_id": edited["snapshot_id"], "target": "linux-x86_64", "artifact_kind": "c_shared",
                       "runtime_profile": "auto", "optimize": True}
            with fixture.server(args.server, scratch / "clean") as client:
                fixture.import_exact(client, providers["2"][0])
                fixture.import_exact(client, edited)
                clean, opt = build(client, request)
                alternate, unopt = build(client, request | {"optimize": False})
            assert opt["identity"]["artifact"] != unopt["identity"]["artifact"]
            state = scratch / "retained"
            with fixture.server(args.server, state) as client:
                tools = client.request("tools/list")["tools"]
                names = sorted(tool["name"] for tool in tools)
                build_definition, = [tool for tool in tools if tool["name"] == "build_package"]
                fields = sorted(build_definition["inputSchema"]["properties"])
                assert build_definition["inputSchema"]["additionalProperties"] is False
                assert "remote_action_result" not in fields
                fixture.import_exact(client, providers["2"][0])
                manifest = json.loads((Path(edited["package_path"]) / "manifest.json").read_bytes())
                source = (args.checkout / "draft/src/library/language_version.rs").read_text()
                components = re.findall(r'"([^"]+)"', source.split("const COMPONENTS:", 1)[1].split("];", 1)[0])
                assert encode(components) == manifest["language_component_registry_digest"]
                registry = {}
                initial = client.call("inspect_spg", {})["packages"]
                for label, coordinates in (("reorder", [components[1], components[0], *components[2:]]),
                                           ("append", [*components, "experimental_layout"])):
                    root = scratch / label
                    copytree(edited["package_path"], root)
                    candidate = encode(coordinates)
                    (root / "manifest.json").write_text(json.dumps(manifest | {"language_component_registry_digest": candidate}))
                    reply = client.call("import_package", {"path": str(root)}, succeeds=False)
                    assert reply["code"] == "ValidationFailed" and "unknown language component registry digest" in reply["message"]
                    assert client.call("inspect_spg", {})["packages"] == initial
                    registry[label] = {"code": reply["code"], "registry_digest": candidate}
                fixture.import_exact(client, edited)
                incumbent = {key: state / "artifacts" / clean[key].name for key in ROLES}
                for key in ROLES:
                    copyfile(alternate[key], incumbent[key])
                before_calls = len(old.recorded(log))
                from mcp_client import read_endpoint
                status = unauthenticated(read_endpoint(state)["url"], request)
                field = reject(client, request | {"remote_action_result": {
                    "artifact_sha256": opt["identity"]["artifact"]["sha256"],
                    "header_sha256": opt["identity"]["header"]["sha256"]}}, "InvalidArguments")
                assert len(old.recorded(log)) == before_calls and identity(incumbent, old) == unopt["identity"]
                disabled.touch()
                refused_bad = reject(client, request, "BuildFailed")
                assert identity(incumbent, old) == unopt["identity"] and len(old.recorded(log)) == before_calls
                disabled.unlink()
                paths, rebuilt = build(client, request)
                assert paths == incumbent and rebuilt == opt
                disabled.touch()
                refused_exact = reject(client, request, "BuildFailed")
                assert identity(incumbent, old) == opt["identity"]
                disabled.unlink()
                retained = {key: path.stat().st_ino for key, path in incumbent.items()}
                _, repeated = build(client, request)
                assert repeated == opt and all(incumbent[key].stat().st_ino != retained[key] for key in ROLES)
                assert denied.read_text().splitlines() == ["blocked", "blocked"]
        return {"tools": names, "build_input_fields": fields, "registry": registry, "manifest_current": encode(components),
                "optimized": opt, "unoptimized": unopt, "normal_rebuilt": rebuilt, "normal_repeated": repeated,
                "auth_http_status": status, "offer_code": field, "different_incumbent_code": refused_bad,
                "exact_incumbent_code": refused_exact, "deliberately_blocked_compiler_invocations": 2,
                "exact_incumbent_replaced": True}
    finally:
        fixture.shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    for name in ("server", "boogie", "z3", "rustc"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    args = parser.parse_args()
    for key, value in vars(args).items():
        setattr(args, key, value.resolve())
    old, pins = load(args.checkout)
    expected = json.loads((args.checkout / RT11 / "CONSUMED-CONTRACT-NATIVE-ACTION-01/evidence.json").read_bytes())
    tools = {key: sha256(getattr(args, key).read_bytes()).hexdigest() for key in ("server", "boogie", "z3", "rustc")}
    assert tools == {key: expected["tools_sha256"][key] for key in tools}
    with TemporaryDirectory(prefix="rt11-normal-delivery-") as scratch:
        result = one(args, Path(scratch), old)
    print(json.dumps({"baseline": BASE, "pins": pins, "tool_sha256": tools, "result": result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
