"""Compare current scalar admission with detached proof replay under limited tool discovery."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = HERE.parent / "SCALAR-BACKEND-CORRESPONDENCE-01"
VIR = HERE.parent / "NATIVE-VIR-SPG-01"
INDEPENDENT = HERE.parent / "NATIVE-VCG-INDEPENDENT-01"
PAIRED = HERE.parent / "NATIVE-VCG-PAIRED-01"
PIN = "a159fc52825aa0e44b9f029c6c4f2cb1af702b02"
LEGACY = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
UNAVAILABLE = ("boogie", "dotnet", "java", "why3")


def digest(path):
    """Identify a binary or retained artifact by exact SHA-256."""
    return sha256(path.read_bytes()).hexdigest()


def clean_workspace(client, fixture, name, case, available, conforming):
    """Keep production proof and publication dispositions distinct from research proofs."""
    body, domain, ensures = case
    changed, content = fixture["apply"](client, f"rt33_clean_{name}", body, domain, ensures)
    scope = fixture["scope"](changed)
    response = client.call("verify_workspace", scope)
    report = response["report"]["report"]
    status = "ERROR" if not available else "VERIFIED" if conforming else "REJECTED"
    assert report["status"] == status
    if not available:
        assert "Boogie was not found through the BOOGIE environment variable or as boogie on PATH" in report["diagnostic"]
        assert not response["failures"]
    admitted = available and conforming
    published = client.call("commit_workspace", scope, succeeds=admitted)
    if admitted:
        bindings = json.loads((Path(published["package_path"]) / "bindings.json").read_bytes())
        assert any(row["interfaceHash"] == changed["identities"]["api"]
                   and row["implHash"] == changed["identities"]["f"] for row in bindings)
    else:
        assert published["code"] == "VerificationFailed"
        assert published["verification"]["report"]["report"]["status"] == status
        assert not (client.state_dir / "packages" / f"rt33_clean_{name}").exists()
    return {"status": status, "published": admitted,
            "confirmed_failure_kinds": sorted({item["kind"] for item in response["failures"]}),
            "diagnostic": report.get("diagnostic"), "source_content": content,
            "identities": changed["identities"], "boogie_sha256": report["boogie_source_sha256"]}


def compare_profiles(args, environment, scratch):
    """Run the same subjects in two fresh daemons, varying only the legacy route."""
    fixture = runpy.run_path(str(BASE / "run.py"))
    vir = runpy.run_path(str(VIR / "check.py"))
    paired = runpy.run_path(str(PAIRED / "check.py"))
    corpus = vir["corpus"](fixture)
    matrix = {f"{name}_reference": (case, True) for name, case in corpus.items()}
    matrix.update({f"{name}_fault": ((body, *corpus[name][1:]), False)
                   for name, (body, _) in paired["FAULTS"].items()})
    outcomes = {}
    for profile, available in (("discovery_limited", False), ("explicit_legacy", True)):
        overrides = {"BOOGIE": str(args.boogie), "DOTNET_ROOT": str(args.dotnet)} if available else {}
        with patch.dict(os.environ, environment | overrides, clear=True):
            assert all(shutil.which(name) is None for name in UNAVAILABLE)
            try:
                with fixture["server"](args.server, scratch / profile) as client:
                    outcomes[profile] = {name: clean_workspace(client, fixture, name, case, available, conforming)
                                         for name, (case, conforming) in matrix.items()}
            finally:
                fixture["shutdown_suite_daemons"]()
    for name in matrix:
        first = outcomes["discovery_limited"][name]
        second = outcomes["explicit_legacy"][name]
        assert all(first[key] == second[key] for key in ("identities", "source_content", "boogie_sha256"))
        assert second["confirmed_failure_kinds"] == ([] if matrix[name][1] else ["body-postcondition"])
    return outcomes


def independent_replay(args, environment):
    """Check the exact existing independent receipt while managed tools are outside PATH."""
    process = subprocess.run([sys.executable, "-B", str(INDEPENDENT / "check.py"), str(args.lean)],
                             cwd=ROOT, env=environment, capture_output=True, timeout=90, check=True)
    expected = (INDEPENDENT / "evidence.json").read_bytes()
    assert not process.stderr and process.stdout == expected
    receipt = json.loads(expected)
    return {"receipt_sha256": sha256(expected).hexdigest(), "queries": receipt["bound_queries"],
            "theorems": len(receipt["kernel_axioms"]), "refusal_controls": len(receipt["refusal_controls"])}


def workflow_pins():
    """Verify where required CI still configures and invokes the legacy route."""
    result = {}
    for filename, fragments in {
        "ci-required.yml": ["uses: ./.github/workflows/llmlang-server.yml"],
        "llmlang-server.yml": ["uses: actions/setup-dotnet@v4", "dotnet tool install Boogie --version 3.5.5",
                              "mcp_e2e.py draft/build/server/target/debug/llmlang-server --suite"],
    }.items():
        path = ROOT / ".github/workflows" / filename
        content = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
        assert content == path.read_bytes()
        for expected in fragments:
            assert expected.encode() in content
        result[filename] = {"sha256": sha256(content).hexdigest(), "required_steps": fragments}
    return result


def main():
    """Replay restricted discovery and legacy control paths on pinned binaries."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "dotnet", "z3", "z3_libraries", "lean", "git"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    previous = json.loads((PAIRED / "evidence.json").read_bytes())
    artifacts = {key: digest(getattr(args, key)) for key in ("server", "boogie", "z3", "lean", "git")}
    for tool in ("server", "boogie", "z3"):
        assert artifacts[tool] == previous["tools_sha256"][tool]
    artifacts["dotnet"] = digest(args.dotnet / "dotnet")
    with TemporaryDirectory(prefix="llmlang-clean-vcg-") as temporary:
        scratch = Path(temporary)
        visible = scratch / "bin"
        visible.mkdir()
        (visible / "git").symlink_to(args.git)
        env = {"PATH": str(visible), "LANG": "C", "LC_ALL": "C", "TZ": "UTC",
               "Z3": str(args.z3), "LD_LIBRARY_PATH": str(args.z3_libraries),
               "PYTHONHASHSEED": os.environ.get("PYTHONHASHSEED", "37")}
        assert all(shutil.which(name, path=env["PATH"]) is None for name in UNAVAILABLE)
        outcomes = compare_profiles(args, env, scratch)
        independent = independent_replay(args, env)
    print(json.dumps({"source_revision": PIN, "legacy_server_source": LEGACY, "python": platform.python_version(),
                      "tools_sha256": artifacts, "path_programs": ["git"], "unavailable_on_path": UNAVAILABLE,
                      "workflows": workflow_pins(), "production": outcomes, "independent": independent},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
