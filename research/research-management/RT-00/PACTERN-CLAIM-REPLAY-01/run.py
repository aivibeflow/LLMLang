#!/usr/bin/env python3
"""Replay Pactern's pinned fixed-postcondition example and record source anchors."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

PACTERN = "29f020f4a3929d2245caa962d94de001b06313ac"
LLMLANG = "3030a53f7cd86107e3a18ad0d0c2389dc8677c92"
FILES = ("docs/candidate.md", "docs/semantic.md", "Cargo.lock",
         "crates/pactern/src/acceptance.rs", "crates/pactern/src/workspace.rs",
         "crates/pactern-cli/src/project_commands.rs")


def output(*cmd):
    return subprocess.check_output(cmd, text=True).strip()


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def invoke(executable, command, fixture, source_files, env):
    result = subprocess.run([executable, "--json", command, *source_files],
                            cwd=fixture, env=env, text=True, capture_output=True, timeout=30)
    return {"status": result.returncode, "report": json.loads(result.stdout), "stderr": result.stderr}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--pactern", type=Path, required=True)
    parser.add_argument("--z3", type=Path, required=True)
    args = parser.parse_args()
    root = args.source.resolve(strict=True)
    assert output("git", "-C", root, "rev-parse", "HEAD") == PACTERN
    assert not output("git", "-C", root, "status", "--short", "--untracked-files=no")
    z3 = args.z3.resolve(strict=True)
    z3_version = output(z3, "--version")
    assert z3_version.startswith("Z3 version 5.3.1 ")
    env = {**os.environ, "PATH": f"{z3.parent}{os.pathsep}{os.environ['PATH']}"}
    code, pact = re.findall(r"(?ms)^```pactern\n(.+?)^```$", (root / "docs/candidate.md").read_text())
    assert code.count("return 42;") == 1 and "ensures result == 42;" in pact
    source_files = ("src/main.ptn", "contracts/main.pact.ptn")
    checks = {}
    with TemporaryDirectory(prefix="rt00-pactern-") as directory:
        fixture = Path(directory)
        for relative, content in zip(source_files, (code, pact)):
            path = fixture / relative
            path.parent.mkdir()
            path.write_text(content)
        for expected in (42, 41):
            body = code.replace("return 42;", f"return {expected};")
            (fixture / source_files[0]).write_text(body)
            frontend = invoke(args.pactern.resolve(), "check", fixture, source_files, env)
            proof = invoke(args.pactern.resolve(), "verify", fixture, source_files, env)
            assert frontend["status"] == 0
            assert proof["status"] == int(expected != 42)
            assert proof["report"]["passed"] == (expected == 42)
            claim, = proof["report"]["proofs"]
            assert claim["postcondition"]["status"] == ("proved" if expected == 42 else "refuted")
            checks[str(expected)] = {"body_sha256": sha256(body.encode()).hexdigest(),
                                     "frontend": frontend, "verification": proof}
        (fixture / source_files[0]).write_text(code)
        unavailable = invoke(args.pactern.resolve(), "verify", fixture, source_files,
                             {**env, "PATH": str(fixture)})
        assert unavailable["status"] == 1
        assert unavailable["report"]["passed"] is False
        assert unavailable["report"]["proofs"][0]["postcondition"]["status"] == "unknown"
    assert checks["42"]["verification"]["report"]["source_revision"] != (
        checks["41"]["verification"]["report"]["source_revision"]
    )
    print(json.dumps({
        "source_baselines": {"pactern": PACTERN, "llmlang": LLMLANG},
        "environment": {"platform": platform.platform(), "python": platform.python_version(),
                        "pactern": output(args.pactern.resolve(), "--version"),
                        "pactern_sha256": digest(args.pactern), "z3": z3_version,
                        "z3_sha256": digest(z3)},
        "pactern_sources": {path: digest(root / path) for path in FILES},
        "llmlang_sources": {path: output("git", "rev-parse", f"{LLMLANG}:{path}") for path in (
            "draft/src/server/lib.rs", "draft/build/server/tests/verification_reuse_target.py",
            "draft/build/server/tests/mcp_e2e.py",
        )},
        "contract": pact, "cases": checks, "solver_unavailable_control": unavailable,
    }, indent=2))


if __name__ == "__main__":
    main()
