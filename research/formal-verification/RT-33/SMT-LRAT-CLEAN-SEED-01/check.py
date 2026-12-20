"""Build and roll back the bounded DIMACS/LRAT proof package in clean directories."""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import subprocess
import tarfile
from tempfile import TemporaryDirectory

import zstandard


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
RT = "research/formal-verification/RT-33"
UNIT = f"{RT}/LRAT-CHECKER-BASELINE-01/evidence.json"
POLICY = f"{RT}/SMT-KERNEL-EXPORT-RECHECK-01/evidence.json"
ARCHIVE_PIN = f"{RT}/SMT-AFFINE-ROLLBACK-01/evidence.json"
ROOT = "Seed.exact"
ARCHIVE_PROFILE = "lean-4.36.0-linux"
MODULES = ("Ordered", "Strict", "Trace", "Wire", "Dimacs", "Seed")
SUFFIXES = (".olean", ".olean.private", ".olean.server", ".ilean", ".ir", ".ir.sig")


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def git_source(checkout, path):
    known = subprocess.check_output(["git", "-C", checkout, "show", f"{PLAN['baseline']}:{path}"])
    assert (checkout / path).read_bytes() == known, path
    return known


def run(prefix, cwd, program, options, input_data=None, timeout=120, check=True):
    env = {"PATH": f"{prefix / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LEAN_PATH": str(cwd)}
    result = subprocess.run([prefix / "bin" / program, *options], env=env, cwd=cwd,
                            input=input_data, capture_output=True, timeout=timeout)
    if check:
        assert result.returncode == 0 and not result.stderr, (program, result.returncode, result.stdout[:900], result.stderr[:900])
    return result


def independently_justify(row):
    header, *clauses = row["cnf"].splitlines()
    prefix, kind, width, count = header.split()
    assert (prefix, kind, width, count) == ("p", "cnf", "1", "2")
    parsed = []
    for source in clauses:
        lit, sentinel = map(int, source.split())
        assert lit in (-1, 1) and sentinel == 0
        parsed.append(lit)
    assert sha256(row["cnf"].encode()).hexdigest() == row["cnf_sha256"]
    truth = [{"x": x, "satisfies": all(x == (literal == 1) for literal in parsed)}
             for x in (False, True)]
    assert [[item["x"]] for item in truth if item["satisfies"]] == row["sat_assignments"]
    return {"formula": row["cnf"], "formula_sha256": row["cnf_sha256"], "signed_clauses": parsed,
            "truth_table": truth}


def module_text(formula, proof, signed, should_refute):
    first, second = ("true" if value == 1 else "false" for value in signed)
    conjunction = f"x = {first} ∧ x = {second}"
    if should_refute:
        theorem = f"∀ x : Bool, ¬ ({conjunction}) := by decide"
    else:
        theorem = f"∃ x : Bool, {conjunction} := ⟨true, rfl, rfl⟩"
    return (f"import Dimacs\n\nnamespace Seed\n\n"
            f"def subject : String := {json.dumps(formula)}\n"
            f"def certificate : ByteArray := {json.dumps(proof)}.toUTF8\n"
            f"theorem exact : {theorem}\n\n"
            f"#print axioms exact\n#check exact\n"
            f"#eval LRATDimacs.verify subject certificate\n\nend Seed\n").encode()


def logical_path(module):
    assert re.fullmatch(r"[A-Za-z0-9_']+(?:\.[A-Za-z0-9_']+)*", module), module
    return Path(*module.split("."))


def read_imports(contents):
    """Read source headers in the admitted module-tree syntax, including implicit Init."""
    imports = []
    implicit_init = True
    in_header_comment = False
    for row in contents.decode().splitlines():
        line = row.strip()
        if in_header_comment or line.startswith("/-"):
            in_header_comment = not "-/" in line
            continue
        if not line or line.startswith("--") or line == "module":
            continue
        if line == "prelude":
            implicit_init = False
            continue
        matched = re.fullmatch(r"(?:(?:public|private|meta)\s+)*import\s+(?:all\s+)?([^\s]+)(?:\s*--.*)?", line)
        if matched:
            imports.append(matched[1])
            continue
        break
    assert not in_header_comment
    return (["Init"] if implicit_init else []) + imports


def source_closure(prefix, project):
    seen = {}
    pending = ["Seed"]
    while pending:
        name = pending.pop()
        if name in seen:
            continue
        if name in project:
            contents = project[name]
        else:
            contents = (prefix / "src/lean" / logical_path(name).with_suffix(".lean")).read_bytes()
        deps = read_imports(contents)
        seen[name] = deps
        pending.extend(deps)
    return seen


def compiled_closure(prefix, cwd):
    helper = cwd / "Closure.lean"
    helper.write_bytes((HERE / helper.name).read_bytes())
    return set(run(prefix, cwd, "lean", ["--run", helper.name, "Seed"]).stdout.decode().splitlines())


def build(prefix, cwd, sources, expected):
    cwd.mkdir()
    assert not list(cwd.iterdir())
    module_rows = {}
    for name in MODULES:
        source = cwd / f"{name}.lean"
        source.write_bytes(sources[name])
        result = run(prefix, cwd, "lean", ["-DwarningAsError=true", "-o", f"{name}.olean", source.name])
        replay = run(prefix, cwd, "leanchecker", ["--verbose", name])
        assert f"replaying {name}" in replay.stdout.decode(), (name, replay.stdout)
        artifacts = {path.name: digest(path) for path in sorted(cwd.glob(f"{name}.olean*"))}
        assert f"{name}.olean" in artifacts
        module_rows[name] = {"source_sha256": digest(source), "artifacts": artifacts,
                             "build_stdout": result.stdout.decode(), "replay_stdout": replay.stdout.decode()}
    assert module_rows["Seed"]["build_stdout"].splitlines()[-1] == expected
    return module_rows


def tool_closure(prefix, tools):
    ldd = Path("/usr/bin/ldd")
    readelf = Path("/usr/bin/readelf")
    rows = {}
    for name in tools:
        executable = prefix / "bin" / name
        resolved = subprocess.run([ldd, executable], text=True, capture_output=True, check=False, env={"LC_ALL": "C"})
        metadata = subprocess.check_output([readelf, "-d", executable], text=True, env={"LC_ALL": "C"})
        needed = re.findall(r"Shared library: \[([^\]]+)\]", metadata)
        loaded = {}
        for row in resolved.stdout.splitlines():
            match = re.search(r"(?:=>\s*)?(/[^\s]+)\s+\(0x[0-9a-f]+\)", row)
            if match is None:
                assert "linux-vdso.so" in row, (name, row)
                continue
            path = Path(match[1]).resolve(strict=True)
            key = f"release/{path.relative_to(prefix)}" if path.is_relative_to(prefix) else f"host/{str(path).lstrip('/')}"
            loaded[key] = digest(path)
        merged = "\n".join((resolved.stdout, resolved.stderr))
        assert resolved.returncode == 0 or (not needed and "not a dynamic executable" in merged), (name, merged)
        assert all(any(path.endswith("/" + dependency) for path in loaded) for dependency in needed)
        rows[name] = {"binary_sha256": digest(executable), "needed": needed, "loaded": loaded}
    return {"readelf_sha256": digest(readelf), "ldd_sha256": digest(ldd), "tools": rows}


def archive_closure(prefix, archive, modules, external_tools):
    wanted = {"bin/lean", "bin/leanchecker"}
    for name in modules:
        relative = logical_path(name)
        source = "src/lean/" + str(relative.with_suffix(".lean"))
        assert (prefix / source).is_file(), source
        wanted.add(source)
        for suffix in SUFFIXES:
            artifact = f"lib/lean/{relative}{suffix}"
            if (prefix / artifact).is_file():
                wanted.add(artifact)
        assert f"lib/lean/{relative}.olean" in wanted
    for tool in external_tools["tools"].values():
        wanted.update(path.removeprefix("release/") for path in tool["loaded"] if path.startswith("release/"))
    optional = {"bin/leanexport", "bin/nanoda_bin"}
    selected_names = wanted | optional
    archived = {}
    with archive.open("rb") as encoded:
        with zstandard.ZstdDecompressor().stream_reader(encoded) as stream:
            with tarfile.open(fileobj=stream, mode="r|") as tar:
                for member in tar:
                    base, _, name = member.name.partition("/")
                    if base == ARCHIVE_PROFILE and name in selected_names:
                        assert member.isfile() and name not in archived, name
                        with tar.extractfile(member) as item:
                            archived[name] = {"bytes": member.size, "sha256": file_digest(item, "sha256").hexdigest()}

    assert wanted <= archived.keys(), sorted(wanted - archived.keys())
    for name, row in archived.items():
        installed = prefix / name
        assert installed.stat().st_size == row["bytes"] and digest(installed) == row["sha256"], name
    # Match dependency digests independently recorded from the host loader output.
    for tool in external_tools["tools"].values():
        for path, value in tool["loaded"].items():
            if path.startswith("release/"):
                assert archived[path.removeprefix("release/")]["sha256"] == value
    return {"archive_sha256": digest(archive), "archive_members": archived, "unarchived_tools": sorted(optional - archived.keys())}


def replay_external(prefix, cwd, prior_policy):
    export = run(prefix, cwd, "leanexport", ["Seed", "--", ROOT], timeout=150, check=False)
    report = {"export_exit": export.returncode, "export_stderr": export.stderr.decode(errors="replace"),
              "export_sha256": sha256(export.stdout).hexdigest(), "export_bytes": len(export.stdout), "validation": None}
    if export.returncode:
        return report
    (cwd / "strict.json").write_text(json.dumps(prior_policy["strict_config"]))
    check = run(prefix, cwd, "nanoda_bin", ["strict.json"], input_data=export.stdout, timeout=150, check=False)
    names = {0: ""}
    roots = []
    axioms = []
    for line in export.stdout.splitlines():
        item = json.loads(line)
        if "in" in item:
            part = item.get("str") or item["num"]
            parent = names[part["pre"]]
            local = str(part.get("str", part.get("num")))
            names[item["in"]] = f"{parent}.{local}" if parent else local
        elif "axiom" in item:
            axioms.append(names[item["axiom"]["name"]])
        elif "thm" in item and names[item["thm"]["name"]] == ROOT:
            roots.append(ROOT)
    assert roots == [ROOT]
    assert set(axioms) <= set(prior_policy["strict_config"]["permitted_axioms"])
    report["root"] = ROOT
    report["exported_axioms"] = sorted(axioms)
    report["validation"] = {"exit": check.returncode, "stdout": check.stdout.decode(errors="replace"),
                            "stderr": check.stderr.decode(errors="replace")}
    return report


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("checkout", type=lambda value: Path(value).resolve(strict=True))
    cli.add_argument("cache", type=lambda value: Path(value).resolve(strict=True))
    args = cli.parse_args()
    prefix = args.cache / ARCHIVE_PROFILE
    archive = args.cache / (ARCHIVE_PROFILE + ".tar.zst")
    sources = {name: git_source(args.checkout, path) for name, path in PLAN["sources"].items()}
    prior_bytes = git_source(args.checkout, POLICY)
    prior_policy = json.loads(prior_bytes)
    tool_versions = {
        name: digest(prefix / "bin" / name) for name in ("lean", "leanchecker", "leanexport", "nanoda_bin")
    }
    assert tool_versions == prior_policy["tool_sha256"]
    archive_pin = git_source(args.checkout, ARCHIVE_PIN)
    prior_archive_digest = json.loads(archive_pin)["releases"]["4.36.0"]["archive_sha256"]
    historical = git_source(args.checkout, UNIT)
    data = json.loads(historical)["positive_inputs"]
    unit, swapped = data["unit"], data["swapped"]
    oracle = {name: independently_justify(data[name]) for name in ("unit", "swapped")}
    proof = unit["certificate"]
    assert sha256(proof.encode()).hexdigest() == unit["certificate_sha256"]
    retained = {**sources, "Seed": module_text(unit["cnf"], proof, oracle["unit"]["signed_clauses"], True)}
    alternate = {**sources, "Seed": module_text(swapped["cnf"], proof, oracle["swapped"]["signed_clauses"], False)}
    stale_source = module_text(swapped["cnf"], proof, oracle["swapped"]["signed_clauses"], True)
    depend = source_closure(prefix, retained)
    with TemporaryDirectory(prefix="llmlang-lrat-clean-seed-") as sandbox:
        temp = Path(sandbox)
        paths = {name: temp / name for name in ("first", "second", "alternate", "rollback")}
        manifests = {name: build(prefix, work, alternate if name == "alternate" else retained,
                                 "false" if name == "alternate" else "true") for name, work in paths.items()}
        assert manifests["first"] == manifests["second"] == manifests["rollback"]
        changed = [name for name in MODULES if manifests["alternate"][name] != manifests["first"][name]]
        assert changed == ["Seed"]
        for name in ("first", "rollback"):
            actual = compiled_closure(prefix, paths[name])
            assert actual == set(depend), {"source_only": sorted(set(depend) - actual), "module_only": sorted(actual - set(depend))}
        stale_path = paths["alternate"] / "Stale.lean"
        stale_path.write_bytes(stale_source)
        refused = run(prefix, paths["alternate"], "lean", ["-DwarningAsError=true", stale_path.name], check=False)
        assert refused.returncode != 0 and b"decide" in refused.stdout, (refused.stdout, refused.stderr)
        reduction = paths["first"] / "Reduction.lean"
        reduction.write_text("import Seed\n"
                             "theorem mustReduce : LRATDimacs.verify Seed.subject Seed.certificate = true := by rfl\n")
        not_reduced = run(prefix, paths["first"], "lean", ["-DwarningAsError=true", reduction.name], check=False)
        assert not_reduced.returncode != 0 and b"not definitionally equal" in not_reduced.stdout, not_reduced.stdout
        second_kernel = {}
        for name in ("first", "alternate", "rollback"):
            second_kernel[name] = replay_external(prefix, paths[name], prior_policy)
        assert second_kernel["first"] == second_kernel["rollback"]
        assert all(row["export_exit"] == 0 and row["validation"]["exit"] == 0 for row in second_kernel.values()), second_kernel
        assert second_kernel["first"]["export_sha256"] != second_kernel["alternate"]["export_sha256"]
        version = run(prefix, paths["first"], "lean", ["--version"]).stdout.decode().strip()

    runtime = tool_closure(prefix, tool_versions)
    dependencies = archive_closure(prefix, archive, set(depend) - set(MODULES), runtime)
    assert dependencies["archive_sha256"] == prior_archive_digest
    print(json.dumps({
        "baseline": PLAN["baseline"], "lean_version": version,
        "pinned_inputs": {"unit_sha256": sha256(historical).hexdigest(), "policy_sha256": sha256(prior_bytes).hexdigest(), "archive_pin_sha256": sha256(archive_pin).hexdigest(),
                          **{name: digest(HERE / name) for name in ("check.py", "Closure.lean", "protocol.json", "kernel-addendum.json")}},
        "independent_oracle": oracle, "exact_certificate": proof, "package": manifests,
        "source_import_graph": depend, "runtime": runtime, "archive": dependencies, "alternate_changed": changed,
        "stale_attempt": {"exit": refused.returncode, "stdout": refused.stdout.decode(), "stderr": refused.stderr.decode()},
        "external_kernel": second_kernel,
        "reduction_attempt": {"exit": not_reduced.returncode, "stdout": not_reduced.stdout.decode(),
                              "stderr": not_reduced.stderr.decode()},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
