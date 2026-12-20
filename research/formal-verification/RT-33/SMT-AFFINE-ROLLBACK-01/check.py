"""Rebuild and recover a pinned affine proof package under a retained Lean profile."""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile
from tempfile import TemporaryDirectory

import zstandard

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
ROOT = "Qualification.checked"
COMMITS = {
    "4.34.0": "293d5d0c0c3f3dded4688b3ccd6a33939ac5102b",
    "4.36.0": "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9",
}


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def selected_release(cache, version):
    prefix = cache / f"lean-{version}-linux"
    archive = Path(str(prefix) + ".tar.zst")
    names = set(PLAN["archive_members"])
    installed = {name: digest(prefix / name) for name in sorted(names)}
    scanned = {}
    with archive.open("rb") as compressed:
        with zstandard.ZstdDecompressor().stream_reader(compressed) as stream:
            with tarfile.open(fileobj=stream, mode="r|") as tar:
                for item in tar:
                    path = Path(item.name)
                    if not path.parts or path.parts[0] != prefix.name:
                        continue
                    name = str(Path(*path.parts[1:]))
                    if name in names:
                        require(item.isfile() and name not in scanned, "non-regular or repeated release member")
                        with tar.extractfile(item) as payload:
                            scanned[name] = file_digest(payload, "sha256").hexdigest()
                        if scanned.keys() == names:
                            break
    require(scanned == installed, f"installed provenance differs: {version}")
    return prefix, {"archive_sha256": digest(archive), "selected_members_sha256": installed}


def pinned(checkout, previous):
    paths = {"LinearCertificate.lean": PLAN["unchanged_checker"]}
    for name in ("Qualification.lean", "evidence.json"):
        paths[name] = f'{PLAN["source_directory"]}/{name}'
    sources = {}
    for name, relative in paths.items():
        frozen = subprocess.check_output(["git", "-C", checkout, "show", f'{PLAN["baseline"]}:{relative}'])
        require(frozen == (checkout / relative).read_bytes(), f"baseline differs: {relative}")
        sources[name] = frozen
    require(previous == json.loads(sources.pop("evidence.json")), "prior ledger differs")
    for name, source in sources.items():
        module = name.removesuffix(".lean")
        require(sha256(source).hexdigest() == previous["built_modules"][module]["source_sha256"],
                f"unqualified source: {name}")
    return sources


def run(prefix, cwd, program, args, stdin=None, fails=False):
    env = {"PATH": f"{prefix / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LEAN_PATH": str(cwd)}
    completed = subprocess.run([prefix / "bin" / program, *args], env=env, cwd=cwd, input=stdin,
                               capture_output=True, timeout=45)
    if not fails:
        require(completed.returncode == 0 and not completed.stderr,
                f"{program}: {completed.returncode} {completed.stdout!r} {completed.stderr!r}")
    return completed


def manifest(work):
    return {path.name: digest(path) for path in sorted(work.glob("*.olean"))}


def component_build(prefix, version, work, sources):
    work.mkdir()
    require(not any(work.iterdir()), "dirty package work directory")
    build = {}
    for name, source in sources.items():
        path = work / name
        path.write_bytes(source)
        module = path.stem
        report = run(prefix, work, "lean", ["-DwarningAsError=true", "-o", f"{module}.olean", name])
        replay = run(prefix, work, "leanchecker", ["--verbose", module])
        expected = f"replaying {module}"
        require(expected in replay.stdout.decode(), f"replay did not identify {module}")
        dependencies = run(prefix, work, "lean", ["--deps", name]).stdout.decode().splitlines()
        normalized = {}
        for item in dependencies:
            dependency = Path(item)
            if dependency.is_relative_to(work):
                relative = "package/" + str(dependency.relative_to(work))
            elif dependency.is_relative_to(prefix):
                relative = "release/" + str(dependency.relative_to(prefix))
            else:
                raise ValueError(f"unaccounted direct import {item}")
            normalized[relative] = digest(dependency)
        build[module] = {"source_sha256": digest(path), "build_stdout": report.stdout.decode(),
                         "olean_sha256": digest(work / f"{module}.olean"),
                         "direct_dependencies": normalized,
                         "serialized_replay": replay.stdout.decode()}
    actual_version = run(prefix, work, "lean", ["--version"]).stdout.decode().strip()
    require(COMMITS[version] in actual_version, "unexpected release version")
    return {"profile_version": actual_version, "modules": build, "manifest": manifest(work)}


def retained_root(prefix, work, build, previous):
    for module, row in build["modules"].items():
        require(row["olean_sha256"] == previous["built_modules"][module]["olean_sha256"],
                f"retained serialized package drifted at {module}")
    binaries = {name: digest(prefix / "bin" / name) for name in ("lean", "leanchecker", "leanexport", "nanoda_bin")}
    require(binaries == previous["tool_sha256"], "prior qualification tool identity changed")
    exact = run(prefix, work, "leanexport", ["Qualification", "--", ROOT]).stdout
    digest_export = sha256(exact).hexdigest()
    expected = previous["root_exports"][ROOT]
    require(digest_export == expected["sha256"], "retained qualified root changed")
    (work / "strict.json").write_text(json.dumps(previous["strict_config"]))
    checked = run(prefix, work, "nanoda_bin", ["strict.json"], exact)
    require(checked.stdout.decode() == expected["strict_nanoda"]["stdout"], "independent replay changed")
    return {"root": ROOT, "export_bytes": len(exact), "export_sha256": digest_export,
            "strict_config": previous["strict_config"], "independent_checker_stdout": checked.stdout.decode(),
            "exact_prior_tools": binaries}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("tool_cache", type=Path)
    args = parser.parse_args()
    checkout, cache = args.checkout.resolve(), args.tool_cache.resolve()
    previous = json.loads((checkout / PLAN["source_directory"] / "evidence.json").read_bytes())
    sources = pinned(checkout, previous)
    old, old_archive = selected_release(cache, "4.34.0")
    retained, retained_archive = selected_release(cache, "4.36.0")
    with TemporaryDirectory(prefix="llmlang-affine-rollback-") as temporary:
        root = Path(temporary)
        first = root / "retained"
        alternate = root / "alternate"
        rollback = root / "rollback"
        a = component_build(retained, "4.36.0", first, sources)
        first_evidence = retained_root(retained, first, a, previous)
        b = component_build(old, "4.34.0", alternate, sources)
        require(a["manifest"] != b["manifest"], "alternate profile did not distinguish package identity")
        mixed = root / "mixed"
        mixed.mkdir()
        shutil.copyfile(first / "Qualification.olean", mixed / "Qualification.olean")
        shutil.copyfile(alternate / "LinearCertificate.olean", mixed / "LinearCertificate.olean")
        (mixed / "Qualification.lean").write_bytes(sources["Qualification.lean"])
        before = manifest(mixed)
        require(before != a["manifest"] and before != b["manifest"], "mixed package satisfied a profile")
        response = run(retained, mixed, "lean", ["Qualification.lean"], fails=True)
        observed = {"manifest": before, "exact_package_match": False, "exit": response.returncode,
                    "stdout": response.stdout.decode().replace(str(mixed), "<mixed>"),
                    "stderr": response.stderr.decode().replace(str(mixed), "<mixed>")}
        require(before == manifest(mixed), "import check changed its inputs")
        c = component_build(retained, "4.36.0", rollback, sources)
        rollback_evidence = retained_root(retained, rollback, c, previous)
        require(c == a and rollback_evidence == first_evidence, "clean rollback changed package or proof")
    print(json.dumps({"baseline": PLAN["baseline"], "python": platform.python_version(),
                      "zstandard": zstandard.__version__, "runner_sha256": digest(Path(__file__)),
                      "protocol_sha256": digest(HERE / "protocol.json"), "prior_receipt_sha256":
                          digest(checkout / PLAN["source_directory"] / "evidence.json"),
                      "releases": {"4.34.0": old_archive, "4.36.0": retained_archive},
                      "clean_builds": {"retained": a, "alternate": b, "rollback": c},
                      "retained_qualification": first_evidence, "mixed_profile": observed},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
