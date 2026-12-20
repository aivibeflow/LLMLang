"""Replay the exact required F16 square-root leaf under native-only discovery."""

import argparse
import ast
from collections import Counter
from gzip import compress
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
TESTS = "draft/build/server/tests"
ALLOW = ("sh", "bash", "git", "cc", "gcc", "as", "ld", "ar", "ranlib", "nm", "objcopy", "strip", "readelf", "tee")
EXCLUDE = ("dotnet", "boogie", "java", "why3")
PINS = {
    "server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
    "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
    "strace": "69f88291a4e47f258b8e32b089c919a247509f063ef3d6afe5389939051102b3",
}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def fingerprints(args):
    paths = (f"{TESTS}/f16_sqrt_target.py", f"{TESTS}/fp8_widening_target.py", f"{TESTS}/mcp_e2e.py",
             f"{TESTS}/mcp_test_daemon.py", "draft/build/server/mcp_client.py",
             "draft/src/server/floating_native.rs", "draft/src/server/floating_terms.rs", "draft/src/server/float_verification.rs",
             "draft/src/server/upgrade/f16_sqrt.llm", ".github/workflows/llmlang-server.yml",
             ".github/workflows/ci-required.yml")
    sources = {}
    for name in paths:
        frozen = subprocess.check_output(["git", "-C", args.checkout, "show", f"{PLAN['baseline']}:{name}"])
        assert frozen == (args.checkout / name).read_bytes(), name
        sources[name] = sha(frozen)
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"],
                                        PLAN["baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    matrix = (args.checkout / ".github/workflows/llmlang-server.yml").read_text()
    assert "group: [authoring, numeric, abi, io, scheduling]" in matrix
    assert 'mcp_e2e.py draft/build/server/target/debug/llmlang-server --suite "$MCP_SUITE"' in matrix
    assert "llmlang-server.yml" in (args.checkout / ".github/workflows/ci-required.yml").read_text()
    module = ast.parse((args.checkout / TESTS / "mcp_e2e.py").read_text())
    numeric, = [node for node in module.body if isinstance(node, ast.FunctionDef) and node.name == "exercise_numeric"]
    found = [node.lineno for node in ast.walk(numeric) if isinstance(node, ast.Call)
             and isinstance(node.func, ast.Attribute) and node.func.attr == "scenario"
             and node.args and isinstance(node.args[0], ast.Name) and node.args[0].id == "check_f16_sqrt"]
    assert len(found) == 1
    return sources, found[0]


def report(reply):
    wrap = reply.get("verification", reply)
    actual = wrap.get("report", {}).get("report", {})
    result = {key: actual[key] for key in ("status", "floating_checks", "floating_solver", "primitive_boundaries")
              if key in actual}
    if "failures" in wrap:
        result["failures"] = wrap["failures"]
    return result


def observer(client, published, args, root):
    observations = []
    for level in (0, 3):
        built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                              "optimize": level == 3})
        export = built["exports"]["f16_sqrt.sqrt"]
        artifact = Path(built["artifact"])
        probe = root / "probe.rs"
        probe.write_text(f"""use std::io::{{self, Write}};
fn main() {{
    let mut output = io::BufWriter::new(io::stdout().lock());
    for bits in 0u16..=u16::MAX {{
        let argument = llmlang_native::F16::from_bits(bits);
        let word = llmlang_native::{export}(argument).to_bits();
        output.write_all(&word.to_le_bytes()).unwrap();
    }}
}}
""")
        binary = root / "sqrt-observer"
        subprocess.run([args.rustc, "--edition=2021", "-C", f"opt-level={level}", "--extern",
                        f"llmlang_native={artifact}", probe, "-o", binary], check=True, timeout=40)
        words = subprocess.check_output([binary], timeout=12)
        assert len(words) == 65536 * 2
        archive = f"words-O{level}.bin.gz"
        (args.output / archive).write_bytes(compress(words, mtime=0))
        observations.append({"optimization": level, "outputs": len(words)//2, "output_sha256": sha(words),
                             "output_archive": archive, "artifact_sha256": sha(artifact.read_bytes()),
                             "companion_source_sha256": sha(probe.read_bytes()), "export": export,
                             "build_verification_status": built["verification_status"]})
    return observations


def collect_wires(logs, offsets=None):
    segments = []
    for path in logs.iterdir():
        text = path.read_bytes()[(offsets or {}).get(path, 0):].decode()
        for query in re.findall(r"^\(reset\)\n.*?^\(check-sat\)\n", text, re.M | re.S):
            segments.append(re.sub(r"^\(set-option :timeout [0-9]+\)$",
                                   "(set-option :timeout 15000)", query, flags=re.M))
    ordered = sorted(Counter(segments).items())
    return [{"normalized_wire": wire, "sha256": sha(wire.encode()), "count": count} for wire, count in ordered]


def child(args):
    assert not any(which(name) for name in EXCLUDE)
    assert not any(key in os.environ for key in ("BOOGIE", "DOTNET_ROOT", "JAVA_HOME", "WHY3"))
    sys.path.insert(0, str(args.checkout / TESTS))
    from f16_sqrt_target import check_f16_sqrt
    from mcp_e2e import TestSession, server, shutdown_suite_daemons
    from package_certificates_target import traced_z3

    with TemporaryDirectory(prefix="f16-sqrt-leaf-") as temp:
        root = Path(temp)
        proxy, logs = traced_z3(root)
        calls = []
        good_package = None
        authored_good = None
        original = TestSession.call

        def observe(client, method, params, **options):
            nonlocal good_package, authored_good
            offsets = {path: path.stat().st_size for path in logs.iterdir()}
            reply = original(client, method, params, **options)
            if method == "apply_change_set":
                label = params["idempotency_key"]
                item = {"method": method, "label": label, "error": reply.get("code"), "message": reply.get("message"),
                        "operations": params["operations"], "identities": reply.get("identities")}
                calls.append(item)
                if label == "f16-sqrt":
                    authored_good = reply
            if method in ("verify_workspace", "commit_workspace"):
                runs = []
                for run_id in reply.get("run_ids", []):
                    workspace = f"llmlang://workspace/{params['workspace_id']}/object"
                    from mcp_e2e import read_object
                    run = read_object(client, f"{workspace}/verification_runs/{run_id}")["row"]
                    obligation = read_object(client, f"{workspace}/verification_obligations/{run['obligation_hash']}")["row"]
                    runs.append({"status": run["status"], "obligation": obligation, "certificate": run.get("certificate")})
                phases = [{key: row[key] for key in ("sha256", "count")} for row in collect_wires(logs, offsets)]
                calls.append({"method": method, "error": reply.get("code"),
                              "publication": bool(reply.get("snapshot_id")), "verification": report(reply),
                              "wires": phases, "runs": sorted(runs, key=lambda row: row["obligation"]["kind"])})
                if method == "commit_workspace" and reply.get("snapshot_id"):
                    good_package = reply
            return reply

        try:
            with patch.dict(os.environ, Z3=str(proxy)):
                with server(args.server, root / "server", timeout=240) as client:
                    with patch.object(TestSession, "call", observe):
                        check_f16_sqrt(client)
                    assert good_package and authored_good
                    graph = client.call("inspect_spg", {"snapshot_id": good_package["snapshot_id"]})["tables"]
                    subject = graph["functions"][authored_good["identities"]["sqrt"]]
                    wanted = (args.checkout / "draft/src/server/upgrade/f16_sqrt.llm").read_text().strip()
                    assert subject["canonicalBody"] == wanted
                    native = observer(client, good_package, args, root)
            print(json.dumps({"calls": calls, "subject": subject, "snapshot": good_package["snapshot_id"],
                              "native": native, "wires": collect_wires(logs)}, indent=2, sort_keys=True))
        finally:
            shutdown_suite_daemons()


def parent(args):
    assert {key: sha(getattr(args, key).read_bytes()) for key in PINS} == PINS
    sources, line = fingerprints(args)
    with TemporaryDirectory(prefix="f16-sqrt-allowlist-") as temp:
        root = Path(temp)
        allowed = root / "path"
        allowed.mkdir()
        for name in ALLOW:
            path = which(name)
            assert path, name
            (allowed / name).symlink_to(path)
        trace = root / "exec.txt"
        command = [args.strace, "-f", "-qq", "-s", "200", "-e", "trace=execve", "-o", trace,
                   sys.executable, "-B", Path(__file__).resolve(), "--child"]
        for key in ("checkout", "server", "z3", "rustc", "strace", "output"):
            command.extend([getattr(args, key)])
        library = args.z3.parents[2] / "usr/lib/x86_64-linux-gnu"
        if not library.is_dir():
            library = args.z3.parents[1] / "lib/x86_64-linux-gnu"
        assert library.is_dir(), library
        env = {"PATH": str(allowed), "LC_ALL": "C", "Z3": str(args.z3), "RUSTC": str(args.rustc),
               "LD_LIBRARY_PATH": str(library), "PYTHONHASHSEED": os.environ.get("PYTHONHASHSEED", "37")}
        proc = subprocess.run(command, cwd=args.checkout, env=env, text=True, capture_output=True, timeout=700)
        assert proc.returncode == 0, proc.stderr
        data = json.loads(proc.stdout)
        candidates = re.findall(r'execve\("([^"]+)"', trace.read_text())
        names = {Path(path).name for path in candidates}
        assert not names.intersection(EXCLUDE) and args.server.name in names and args.z3.name in names
        roles = sorted(names)
    print(json.dumps({"baseline": PLAN["baseline"], "pins": PINS, "source_hashes": sources, "selector_line": line,
                      "absent": EXCLUDE, "native_path": ALLOW, "exec_attempt_basenames": roles, "observed": data,
                      "protocol_sha256": sha((HERE / "protocol.json").read_bytes()),
                      "runner_sha256": sha(Path(__file__).read_bytes())}, indent=2, sort_keys=True))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--child", action="store_true")
    for name in ("checkout", "server", "z3", "rustc", "strace", "output"):
        p.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    args = p.parse_args()
    if args.child:
        child(args)
    else:
        parent(args)


if __name__ == "__main__":
    main()
