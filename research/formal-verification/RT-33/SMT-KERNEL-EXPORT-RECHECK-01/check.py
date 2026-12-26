"""Rebuild one affine checker fixture and replay selected proofs in a second kernel."""

from argparse import ArgumentParser
from hashlib import file_digest, sha256
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "LINEAR-CERTIFICATE-BINDING-01"
SOURCE_REVISION = "9681fe4440fd0113485a8b3e98f682af66f91681"
SOURCE_DIGEST = "fffe22058cb00d213f117442e53f506c27cb6f1089215e29078a4a448d7d391a"
TOOLS = {
    "lean": "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00",
    "leanchecker": "2b2ff08805ace61c935b023f8114ac3f7f1d3bc79cb4e8c47ef7801a5af58798",
    "leanexport": "8298d4412a1f8986b5dbfd1d9925211778d8d320fc47b72040c8fdfdd5b603d5",
    "nanoda_bin": "8241c5e6baa29490aa118d382f97961b208ae730fdb96545c2abed74c9ece5a8",
}
CONFIG = {
    "use_stdin": True,
    "permitted_axioms": ["Classical.choice", "Quot.sound", "propext"],
    "unpermitted_axiom_hard_error": True,
    "nat_extension": True,
    "string_extension": True,
    "print_success_message": True,
}
ROOTS = {
    "Qualification.checked": set(CONFIG["permitted_axioms"]),
    "Qualification.direct": {"Quot.sound", "propext"},
    "Qualification.reported": set(CONFIG["permitted_axioms"]) | {"Qualification.checkerReport"},
}
MAX_EXPORT = 6291456


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def summary(result):
    return {"exit": result.returncode, "stdout": result.stdout.decode(), "stderr": result.stderr.decode()}


def inventory(data, root):
    """Read names and axiom declarations from a selected Lean export, leaving term checking to Nanoda."""
    header, *rows = data.splitlines()
    metadata = json.loads(header)["meta"]
    require(metadata["format"]["version"] == "3.1.0"
            and metadata["lean"]["githash"] == "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9",
            "unexpected exporter provenance")
    names = {0: ""}
    axioms = set()
    has_root = False
    for row in rows:
        record = json.loads(row)
        if "in" in record:
            part = record.get("str") or record["num"]
            parent = names[part["pre"]]
            local = str(part.get("str", part.get("num")))
            names[record["in"]] = f"{parent}.{local}" if parent else local
        elif "axiom" in record:
            axioms.add(names[record["axiom"]["name"]])
        elif "thm" in record and names[record["thm"]["name"]] == root:
            has_root = True
    require(has_root and axioms == ROOTS[root], f"unexpected theorem root or axiom closure in {root}")
    return {"sha256": digest(data), "bytes": len(data), "lines": len(rows) + 1,
            "axioms": sorted(axioms), "metadata": metadata}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("bin", type=Path, help="directory containing all four pinned tools")
    args = parser.parse_args()
    tool_directory = args.bin.resolve()
    for name, expected_hash in TOOLS.items():
        with (tool_directory / name).open("rb") as binary:
            require(file_digest(binary, "sha256").hexdigest() == expected_hash,
                    f"tool fingerprint differs for {name}")

    prior_module = (PRIOR / "LinearCertificate.lean").read_bytes()
    require(digest(prior_module) == SOURCE_DIGEST, "original checker source differs")
    prior = json.loads((PRIOR / "evidence.json").read_bytes())["case_results"]["direct"]
    query = json.loads(prior["expected_query"])
    wire = json.loads(prior["certificate_wire"])
    require(query == {"context": "base", "polarity": "satisfiability",
                      "profile": "non-strict-two-real-variables/v1",
                      "rows": [[1, 0, 1], [0, 1, 2], [-1, -1, -4]]}
            and wire == {"rule": "nonnegative-combination/v1", "subject": query,
                         "weights": [1, 1, 1]}
            and prior["disposition"] == "checked_unsat", "prior typed case differs")
    fixture = (HERE / "Qualification.lean").read_bytes()
    require('⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩'.encode() in fixture
            and "⟨subject, [1, 1, 1]⟩".encode() in fixture, "fixture subject differs")
    with TemporaryDirectory(prefix="llmlang-export-recheck-") as directory:
        work = Path(directory)
        env = {"PATH": f"{tool_directory}:/usr/bin:/bin", "LC_ALL": "C", "LEAN_PATH": str(work)}

        def run(tool, arguments, data=None):
            return subprocess.run([tool_directory / tool, *arguments], env=env, cwd=work,
                                  input=data, capture_output=True, timeout=45, check=False)

        def compile_module(module, source):
            (work / f"{module}.lean").write_bytes(source)
            build = run("lean", ["-DwarningAsError=true", "-o", f"{module}.olean", f"{module}.lean"])
            require(build.returncode == 0 and not build.stderr, f"Lean build failed: {build.stdout}")
            artifact = (work / f"{module}.olean").read_bytes()
            return {"source_sha256": digest(source), "olean_sha256": digest(artifact),
                    "olean_bytes": len(artifact), "build": summary(build)}

        modules = {"LinearCertificate": compile_module("LinearCertificate", prior_module),
                   "Qualification": compile_module("Qualification", fixture)}
        for root, expected in ROOTS.items():
            prefix = f"'{root}' depends on axioms: ["
            rows = [row for row in modules["Qualification"]["build"]["stdout"].splitlines()
                    if row.startswith(prefix) and row.endswith("]")]
            require(len(rows) == 1, f"missing Lean axiom report for {root}")
            leaf_names = rows[0][len(prefix):-1].split(", ")
            reported = {"Qualification.checkerReport" if name == "checkerReport" else name
                        for name in leaf_names}
            require(reported == expected, f"Lean axiom report differs for {root}")
        serialized_replays = {}
        for module in modules:
            serialized = run("leanchecker", ["--verbose", module])
            require(serialized.returncode == 0 and not serialized.stderr,
                    f"serialized replay failed: {summary(serialized)}")
            serialized_replays[module] = summary(serialized)

        results = {}
        (work / "strict.json").write_text(json.dumps(CONFIG))
        restricted = {**CONFIG, "permitted_axioms": ["Classical.choice", "propext"]}
        (work / "restricted.json").write_text(json.dumps(restricted))
        for root in ROOTS:
            export = run("leanexport", ["Qualification", "--", root])
            require(export.returncode == 0 and not export.stderr and len(export.stdout) <= MAX_EXPORT,
                    f"export failed or size differs for {root}")
            observation = inventory(export.stdout, root)
            checked = run("nanoda_bin", ["strict.json"], export.stdout)
            if root == "Qualification.reported":
                require(checked.returncode == 1
                        and b'unpermitted axiom "Qualification.checkerReport"' in checked.stderr,
                        "unexpected checker-report axiom disposition")
            else:
                require(checked.returncode == 0 and not checked.stderr
                        and b"with no typechecker errors" in checked.stdout,
                        f"independent replay failed for {root}")
            observation["strict_nanoda"] = summary(checked)
            if root == "Qualification.checked":
                refused = run("nanoda_bin", ["restricted.json"], export.stdout)
                require(refused.returncode == 1 and b'unpermitted axiom "Quot.sound"' in refused.stderr,
                        "unexpected opinion on removed declared axiom")
                observation["restricted_nanoda"] = summary(refused)
            results[root] = observation

        versions = {"lean": summary(run("lean", ["--version"]))["stdout"].splitlines()[0],
                    "nanoda_bin": summary(run("nanoda_bin", ["--help"]))["stdout"].splitlines()[0]}
    print(json.dumps({
        "python": platform.python_version(), "tool_sha256": TOOLS, "versions": versions,
        "checker_source_revision": SOURCE_REVISION, "exact_prior_case": prior,
        "built_modules": modules, "leanchecker_module_replay": serialized_replays,
        "strict_config": CONFIG, "restricted_config": restricted, "root_exports": results,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
