"""Replay pinned X64 target and proof-environment selection without an Isabelle build."""

import argparse
import ast
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
TARGETS = ("ASpec", "ExecSpec", "Refine", "CRefine")
VARS = ("L4V_ARCH", "L4V_ARCH_IS_ARM", "QUICK_AND_DIRTY", "AINVS_QUICK_AND_DIRTY",
        "REFINE_QUICK_AND_DIRTY", "CREFINE_QUICK_AND_DIRTY", "SKIP_REFINE_PROOFS",
        "SKIP_AINVS_PROOFS", "SKIP_DUPLICATED_PROOFS", "SORRY_MODIFIES_PROOFS", "SORRY_BITFIELD_PROOFS")
SCOPED_SESSIONS = {"AInvs", "Refine", "CRefine", "CBaseRefine", "CSpec", "CKernel"}
EXPECTED_GROUPS = {
    "AINVS_QUICK_AND_DIRTY": ["AInvs:AInvsToplevel_AI"],
    "REFINE_QUICK_AND_DIRTY": ["Refine:RefineToplevel_R"],
    "CREFINE_QUICK_AND_DIRTY": ["CRefine:Refine_C"],
    "SKIP_REFINE_PROOFS": ["Refine:RefineToplevel_R"],
    "SKIP_AINVS_PROOFS": ["AInvs:AInvsToplevel_AI"],
    "SKIP_DUPLICATED_PROOFS": ["CBaseRefine:L4VerifiedLinks", "CBaseRefine:Include_C"],
    "SORRY_MODIFIES_PROOFS": ["CSpec:Substitute", "CKernel:Kernel_C"],
    "SORRY_BITFIELD_PROOFS": ["CSpec:KernelInc_C"],
}


def staged_inputs(cache, work):
    """Fetch only small declared files and independently check the expected Git blobs."""
    jobs = [(repository, data["revision"], name, digest)
            for repository in ("l4v", "seL4", "isabelle")
            for data in [PROTOCOL[repository]] for name, digest in data["blobs"].items()]

    def materialize(job):
        repository, revision, name, expected = job
        cached = cache / repository / name
        if not cached.is_file():
            url = f"https://raw.githubusercontent.com/seL4/{repository}/{revision}/{name}"
            with urlopen(url, timeout=20) as response:
                data = response.read(1048577)
            assert len(data) <= 1048576
        else:
            data = cached.read_bytes()
        observed = sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
        assert observed == expected, (repository, name, expected, observed)
        if not cached.is_file():
            cached.parent.mkdir(parents=True, exist_ok=True)
            cached.write_bytes(data)
        path = work / repository / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        if name in ("run_tests", "misc/regression/run_tests.py"):
            path.chmod(0o700)
        return f"{repository}/{name}", {"bytes": len(data), "git_blob": observed, "sha256": sha256(data).hexdigest()}

    with ThreadPoolExecutor(max_workers=4) as pool:
        return dict(pool.map(materialize, jobs))


def source_conditions(work):
    """Read eligible proof-affecting theory groups and check Isabelle condition semantics."""
    isa = work / "isabelle"
    scala = (isa / "src/Pure/Build/sessions.scala").read_text()
    ml = (isa / "src/Pure/Build/build.ML").read_text()
    lib = (isa / "src/Pure/library.ML").read_text()
    opts = (isa / "etc/options").read_text()
    assert 'Isabelle_System.getenv(a).nonEmpty' in scala and '(session_options ++ opts,' in scala
    assert 'filter_out (can getenv_strict) condition' in ml and 'if null conds then' in ml
    assert '(case getenv x of\n    "" => error' in lib
    defaults = {}
    for flag in ("quick_and_dirty", "skip_proofs"):
        found = re.search(rf"(?m)^(?:public )?option {flag}\s*:\s*bool\s*=\s*(\w+)", opts)
        assert found and found[1] == "false"
        defaults[flag] = found[1]
    groups = {}
    for area in ("spec", "proof"):
        raw = (work / "l4v" / area / "ROOT").read_text()
        # The measured ROOT syntax uses ordinary nested Isabelle comments.
        active = re.sub(r"\(\*(?:(?!\(\*|\*\)).)*\*\)", "", raw, flags=re.S)
        while "(*" in active:
            removed = re.sub(r"\(\*(?:(?!\(\*|\*\)).)*\*\)", "", active, flags=re.S)
            assert removed != active, area
            active = removed
        sessions = re.split(r"(?m)^session (\w+)\b", active)
        for session, body in zip(sessions[1::2], sessions[2::2], strict=True):
            if session not in SCOPED_SESSIONS:
                continue
            current = None
            for line in body.splitlines():
                if not line.strip():
                    continue
                condition = re.fullmatch(r'  theories \[condition = "([^"]+)", ([^\]]+)\]', line)
                theory = re.fullmatch(r'    "([^"]+)"', line)
                if condition:
                    current, flags = condition.groups()
                    options = flags.split(", ")
                    assert options in (["quick_and_dirty"], ["quick_and_dirty", "skip_proofs"])
                elif current and theory:
                    groups.setdefault(current, []).append({"session_theory": f"{session}:{theory[1]}",
                                                           "options": options})
                else:
                    current = None
    actual = {name: [row["session_theory"] for row in rows] for name, rows in groups.items()}
    assert actual == EXPECTED_GROUPS, actual
    return {"global_defaults": defaults, "groups": groups,
            "scope": "source-declared eligible groups; no theory processing"}


def regression_trace(work, case, env):
    """Run the upstream read-only list command and inspect the actual child exec envelope."""
    trace = work / "executed.txt"
    command = ["/usr/bin/strace", "-qq", "-f", "-v", "-s", "4096", "-e", "trace=execve", "-o", trace,
               sys.executable, "run_tests", "-L", *TARGETS]
    run = subprocess.run(command, cwd=work / "l4v", env=env, text=True, capture_output=True, timeout=25)
    assert run.returncode == 0 and not run.stderr, (case["id"], run.returncode, run.stderr, run.stdout[-1000:])
    names = [line.strip() for line in run.stdout.splitlines() if line.strip()]
    header = next(line for line in names if line.startswith("Testing for L4V_ARCH="))
    assert f"L4V_ARCH='{case['architecture']}'" in header
    observed = trace.read_text().splitlines()
    child, = [line for line in observed if 'execve("./misc/regression/run_tests.py",' in line and line.endswith(" = 0")]
    match = re.fullmatch(r'\d+\s+execve\("\./misc/regression/run_tests.py", (\[.*?\]), (\[.*\])\) = 0', child)
    assert match, child
    arguments = ast.literal_eval(match[1])
    selected = sorted(line for line in names if not line.startswith(("Testing for L4V_ARCH=", "Testing with ",
                                                                      "Setting L4V_ARCH_IS_ARM")))
    actual_env = dict(item.split("=", 1) for item in ast.literal_eval(match[2]))
    report_env = {key: actual_env[key] for key in VARS if key in actual_env}
    all_execs = [line for line in observed if "execve(" in line]
    preferences, = [line for line in all_execs if 'execve("./isabelle/bin/isabelle",' in line]
    assert '"options", "-g", "skip_proofs"' in preferences and " = -1 ENOENT" in preferences
    assert not any(re.search(r'execve\("[^"]*(?:/bin/isabelle|/bin/java|/bin/poly|/bin/make)"', line)
                   and line.endswith(" = 0") for line in all_execs)
    trace.unlink()
    expected = dict(case["environment"])
    expected["L4V_ARCH"] = case["architecture"]
    if case["architecture"] == "ARM":
        expected["L4V_ARCH_IS_ARM"] = "ARM"
    if "QUICK_AND_DIRTY" in case["environment"]:
        expected.update({key: "1" for key in ("AINVS_QUICK_AND_DIRTY", "REFINE_QUICK_AND_DIRTY",
                                            "CREFINE_QUICK_AND_DIRTY")})
    assert report_env == expected, (report_env, expected)
    assert arguments[-5:] == ["-L", *TARGETS] and set(TARGETS) <= set(selected)
    return {"arguments": arguments, "child_environment": report_env, "selected_tests": selected,
            "preference_probe": {"arguments": ["options", "-g", "skip_proofs"], "exec_failure": "ENOENT"},
            "proof_engines_or_make_invoked_by_selector": 0}


def make_dry_run(work, env, selected):
    """Expand exact kernel and proof Makefiles without executing their recipe commands."""
    out = work / "l4v/spec/cspec/c"
    probe = out / "preflight.mk"
    probe.write_text(".PHONY: preflight\npreflight:\n\t@printf '%s\\n' 'name=$(SEL4_CONFIG_NAME)' "
                     "'config=$(CONFIG)' 'build=$(KERNEL_BUILD_ROOT)' 'extra=$(KERNEL_CMAKE_EXTRA_OPTIONS)'\n")
    run = subprocess.run(["/usr/bin/make", "--no-print-directory", "-n", "-f", "Makefile",
                          "-f", "preflight.mk", "preflight", "TOOLPREFIX=not-invoked-"],
                         cwd=out, env=env | selected, capture_output=True, text=True, timeout=15)
    assert run.returncode == 0 and not run.stderr, (run.returncode, run.stderr)
    printf, pattern, *values = shlex_fields(run.stdout.strip())
    assert (printf, pattern) == ("printf", r"%s\n")
    fields = dict(item.split("=", 1) for item in values)
    arch = selected["L4V_ARCH"]
    assert fields["name"] == arch and fields["build"] == f"build/{arch}"
    config = Path(fields["config"])
    assert config == work / "seL4/configs" / f"{arch}_verified.cmake"
    config_text = config.read_text()
    platform_line = re.search(r'(?m)^set\(KernelPlatform "([^"]+)"', config_text)
    assert platform_line and platform_line[1] == ("pc99" if arch == "X64" else "imx6")
    expected = selected.get("SORRY_BITFIELD_PROOFS", "")
    assert fields["extra"] == (f"-DSORRY_BITFIELD_PROOFS={expected}" if expected else "")
    proof = subprocess.run(["/usr/bin/make", "--no-print-directory", "-n", "Refine", "CRefine"],
                           cwd=work / "l4v/proof", env=env | selected | {"ISABELLE_OUTPUT": "/unused-output",
                             "ISABELLE_TOOL": "/not-executed/isabelle",
                             "ISABELLE_BUILD_OPTS": "-o skip_proofs=false -o quick_and_dirty=false"},
                           capture_output=True, text=True, timeout=15)
    assert proof.returncode == 0 and not proof.stderr, (proof.returncode, proof.stderr, proof.stdout)
    commands = [line.replace(str(work), "<INPUTS>") for line in proof.stdout.splitlines()]
    scoped = [line for line in commands if line.startswith("/not-executed/isabelle build ")]
    argv = [shlex_fields(line) for line in scoped]
    assert argv == [["/not-executed/isabelle", "build", "-b", "-v", "-o", "skip_proofs=false",
                     "-o", "quick_and_dirty=false", "-d", "<INPUTS>/l4v", name]
                    for name in ("Refine", "CRefine")], scoped
    return {"preset": str(config.relative_to(work)), "platform": platform_line[1],
            "architecture_build_directory": fields["build"], "kernel_cmake_extra_options": fields["extra"],
            "printed_proof_commands": scoped}


def shlex_fields(text):
    """Parse the quoting of GNU Make's read-only printf expansion."""
    from shlex import split

    return split(text)


def main():
    """Record architecture and option applicability with zero Isabelle invocations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("scratch", type=Path)
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="rt38-proof-preflight-", dir=args.scratch) as directory:
        work = Path(directory)
        inputs = staged_inputs(args.cache, work)
        source = source_conditions(work)
        env = {"PATH": str(Path(sys.executable).parent) + ":/usr/bin:/bin", "LC_ALL": "C", "TZ": "UTC",
               "PYTHONDONTWRITEBYTECODE": "1", "PYTHONHASHSEED": "1", "HOME": str(work)}
        outcomes = {}
        for case in PROTOCOL["cases"]:
            invoked = regression_trace(work, case, env | case["environment"])
            selected = invoked["child_environment"]
            eligible = sorted(name for name in source["groups"] if selected.get(name, "") != "")
            strict_candidate = selected["L4V_ARCH"] == "X64" and not eligible
            outcomes[case["id"]] = {"launcher": invoked, "eligible_flagged_groups": eligible,
                                    "strict_selection_candidate": strict_candidate,
                                    "make": make_dry_run(work, env, selected)}
        assert outcomes["explicit-x64-clean"]["strict_selection_candidate"]
        assert outcomes["x64-empty-quick"]["eligible_flagged_groups"] == outcomes["x64-zero-quick"]["eligible_flagged_groups"]
        assert len(outcomes["x64-empty-quick"]["eligible_flagged_groups"]) == 3
        assert not outcomes["x64-empty-direct"]["eligible_flagged_groups"]
        assert outcomes["x64-zero-direct"]["eligible_flagged_groups"] == ["SKIP_REFINE_PROOFS", "SORRY_BITFIELD_PROOFS"]
    tools = {}
    for name, executable in {"python": Path(sys.executable), "strace": Path("/usr/bin/strace"),
                             "make": Path("/usr/bin/make")}.items():
        banner = subprocess.check_output([executable, "--version"], env={"LC_ALL": "C"}, text=True)
        tools[name] = {"version": banner.splitlines()[0], "sha256": sha256(executable.read_bytes()).hexdigest()}
    print(json.dumps({"id": PROTOCOL["id"], "baseline": PROTOCOL["baseline"], "host_machine": platform.machine(),
                      "isabelle_sessions_executed": 0, "inputs": inputs, "source_conditions": source, "tools": tools,
                      "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
                      "checker_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
                      "checks": outcomes}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
