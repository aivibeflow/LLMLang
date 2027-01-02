"""Check independent JSON, CBOR and digest vectors for an outer package envelope."""

import argparse
from hashlib import sha256, sha3_256
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

import cbor2

HERE = Path(__file__).resolve().parent
FIELDS = {"name", "version", "os", "arch", "root", "dependencies"}
PAIR = {
    ("x86_64", "linux"), ("aarch64", "linux"), ("i686", "linux"), ("x86_64", "windows"),
    ("aarch64", "windows"), ("aarch64", "macos"), ("x86_64", "macos"),
}
NAME = r"[a-z][a-z0-9_]*"
VERSION = r"[0-9]+(?:\.[0-9]+)*"


def matches(value, regex):
    """Apply the bounded ASCII value grammar without numeric coercion."""
    return type(value) is str and len(value) < 256 and re.fullmatch(regex, value) is not None


def admitted(row):
    """Check a synthetic package distribution envelope against exact pin rules."""
    return (set(row) == FIELDS and matches(row["name"], NAME) and matches(row["version"], VERSION)
            and type(row["arch"]) is str and type(row["os"]) is str
            and (row["arch"], row["os"]) in PAIR and matches(row["root"], r"[0-9a-f]{64}")
            and type(row["dependencies"]) is dict and len(row["dependencies"]) < 256
            and all(matches(k, NAME) and matches(v, VERSION) for k, v in row["dependencies"].items()))


def vectors(fmt, body):
    """Hash canonical bytes under their candidate envelope and encoding domain."""
    preimage = b"llmlang.research.distribution/1\0" + fmt.encode("ascii") + b"\0" + body
    return {"bytes": body.hex(), "sha256": sha256(preimage).hexdigest(), "sha3_256": sha3_256(preimage).hexdigest()}


def expected(row):
    """Serialize only admitted values through two independent Python libraries."""
    if not admitted(row):
        return {"admitted": False}
    raw = json.dumps(row, separators=(",", ":"), sort_keys=True).encode("ascii")
    cbor = cbor2.dumps(row, canonical=True)
    assert json.loads(raw) == cbor2.loads(cbor) == row
    return {"admitted": True, "json": vectors("json", raw), "cbor": vectors("cbor", cbor)}


def inputs():
    """Change one pin or target at a time and include ambiguous input controls."""
    baseline = {"name": "widget", "version": "1", "os": "linux", "arch": "x86_64",
                "root": sha256(b"research fixture package root").hexdigest(), "dependencies": {}}
    pinned = baseline | {"dependencies": {"long_dependency_package_a": "12.0", "lib": "00.4"}}
    return {
        "base": baseline,
        "target_only": baseline | {"os": "windows"},
        "with_dependencies": pinned,
        "reordered_keys_and_dependencies": dict(reversed(list((pinned | {
            "dependencies": dict(reversed(list(pinned["dependencies"].items())))
        }).items()))),
        "version_lexeme_changed": pinned | {"version": "01"},
        "dependency_lexeme_changed": pinned | {"dependencies": pinned["dependencies"] | {"lib": "0.4"}},
        "large_dependency_map": baseline | {"dependencies": {f"lib_{i}": str(i) for i in range(24)}},
        "different_root": pinned | {"root": sha256(b"other research fixture package root").hexdigest()},
        "wrong_target_pair": baseline | {"arch": "i686", "os": "windows"},
        "target_alias": baseline | {"arch": "amd64"},
        "target_as_array": baseline | {"arch": ["x86_64"]},
        "version_as_integer": baseline | {"version": 1},
        "dependency_as_array": baseline | {"dependencies": ["lib", "1"]},
        "dependency_as_range": baseline | {"dependencies": {"lib": ">=1"}},
        "dependency_as_latest": baseline | {"dependencies": {"lib": "latest"}},
        "version_too_long": baseline | {"version": "1" * 256},
        "too_many_dependencies": baseline | {"dependencies": {f"lib_{i}": "1" for i in range(256)}},
        "root_upper_case": baseline | {"root": baseline["root"].upper()},
        "root_with_prefix": baseline | {"root": "sha256:" + baseline["root"]},
        "extra_field": baseline | {"latest": True},
        "missing_root": {name: value for name, value in baseline.items() if name != "root"},
    }


def main():
    """Run both implementations and compare all exact bytes and hashes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--go", required=True, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    cases = inputs()
    with TemporaryDirectory(prefix="llmlang-envelope-") as folder:
        work = Path(folder)
        env = {**os.environ, "GOENV": "off", "GOTOOLCHAIN": "local", "GOPROXY": "off"}
        env.setdefault("GOCACHE", str(work / "go-cache"))
        executable = work / "independent"
        subprocess.run([args.go, "build", "-trimpath", "-o", executable, HERE / "independent.go"],
                       cwd=work, env=env, check=True, timeout=150)
        rows = subprocess.check_output([executable], input="\n".join(json.dumps(row) for row in cases.values()),
                                       text=True, timeout=10).splitlines()
    assert len(rows) == len(cases)
    results = {name: {"input": fields, "outcome": json.loads(row)}
               for (name, fields), row in zip(cases.items(), rows, strict=True)}
    for name, row in results.items():
        assert row["outcome"] == expected(row["input"]), name
    admitted_rows = {name: row["outcome"] for name, row in results.items() if row["outcome"]["admitted"]}
    duplicate = admitted_rows.pop("reordered_keys_and_dependencies")
    assert duplicate == admitted_rows["with_dependencies"]
    for fmt in ("json", "cbor"):
        for algorithm in ("sha256", "sha3_256"):
            assert len({row[fmt][algorithm] for row in admitted_rows.values()}) == len(admitted_rows)
    print(json.dumps({
        "python": platform.python_version(), "cbor2": version("cbor2"),
        "go": subprocess.check_output([args.go, "version"], text=True).strip(),
        "sources_sha256": {path.name: sha256(path.read_bytes()).hexdigest()
                           for path in (Path(__file__), HERE / "independent.go")},
        "results": results,
    }, indent=2))


if __name__ == "__main__":
    main()
