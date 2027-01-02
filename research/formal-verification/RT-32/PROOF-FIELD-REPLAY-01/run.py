"""Compare exact proof applicability with fresh Lean checks after single-field edits."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

BASE = {
    "source": {"addend": 1, "spelling": "return"},
    "contract": {"increment": 1, "events": ["acquire", "write", "release"], "lease": "released"},
    "binding": {"name": "provider-v1", "addend": 1},
    "assumption": 9,
    "renderer": 1,
    "verifier": "initial",
    "effects": ["acquire", "write", "release"],
    "ownership": "released",
    "target": "linux-x86_64",
    "profile": "checked-i64",
    "registry": 1,
    "environment": "abi-v1",
    "provenance": "original review",
}
MUTATIONS = {
    "source": {"addend": 2, "spelling": "return"},
    "contract": {"increment": 2, "events": ["acquire", "write", "release"], "lease": "released"},
    "binding": {"name": "provider-v2", "addend": 2},
    "assumption": 10,
    "renderer": 2,
    "verifier": "alternate",
    "effects": ["acquire", "release", "write"],
    "ownership": "retained",
    "target": "linux-aarch64",
    "profile": "checked-wide-int",
    "registry": 2,
    "environment": "abi-v2",
    "provenance": "source reviewed twice",
}
SOURCE_ONLY = {"addend": 1, "spelling": "tail value"}
CODES = {"acquire": 1, "write": 2, "release": 3}
SUBJECT_FIELDS = tuple(key for key in BASE if key != "provenance")


def digest(data):
    """Identify a deterministic encoding or a complete tool executable."""
    blob = data if isinstance(data, bytes) else json.dumps(data, sort_keys=True, separators=(",", ":")).encode()
    return sha256(blob).hexdigest()


def declarative_source(subject):
    """Render one exact Lean proposition and public observation for the fixture."""
    source = subject["source"]
    provider = subject["binding"]
    actual = source["addend"] + provider["addend"] - 1
    expected = subject["contract"]["increment"]
    first = [CODES[key] for key in subject["effects"]]
    second = [CODES[key] for key in subject["contract"]["events"]]
    actual_release = subject["ownership"] == "released"
    expected_release = subject["contract"]["lease"] == "released"
    # The model bound comes from the admitted numeric profile. The target, registry and
    # ABI fields constrain interpretation outside the mathematical kernel proposition.
    bound = 9 if subject["profile"] == "checked-i64" else 15
    premises = subject["assumption"]
    text = (f"def run (n : Nat) := (n + {actual}, {first}, {str(actual_release).lower()})\n"
            f"theorem observed (n : Nat) (hn : n ≤ {premises}) :\n"
            f"    run n = (n + {expected}, {second}, {str(expected_release).lower()}) ∧ n ≤ {bound} := by\n"
            "  constructor\n"
            "  · rfl\n")
    if subject["renderer"] == 1:
        text += "  · omega\n"
    else:
        text += "  · exact (show n ≤ " + str(bound) + " from by omega)\n"
    return text + "#print axioms observed\n"


def oracle(subject):
    """Predict the checked proposition by enumerating the stated finite mathematical range."""
    source = subject["source"]
    provider = subject["binding"]
    contract = subject["contract"]
    bound = {"checked-i64": 9, "checked-wide-int": 15}[subject["profile"]]
    for value in range(subject["assumption"] + 1):
        local = value + source["addend"]
        combined = local + provider["addend"] - 1
        if (combined != value + contract["increment"] or value > bound
                or subject["effects"] != contract["events"] or subject["ownership"] != contract["lease"]):
            return False
    return True


def fresh(binary, directory, fixture, subject):
    """Run the pinned Lean executable after writing the exact named theorem text."""
    text = declarative_source(subject)
    directory.mkdir()
    source = directory / "Receipt.lean"
    source.write_text(text)
    run = subprocess.run([str(binary), str(source)], capture_output=True, text=True, timeout=20, check=False)
    actual = run.returncode == 0
    assert actual == oracle(subject), (fixture, run.stdout)
    if actual:
        assert "sorryAx" not in run.stdout and "'observed'" in run.stdout, run.stdout
        details = run.stdout.strip()
    else:
        assert "error:" in run.stdout, run.stdout + run.stderr
        details = "kernel refused the changed proposition proof"
    return {"fresh": actual, "input_check": oracle(subject), "rendered_sha256": digest(text.encode()),
            "axioms_or_disposition": details}


def identity(subject, versions, fields):
    """Bind exact candidate evidence fields to the selected checker release."""
    values = {key: subject[key] for key in fields}
    if "verifier" in fields:
        values["verifier"] = versions[subject["verifier"]]["version"]
    return digest(values)


def main():
    """Replay all one-field edits with an independent policy and checked source oracle."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("initial", type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("alternate", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    versions = {key: {"version": subprocess.check_output([str(path), "--version"], text=True).strip(),
                      "launcher_sha256": digest(path.read_bytes())}
                for key, path in vars(args).items()}
    assert versions["initial"]["version"] != versions["alternate"]["version"]
    fixture = {"baseline": BASE, **{key: BASE | {key: value} for key, value in MUTATIONS.items()},
               "source_spelling_only": BASE | {"source": SOURCE_ONLY}}
    receipts = {}
    base_keys = {"exact": identity(BASE, versions, SUBJECT_FIELDS),
                 "source_and_contract": identity(BASE, versions, ("source", "contract"))}
    with TemporaryDirectory(prefix="llmlang-replay-proof-fields-") as scratch:
        for key, subject in fixture.items():
            binary = getattr(args, subject["verifier"])
            result = fresh(binary, Path(scratch) / key, key, subject)
            exact = identity(subject, versions, SUBJECT_FIELDS)
            reduced = identity(subject, versions, ("source", "contract"))
            assert (exact == base_keys["exact"]) == (key in ("baseline", "provenance"))
            result.update({"changed_field": "source" if key == "source_spelling_only" else key,
                           "exact_hit": exact == base_keys["exact"],
                           "source_contract_hit": reduced == base_keys["source_and_contract"],
                           "closure_digest": exact})
            receipts[key] = result
    false = sorted(key for key, value in receipts.items() if value["source_contract_hit"] and not value["fresh"])
    assert false == ["assumption", "binding", "effects", "ownership"]
    assert receipts["source_spelling_only"]["rendered_sha256"] == receipts["baseline"]["rendered_sha256"]
    print(json.dumps({
        "python": platform.python_version(), "versions": versions, "base": BASE, "mutations": MUTATIONS,
        "source_spelling_control": SOURCE_ONLY, "runner_sha256": digest(Path(__file__).read_bytes()),
        "false_hits_on_refuted_claim": false, "receipts": receipts,
    }, indent=2))


if __name__ == "__main__":
    main()
