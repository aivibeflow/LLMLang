"""Replay upstream X64 regression selection and the design-theory generator."""

import argparse
from hashlib import sha1, sha256
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
from xml.etree import ElementTree

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
BASE = "c85c8a892d035670601ee456259013083dc5a555"
L4V = "12c300e75bb0ca0c82f76496fafacd7e614c0aba"
TARGETS = ("ASpec", "ExecSpec", "Refine", "CRefine")
REGRESSION = {"run_tests", *(f"misc/regression/{name}" for name in
                            ("run_tests.py", "testspec.py", "cpuusage.py", "memusage.py", "regression.dtd"))}
TRANSLATOR = "tools/haskell-translator"
DESIGN_PREFIXES = ("spec/design/skel/", "spec/design/m-skel/", "spec/haskell/src/",
                   "spec/haskell/include/", f"{TRANSLATOR}/")
CPP = {
    "AARCH64": "-DPLATFORM=TX2 -DPLATFORM_TX2 -DTARGET=AARCH64 -DTARGET_AARCH64",
    "ARM": "-DPLATFORM=QEmu -DPLATFORM_QEmu -DTARGET=ARM -DTARGET_ARM",
    "RISCV64": "-DPLATFORM=HiFive -DPLATFORM_HiFive -DTARGET=RISCV64 -DTARGET_RISCV64",
    "X64": "",
    "ARM_HYP": "-DPLATFORM=TK1 -DPLATFORM_TK1 -DTARGET=ARM -DTARGET_ARM -DCONFIG_ARM_HYPERVISOR_SUPPORT",
}


def upstream_inputs(archive, tree_path, work):
    """Extract only audited source classes and check each Git blob independently."""
    tree = json.loads(tree_path.read_bytes())
    assert tree["sha"] == L4V and tree["truncated"] is False
    wanted = {row["path"]: row for row in tree["tree"] if row["type"] == "blob" and (
        row["path"] in REGRESSION | {"spec/design/Makefile"} or
        Path(row["path"]).name in ("ROOT", "ROOTS", "tests.xml", "extra_tests") or
        row["path"].startswith(DESIGN_PREFIXES))}
    observed = {}
    with tarfile.open(archive, "r|gz") as source:
        for member in source:
            _, _, name = member.name.partition("/")
            if name not in wanted:
                continue
            row = wanted[name]
            assert member.isfile() and row["mode"] in ("100644", "100755") and name not in observed
            body = source.extractfile(member).read()
            blob = sha1(f"blob {len(body)}\0".encode() + body).hexdigest()
            assert (len(body), blob) == (row["size"], row["sha"]), name
            destination = work / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(body)
            destination.chmod(int(row["mode"], 8) & 0o777)
            observed[name] = {"git_blob": blob, "bytes": len(body)}
    assert observed.keys() == wanted.keys()
    return observed


def closure(targets, edges):
    """Calculate the reflexive dependency closure of a named target set."""
    visited = set()
    remaining = list(targets)
    while remaining:
        target = remaining.pop()
        if target not in visited:
            visited.add(target)
            remaining.extend(edges.get(target, ()))
    return visited


def xml_edges(work, paths):
    """Independently read inherited and sequence dependencies from regression XML."""
    edges = {}
    commands = {}

    def visit(element, inherited):
        required = inherited | set(element.get("depends", "").split())
        if element.tag == "test":
            name = element.attrib["name"]
            assert name not in edges
            edges[name] = sorted(required)
            commands[name] = " ".join(element.text.split())
            return {name}
        assert element.tag in ("testsuite", "set", "sequence"), element.tag
        children = set()
        for child in element:
            children |= visit(child, required | children if element.tag == "sequence" else required)
        return children

    for path in sorted(paths):
        assert Path(path).name != "extra_tests", path
        if Path(path).name == "tests.xml":
            visit(ElementTree.parse(work / path).getroot(), set())
    assert all(set(neighbors) <= edges.keys() for neighbors in edges.values())
    return edges, commands


def selection(work, env, paths):
    """Compare real X64 selector output with XML closure and exercise two controls."""
    edges, commands = xml_edges(work, paths)
    expected = closure(TARGETS, edges)
    command = [sys.executable, "run_tests", "--l4v-arch", "X64", "-L"]

    def dry(flags):
        result = subprocess.run(command + list(flags) + list(TARGETS), cwd=work, env=env,
                                text=True, capture_output=True, timeout=40)
        if result.returncode != 0:
            return {"exit": result.returncode, "stderr": result.stderr.strip()}
        assert not result.stderr, result.stderr
        header, *selected = result.stdout.strip().splitlines()
        assert "L4V_ARCH='X64'" in header
        assert len(selected) == len(set(selected))
        return {"exit": 0, "selected": sorted(selected)}

    full, bare, removed = dry(()), dry(("--no-dependencies",)), dry(("-r", "CParser"))
    assert full == {"exit": 0, "selected": sorted(expected)}, (full, sorted(expected))
    assert bare == {"exit": 0, "selected": sorted(TARGETS)}
    assert removed["exit"] == 2 and "depend on removed tests: CRefine" in removed["stderr"]
    detail = {name: {"depends": edges[name], "command": commands[name]} for name in sorted(expected)}
    return {"requested": list(TARGETS), "full": full, "without_dependencies": bare, "removed_cparser": removed,
            "total_tests_in_pinned_xml": len(edges), "detail": detail, "asmrefine_test_command": commands["AsmRefine"]}


def root_files(work, paths):
    """Follow top-level and nested ROOTS declarations to the registered ROOT files."""
    seen, roots = set(), set()
    pending = [Path(".")]
    while pending:
        folder = pending.pop()
        assert folder not in seen
        seen.add(folder)
        listing, root = (str(folder / name) for name in ("ROOTS", "ROOT"))
        if listing in paths:
            branches = (line.split("#", 1)[0].strip() for line in (work / listing).read_text().splitlines())
            pending.extend(folder / branch for branch in branches if branch)
        if root in paths:
            roots.add(root)
    return sorted(roots)


def sessions(work, paths):
    """Read declared ROOT parents and session imports separately from test selection."""
    prior = HERE.parent / "SEL4-X64-UPSTREAM-BASELINE-01/check.py"
    data = subprocess.check_output(["git", "show", f"{BASE}:{prior.relative_to(REPO)}"], cwd=REPO)
    assert prior.read_bytes() == data
    scrub = runpy.run_path(str(prior))["hide_comments"]
    header = re.compile(r'^session\s+("[^"]+"|[A-Za-z0-9_-]+).*?=\s*("[^"]+"|[A-Za-z0-9_-]+)\s*\+',
                        re.MULTILINE)
    rows = {}
    registered = root_files(work, paths)
    for path in registered:
        body = scrub((work / path).read_text())
        declarations = list(header.finditer(body))
        for index, match in enumerate(declarations):
            stop = declarations[index + 1].start() if index + 1 < len(declarations) else len(body)
            tail = body[match.end():stop]
            block = re.search(r"^  sessions\s*\n((?:^    [^\n]+\n)+)", tail, re.MULTILINE)
            imports = [line.strip().strip('"') for line in block[1].splitlines()] if block else []
            name, parent = (token.strip('"') for token in match.groups())
            if name in rows:
                raise AssertionError(f"Duplicate source session: {name}")
            rows[name] = {"parent": parent, "imports": imports, "source": path,
                          "relevant_conditions": sorted(set(re.findall(
                              r'condition\s*=\s*"([A-Z][A-Z0-9_]+)"', tail)))}
    edges = {name: [row["parent"], *row["imports"]] for name, row in rows.items()}
    assert "AsmRefine" in rows["CKernel"]["imports"]
    assert rows["AsmRefineTest"]["parent"] == "AsmRefine"
    needed = closure(TARGETS, edges)
    return {"registered_root_files": registered, "local": {name: rows[name] for name in sorted(needed & rows.keys())},
            "external": sorted(needed - rows.keys()), "prior_comment_parser_sha256": sha256(data).hexdigest()}


def generate(work, env):
    """Run the pinned core translator for all five projections listed by the upstream driver."""
    translator = work / TRANSLATOR
    launcher = (translator / "make_spec.sh").read_text()
    expected_arches = " ".join(f'"{arch}"' for arch in CPP)
    assert f"ARCHES=({expected_arches})" in launcher
    assert all(f'L4CPP="{flags}"' in launcher for flags in CPP.values())
    design = work / "spec/design"
    output = work / "output"
    shared = {}
    specific = {}
    for arch, flags in CPP.items():
        templates = {
            "common": sorted((design / "skel").glob("*.thy")),
            "arch": sorted((design / "skel" / arch).glob("*.thy")),
            "machine": sorted((design / "m-skel" / arch).glob("*.thy")),
        }
        instructions = []
        by_class = {}
        for kind, paths in templates.items():
            assert paths
            folder = output / arch / kind
            folder.mkdir(parents=True)
            instructions.extend(f"{source} --> {folder / source.name}" for source in paths)
            by_class[kind] = folder
        batch = output / f"{arch}.txt"
        batch.write_text("\n".join(instructions) + "\n")
        command = [sys.executable, "pars_skl.py", str(batch)]
        options = env | {"L4CAP": str(work / "spec/haskell"), "L4CPP": flags}
        result = subprocess.run(command, cwd=translator, env=options, text=True,
                                capture_output=True, timeout=90)
        assert result.returncode == 0, result.stderr
        outputs = {}
        for kind, folder in by_class.items():
            expected = {path.name for path in templates[kind]}
            assert {path.name for path in folder.iterdir()} == expected
            outputs[kind] = {path.name: {"sha256": sha256(path.read_bytes()).hexdigest(), "bytes": path.stat().st_size}
                             for path in sorted(folder.iterdir())}
        shared[arch] = outputs.pop("common")
        specific[arch] = outputs
    assert all(rows == shared["X64"] for rows in shared.values())
    assert "API_H.thy" in shared["X64"] and "ArchIntermediate_H.thy" in specific["X64"]["arch"]
    assert "MachineTypes.thy" in specific["X64"]["machine"]
    return {"architecture_order": list(CPP), "cpp_options": CPP, "common_equal_across_architectures": True,
            "common": shared["X64"], "specific": specific}


def main():
    """Capture exact input identities, prerequisite selection and generated theory bytes."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("archive", type=Path)
    cli.add_argument("tree_json", type=Path)
    cli.add_argument("scratch", type=lambda path: Path(path).resolve(strict=True))
    args = cli.parse_args()
    cpp = Path(shutil.which("cpp")).resolve(strict=True)
    env = {key: os.environ[key] for key in ("PATH",) if key in os.environ} | {
        "LC_ALL": "C", "PYTHONDONTWRITEBYTECODE": "1", "PYTHONHASHSEED": os.environ.get("PYTHONHASHSEED", "1")}
    with TemporaryDirectory(prefix="l4v-x64-inputs-", dir=args.scratch) as temporary:
        work = Path(temporary)
        refs = upstream_inputs(args.archive, args.tree_json, work)
        chosen = selection(work, env, refs)
        declarations = sessions(work, refs)
        theories = generate(work, env)
    receipt = {"l4v": L4V, "llmlang_base": BASE, "inputs": refs, "regression": chosen,
               "declared_sessions": declarations, "generated_theories": theories,
               "isabelle_sessions_executed": 0, "tools": {"python": platform.python_version(),
                "psutil": version("psutil"), "lxml": version("lxml"),
                "cpp": subprocess.check_output([cpp, "--version"], text=True).splitlines()[0],
                "cpp_sha256": sha256(cpp.read_bytes()).hexdigest()}}
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
