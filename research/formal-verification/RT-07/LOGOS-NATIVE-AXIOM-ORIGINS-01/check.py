"""Audit the compiled Logos verdict roots and exact upstream native axiom origins."""

import argparse
from collections import Counter
import gzip
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
LEAN_SHA = "e8baaa71855a616dc351028f3ad2200051b0671f423a1696a100e809302d5550"
STANDARD = {"Classical.choice", "Quot.sound", "propext"}
NATIVE_NAME = re.compile(r"^_private\.(.+?)\.[0-9]+\..+\._native\.native_decide\.ax_[0-9]+_[0-9]+$")


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def invoke(command, cwd, **options):
    try:
        return subprocess.check_output(command, cwd=cwd, timeout=90, **options)
    except subprocess.CalledProcessError as error:
        raise RuntimeError(f"{command[0]} exited {error.returncode}: {error.output[:1500]!r}") from error


def prior(checkout):
    paths = [f'{PLAN["earlier_evidence"]}/{name}' for name in ("evidence.json", "rebuild-evidence.json")]
    blobs = []
    for path in paths:
        frozen = invoke(["git", "show", f'{PLAN["baseline"]}:{path}'], checkout)
        require(frozen == (checkout / path).read_bytes(), f"prior source changed: {path}")
        blobs.append(json.loads(frozen))
    return blobs


def configured_libraries(logos, lean):
    prefix = lean / "bin"
    require(digest(prefix / "lean") == LEAN_SHA, "Lean executable differs from the exact recorded version")
    require(PLAN["lean"] in invoke([prefix / "lean", "--version"], logos, text=True), "wrong Lean version")
    require(invoke(["git", "rev-parse", "HEAD"], logos, text=True).strip() == PLAN["logos"], "wrong Logos version")
    require(not invoke(["git", "status", "--short", "-uno"], logos), "tracked Logos source changed")
    verification = logos / "verification"
    manifest = json.loads((verification / "lake-manifest.json").read_bytes())
    mathlib, = [row["rev"] for row in manifest["packages"] if row["name"] == "mathlib"]
    require(mathlib == PLAN["mathlib"], "changed Mathlib in verification manifest")
    env = dict(os.environ, PATH=f"{prefix}:/usr/bin:/bin", LEAN_NUM_THREADS="1", LC_ALL="C")
    command = [prefix / "lake", "env", "printenv", "LEAN_PATH"]
    libraries = [Path(part).resolve() for part in invoke(command, verification, env=env, text=True).strip().split(os.pathsep)]
    require(any(path.is_dir() for path in libraries), "missing compiled dependency paths")
    env["LEAN_PATH"] = os.pathsep.join(map(str, libraries))
    return env, libraries


def combined_cpc(logos, destination):
    """Mirror the two cached packages under one import-only namespace."""
    for project in (logos / "verification", logos):
        source = project / ".lake/build/lib/lean"
        for material in source.rglob("*"):
            if material.is_file():
                selected = destination / material.relative_to(source)
                selected.parent.mkdir(parents=True, exist_ok=True)
                if not selected.exists():
                    selected.symlink_to(material)


def loaded_origins(logos, lean, env):
    command = [lean / "bin" / "lean", "-j1", "-DwarningAsError=true", "--json", HERE / "Origins.lean"]
    output = invoke(command, logos / "verification", env=env, text=True)
    result = {}
    for line in output.splitlines():
        console = json.loads(line)
        require(console["severity"] == "information", console)
        row = json.loads(console["data"])
        root = row["root"]
        require(root not in result, "duplicate root")
        declarations = {item["name"]: item for item in row["axioms"]}
        require(len(declarations) == len(row["axioms"]), "duplicate declarations")
        result[root] = declarations
    require(set(result) == set(PLAN["roots"]), "wrong resolved theorem roots")
    return result


def module_input(logos, libraries, module):
    relative = Path(*module.split("."))
    source_name = str(relative.with_suffix(".lean"))
    pinned = invoke(["git", "show", f'{PLAN["logos"]}:{source_name}'], logos)
    require(pinned == (logos / source_name).read_bytes(), f"module source differs: {source_name}")
    selected = next((directory / relative.with_suffix(".olean") for directory in libraries
                     if (directory / relative.with_suffix(".olean")).is_file()), None)
    require(selected is not None, f"missing loaded OLean: {module}")
    private = selected.with_suffix(".olean.private")
    require(private.is_file(), f"missing private compiled object: {module}")
    return {"module_source": source_name, "module_source_sha256": sha256(pinned).hexdigest(),
            "olean_sha256": digest(selected), "private_olean_sha256": digest(private)}


def audit(logos, libraries, closures, earlier):
    root, second = (closures[name] for name in PLAN["roots"])
    require(root == second, "comparison roots no longer share the same exact axiom declarations")
    expected = set(earlier["verdict_native_axioms"]) | STANDARD
    require(set(root) == expected, "exact axiom roster differs from earlier kernel report")
    origins = Counter()
    shapes = Counter()
    for name, row in root.items():
        if name in STANDARD:
            continue
        encoded = NATIVE_NAME.fullmatch(name)
        require(encoded and encoded[1] == row["module"], f"wrong origin: {name}")
        origins[row["module"]] += 1
        shapes[row["proposition_shape"]] += 1
    module_records = {}
    for module, count in sorted(origins.items()):
        module_records[module] = module_input(logos, libraries, module) | {"native_axioms": count}
    return root, module_records, dict(shapes)


def exact_ledger_match(candidate, retained):
    """Compare archive identities without granting any release authority."""
    return candidate == retained


def controls(declarations, exact_api_digest, by_module):
    names = set(declarations)
    native = sorted(names - STANDARD)
    retained = {"api": exact_api_digest, "declarations": declarations, "modules": by_module}
    one = native[0]
    old = declarations[one]
    foreign = next(module for module in by_module if module != old["module"])
    variants = {
        "withheld_native": retained | {"declarations": {name: as_record for name, as_record in declarations.items()
                                                      if name != one}},
        "changed_attribution": retained | {"declarations": declarations | {one: old | {"module": foreign}}},
        "changed_api_digest": retained | {"api": "0" * 64},
    }
    matrix = {name: exact_ledger_match(candidate, retained) for name, candidate in variants.items()}
    require(not any(matrix.values()), "archival identity control admitted")
    require(not names <= STANDARD and exact_ledger_match(retained, retained), "policy classifications disagree")
    return {"strict_standard_only": False, "exact_archive_identity_match": True,
            "exact_archive_controls": matrix, "selected_control_axiom": one}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "logos", "lean", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    checkout, logos, lean, output = (getattr(args, name).resolve() for name in ("checkout", "logos", "lean", "output"))
    earlier, build = prior(checkout)
    env, libraries = configured_libraries(logos, lean)
    with TemporaryDirectory(prefix="llmlang-logos-native-origin-") as directory:
        combined = Path(directory) / "compiled"
        combined_cpc(logos, combined)
        libraries = [combined, *libraries]
        env["LEAN_PATH"] = os.pathsep.join(map(str, libraries))
        api = module_input(logos, libraries, "Cpc.ApiCorrect")
        require(api["olean_sha256"] == build["api_correct_olean_sha256"]
                and api["module_source_sha256"] == build["api_correct_source_sha256"], "API artifact changed")
        roots = loaded_origins(logos, lean, env)
        declarations, by_module, shapes = audit(logos, libraries, roots, earlier)
    findings = controls(declarations, api["olean_sha256"], by_module)
    raw = json.dumps({"baseline": PLAN["baseline"], "roots": PLAN["roots"], "declarations": declarations,
                      "module_inputs": by_module, "compiled_api": api},
                     indent=2, sort_keys=True).encode() + b"\n"
    archive = gzip.compress(raw, mtime=0)
    output.mkdir(exist_ok=True)
    (output / "origins.json.gz").write_bytes(archive)
    compact = {"baseline": PLAN["baseline"], "roots": PLAN["roots"], "standard": sorted(STANDARD),
               "native_count": len(declarations) - len(STANDARD), "native_unsafe_count":
                   sum(row["is_unsafe"] for key, row in declarations.items() if key not in STANDARD),
               "origin_count": len(by_module), "native_proposition_shapes": shapes,
               "largest_origin_modules": sorted(((name, row["native_axioms"]) for name, row in by_module.items()),
                                                key=lambda pair: (-pair[1], pair[0]))[:10],
               "compiled_api": api, "policies": findings, "raw_sha256": sha256(raw).hexdigest(),
               "archive_sha256": sha256(archive).hexdigest(), "lean_sha256": LEAN_SHA,
               "lean_program_sha256": digest(HERE / "Origins.lean"), "protocol_sha256": digest(HERE / "protocol.json"),
               "runner_sha256": digest(Path(__file__))}
    (output / "summary.json").write_text(json.dumps(compact, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
