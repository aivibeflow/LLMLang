"""Prepare exact X64 ASpec inputs twice in isolated, prover-guarded source pairs."""

import argparse
from hashlib import sha1, sha256
import json
import os
from pathlib import Path
import re

import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
RT = Path("research/runtime-and-systems/RT-38")
PRIOR = RT / "X64-EXECSPEC-COLD-INPUT-01"
CONFIG = RT / "SEL4-X64-KERNEL-CONFIG-01"
DESIGN = RT / "SEL4-X64-PROOF-INPUT-READY-01"
ABSTRACT = "spec/abstract/"
DOCUMENT = ABSTRACT + "document/"
FRESH_DOCS = tuple(DOCUMENT + leaf for leaf in ("VERSION.tex", "git-root.tex", "gitrev.tex"))
ROOT = "spec/ROOT"
GUARD = """#!/bin/sh
printf '%s\n' "$*" >> "$ASPEC_GUARD_LOG"
exit 87
"""
DOC_SECTION = re.compile(r'^\s*document_files\s*(?:\(in "([^"]+)"\))?\s*$')


def git(where, *arguments):
    environment = os.environ | {"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null"}
    return subprocess.check_output(["git", "-C", where, *arguments], env=environment)


def file_record(value):
    return {"bytes": len(value), "sha256": sha256(value).hexdigest()}


def exact_file(checkout, path):
    value = (checkout / path).read_bytes()
    tracked = git(checkout, "show", f"HEAD:{path}")
    assert value == tracked
    blob = git(checkout, "rev-parse", f"HEAD:{path}").decode().strip()
    assert sha1(f"blob {len(value)}\0".encode() + value).hexdigest() == blob
    return file_record(value) | {"git_blob": blob}


def verify_research(checkout):
    roster = [PRIOR / leaf for leaf in ("prepare.py", "first-inputs.sha256", "second-inputs.sha256",
                                        "preparation-first.json", "preparation-second.json")]
    roster.extend([CONFIG / "check.py", CONFIG / "evidence.json", DESIGN / "evidence.json"])
    for item in roster:
        assert git(checkout, "show", f"{PLAN['baseline']}:{item}") == (checkout / item).read_bytes()
    return {str(path): file_record((checkout / path).read_bytes()) for path in roster}


def clone_pair(source, destination):
    for name, revision in PLAN["sources"].items():
        origin = source / name
        assert git(origin, "rev-parse", f"{revision}^{{commit}}").decode().strip() == revision
        clone = destination / name
        git(destination, "clone", "--quiet", "--shared", "--no-checkout", "--no-tags", str(origin), name)
        git(clone, "checkout", "--quiet", "--detach", revision)
        assert git(clone, "rev-parse", "HEAD").decode().strip() == revision
        assert not git(clone, "status", "--porcelain=v1", "--untracked-files=all")


def root_inventory(checkout):
    """Resolve literal ROOT file selectors, ignoring inline comments."""
    text = (checkout / ROOT).read_text()
    source = text.split('session ASpec in "abstract" = Word_Lib +\n', 1)[1].split("session ExecSpec", 1)[0]
    source = re.sub(r"\(\*.*?\*\)", "", source, flags=re.DOTALL)
    rows = source.splitlines()
    active, doc_root = None, None
    docs, theories, uses = [], [], []
    for line in rows:
        item = line.strip()
        if not item:
            continue
        if item in {"sessions", "theories", "directories"}:
            active = item
            continue
        match = DOC_SECTION.fullmatch(line)
        if match:
            active = "docs"
            doc_root = ABSTRACT + match[1].replace("$L4V_ARCH", "X64") + "/" if match[1] else DOCUMENT
            continue
        assert item.startswith("options ") or active is not None
        if active == "docs":
            entry, = re.findall(r'"([^"]+)"', item)
            docs.append(doc_root + entry)
        if active == "theories":
            name, = re.findall(r'"([^"]+)"', item)
            theories.append(ABSTRACT + name + ".thy")
        if active == "sessions":
            uses.append(item.strip('"'))
    assert '  options [document=pdf]' in rows
    assert uses == ["HOL-Library", "Lib", "ExecSpec"]
    assert len(theories) == len(set(theories)) == 3
    assert len(docs) == len(set(docs)) == 14
    return sorted(docs), sorted(theories), uses


def new_document_receipt(checkout, kernel, docs, theories):
    values = {name: (checkout / name).read_bytes() for name in FRESH_DOCS}
    release, root, revision = (values[name] for name in FRESH_DOCS)
    assert release == (kernel / "VERSION").read_bytes()
    release_record = exact_file(kernel, "VERSION")
    assert root == str(checkout).encode()
    assert revision == PLAN["sources"]["l4v"][:15].encode()
    root_tex = checkout / DOCUMENT / "root.tex"
    expected_tex = [rb"\openin\myfilehandle=git-root.tex\relax",
                    rb"\openin\myfilehandle=\gitroot/spec/abstract/document/gitrev.tex\relax"]
    assert all(line in root_tex.read_bytes().splitlines() for line in expected_tex)
    assert FRESH_DOCS[-1] not in docs
    population = git(checkout, "ls-files", "-z", "spec/abstract").decode().split("\0")
    tracked = sorted(set(docs + theories) & set(population))
    assert set(docs + theories) - set(tracked) == set(FRESH_DOCS[:2])
    receipts = {name: exact_file(checkout, name) for name in (*tracked, ROOT, "spec/Makefile")}
    return {"generated": {name: file_record(value) | {"hex": value.hex()} for name, value in values.items()},
            "tracked": receipts, "release_git_file": release_record, "root_direct_documents": docs,
            "root_direct_theories": theories, "tex_indirect_checkout_revision": FRESH_DOCS[-1]}


def prior_receipt(research, checkout, helper):
    """Compare new design prerequisites against exactly retained ExecSpec bytes."""
    prior = {str(item): value["sha256"] for item, value in helper["generated_entries"]().items()}
    assert len(prior) == 72
    previous = dict(line.split("  ", 1)[::-1] for line in
                    (research / PRIOR / "first-inputs.sha256").read_text().splitlines())
    second = dict(line.split("  ", 1)[::-1] for line in
                  (research / PRIOR / "second-inputs.sha256").read_text().splitlines())
    machine = helper["MACHINE"]
    assert previous.keys() == second.keys() and len(previous) == 76
    assert {path for path in previous if previous[path] != second[path]} == {machine}
    assert prior == {path: previous[path] for path in prior}
    files, config = helper["compare_inputs"](checkout)
    observed = {path: file_record((checkout / path).read_bytes()) for path in previous}
    assert all(record["sha256"] == previous[path] for path, record in observed.items() if path != machine)
    assert files.keys() <= observed.keys() and len(config["definitions"]) > 0
    return {"files": observed, "machine_metadata_normalized": config, "machine_file": machine,
            "exact_baseline_matches": len(observed) - 1, "design_count": len(files)}


def run_one(args, label, helper, evidence):
    run_output = args.output / label
    run_output.mkdir()
    with TemporaryDirectory(prefix=f"llmlang-aspec-{label}-", dir=args.scratch) as temporary:
        scratch = Path(temporary)
        clone_pair(args.sources, scratch)
        checkout = scratch / "l4v"
        kernel = scratch / "seL4"
        helper["require_pinned"](scratch)
        assert all(not (checkout / path).exists() for path in FRESH_DOCS)
        assert re.search(rb"(?m)^ASpec: ASpec-files design-spec$", (checkout / "spec/Makefile").read_bytes())
        guard = scratch / "isabelle"
        guard.write_text(GUARD)
        guard.chmod(0o700)
        intercepted = scratch / "unexpected-isabelle-invocations.txt"
        env = {k: os.environ[k] for k in ("PATH", "LD_LIBRARY_PATH", "PYTHONPATH") if k in os.environ}
        env.update(PATH=f"{scratch}:{env['PATH']}", LC_ALL="C", TZ="UTC", USER="llmlang-probe",
                   PYTHONDONTWRITEBYTECODE="1", GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_NOSYSTEM="1",
                   ISABELLE_TOOL=str(guard), ISABELLE_PROCESS=str(guard),
                   ASPEC_GUARD_LOG=str(intercepted), ISABELLE_HOME=str(scratch / "no-isabelle-home"),
                   ISABELLE_OUTPUT=str(scratch / "unused-heap-output"))
        dry_command = ["make", "-n", "-C", "spec", "L4V_ARCH=X64", "ASpec-files"]
        dry = subprocess.run(dry_command, env=env, cwd=checkout, capture_output=True, check=True, timeout=20)
        (run_output / "aspec-files-dry-run.log").write_bytes(dry.stdout)
        for row in (b"cp ../../seL4/VERSION abstract/document/VERSION.tex",
                    b"git rev-parse --show-toplevel > abstract/document/git-root.tex",
                    b"git rev-parse --short=15 HEAD > abstract/document/gitrev.tex"):
            assert row in dry.stdout
        assert not dry.stderr and not intercepted.exists()
        assert all(not (checkout / path).exists() for path in FRESH_DOCS)
        tools = helper["tools"](env)
        perl = Path(shutil.which("perl", path=env["PATH"]))
        tools["perl"] = file_record(perl.read_bytes()) | {"version": subprocess.check_output(
            [perl, "-e", "print $^V"], env=env, text=True)}
        # Measure the actual build from a fresh resource-accounting process, excluding checkout and the dry run.
        timed = Path(__file__).resolve().with_name("timed.py")
        timer = [sys.executable, "-B", str(timed),
                 str(run_output / "generate.log"), *PLAN["command"]]
        completed = subprocess.run(timer, cwd=checkout, env=env, capture_output=True, check=True, timeout=260)
        measurement = json.loads(completed.stdout)
        if completed.stderr or intercepted.exists():
            (run_output / "guard-refusal.json").write_text(json.dumps({
                "stderr": completed.stderr.decode(), "invocation": intercepted.read_text() if intercepted.exists() else None,
            }, indent=2) + "\n")
            raise ValueError("unexpected output from guarded generation")
        make_log = (run_output / "generate.log").read_bytes()
        for marker in (b"cp ../../seL4/VERSION abstract/document/VERSION.tex", b"Kernel_Config.thy"):
            assert marker in make_log
        for path in (checkout, kernel):
            assert not git(path, "status", "--porcelain=v1", "--untracked-files=all")
        docs, theories, deps = root_inventory(checkout)
        result = new_document_receipt(checkout, kernel, docs, theories)
        result.update({"source_trees": {key: git(scratch / key, "rev-parse", "HEAD^{tree}").decode().strip()
                                        for key in PLAN["sources"]},
                       "checkout": str(checkout), "source_commits": PLAN["sources"], "tools": tools,
                       "aspec_direct_session_dependencies": deps, "measurement": measurement,
                       "dry_command": dry_command, "command": PLAN["command"], "research_artifacts": evidence,
                       "execspec_projection": prior_receipt(args.checkout, checkout, helper),
                       "guard": {"invocations": 0, "script_sha256": sha256(GUARD.encode()).hexdigest(),
                                 "ISABELLE_OUTPUT": env["ISABELLE_OUTPUT"]},
                       "upstream_dry_log": file_record(dry.stdout), "upstream_make_log": file_record(make_log)})
    (run_output / "receipt.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    for name, value in vars(args).items():
        setattr(args, name, value.resolve())
    args.output.mkdir(parents=True, exist_ok=True)
    evidence = verify_research(args.checkout)
    helper = runpy.run_path(str(args.checkout / PRIOR / "prepare.py"))
    for label in ("first", "second"):
        run_one(args, label, helper, evidence)


if __name__ == "__main__":
    main()
