"""Cross-process native candidate replay with independently hashed inputs."""
from contextlib import contextmanager
from hashlib import sha256
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import TestSession, connect_http, scope
from mcp_test_daemon import daemon
from unified_duplicates_e2e import create


def digest(path):
    return sha256(Path(path).read_bytes()).hexdigest()


@contextmanager
def restart(binary, state, store, launcher):
    env = {**os.environ, "RUSTC": str(launcher)}
    with daemon(binary, "--state-dir", state, "--state-store", store, env=env) as (url, token):
        with connect_http(url, token=token) as connected:
            yield TestSession(connected, state)


def check(binary, root, store):
    state = root / store
    state.mkdir(mode=0o700)
    rustc = shutil.which("rustc")
    sysroot = Path(subprocess.check_output([rustc, "--print", "sysroot"], text=True).strip())
    # Use one stable path. A content-only change leaves version output unchanged.
    launcher = root / "compiler"
    original = f'#!/bin/sh\nexec "{rustc}" "$@"\n'
    launcher.write_text(original)
    launcher.chmod(0o700)
    source = root / "provider.c"
    source.write_text("int invoke(int (*fn)(int),int n){return fn(n)+8;}")
    provider = root / "libcandidate_only.so"
    subprocess.run(["cc", "-shared", "-fPIC", source, "-o", provider], check=True)
    request = {"target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": True}
    sig = "unsafe (cb: CFunction<I32,I32>, n: I32) -> I32"
    slot = {"library": "candidate_only", "type": "shared_library_only"}
    target = {"arch": "x86_64", "os": "linux"}
    with restart(binary, state, store, launcher) as client:
        tools = {tool["name"]: tool for tool in client.request("tools/list")["tools"]}
        for key in ["inputSchema", "outputSchema"]:
            assert "native_candidate" in tools["verify_workspace"][key]["properties"]
        ws = create(client, "probe")
        revision = scope(client.call("apply_change_set", {**scope(ws), "idempotency_key": "start",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_import", **slot},
                {"op": "put_function", "id": "provider", "signature": sig, **target,
                 "canonical_body": {"foreign": {**slot, "callingConvention": "C", "symbol": "invoke"}},
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "api", "name": "probe.invoke", "signature": sig,
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "provider"},
                 "expected_implementation": None, **target},
                {"op": "put_export", "interface": {"local": "api"},
                 "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_invoke"}},
            ]}))
        client.install_archives(provider)
        response = client.call("verify_workspace", {**revision, "native_candidate": request})
        candidate = response["native_candidate"]
        assert response["report"]["ok"] and candidate["status"] == "INPUTS_CHECKED"
        assert candidate["foreign_assumptions"] == "ASSUMED"
        inputs = candidate["build_inputs"]
        assert inputs["native_compiler"]["launcher_sha256"] == digest(launcher)
        assert inputs["native_compiler"]["compiler_sha256"] == digest(sysroot / "bin/rustc")
        assert inputs["native_resolutions"][0]["identity"] == digest(provider)
        assert not list((state / "artifacts").glob("*.so"))
    launcher.write_text(original + "# changed bytes\n")
    with restart(binary, state, store, launcher) as client:
        err = client.call("commit_workspace", revision, succeeds=False)
        assert err["code"] == "VerificationFailed" and "candidate inputs changed" in err["message"], err
    launcher.write_text(original)
    with restart(binary, state, store, launcher) as client:
        committed = client.call("commit_workspace", revision)
        assert committed["version_hash"] == inputs["version_hash"]
    replay = {**request, "package_name": "probe", "expected_build_inputs": inputs}
    with restart(binary, state, store, launcher) as client:
        built = client.call("build_package", replay)
        assert built["verification_status"] == "unchecked" and built["build_inputs"] == inputs
        assert digest(built["header"]) == inputs["generated_header_sha256"]
        before = digest(built["artifact"])
        caller = root / "caller.c"
        caller.write_text('static int add(int x){return x+1;} int main(void){return llmlang_c_invoke(add,7)!=16;}')
        subprocess.run(["cc", "-O3", "-include", built["header"], caller, built["artifact"],
                        "-o", root / "caller"], check=True)
        subprocess.run([root / "caller"], check=True)
    launcher.write_text('#!/bin/sh\nif [ "$1" = "--version" ]; then echo "rustc changed"; exit 0; fi\n'
                        + original.splitlines()[1] + "\n")
    with restart(binary, state, store, launcher) as client:
        err = client.call("build_package", replay, succeeds=False)
        assert err["code"] == "MissingDependency", err
        assert digest(built["artifact"]) == before
    print(store, "native candidate and exact cold replay passed")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        for mode in ["file", "sqlite"]:
            check(Path(sys.argv[1]).resolve(), Path(directory), mode)
