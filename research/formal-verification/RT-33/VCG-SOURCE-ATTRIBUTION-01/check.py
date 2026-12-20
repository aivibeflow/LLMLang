"""Bind exact symbolic paths and terminal tags to the stored scalar source."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "9c52e00cfcb85239e0088af1a00fcd66e69cfcc7"
PRODUCER = HERE.parent / "NATIVE-VCG-SYMBOLIC-PATHS-01/evidence.json"
VIR = HERE.parent / "NATIVE-VIR-SPG-01/evidence.json"
ADMISSION = HERE.parent / "VIR-SUBJECT-BINDING-01/evidence.json"
TRANSFORMERS = HERE.parent / "NATIVE-VCG-TRANSFORMERS-01/evidence.json"


def exact(path):
    """Read the exact pinned prior evidence rather than a later working interpretation."""
    data = path.read_bytes()
    assert data == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return data


def digest(item):
    """Bind the complete attributed artifact deterministically."""
    return sha256(json.dumps(item, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def origin(source, span, expected, role):
    """Check the exact half-open byte interval selected by the stored scalar source decoder."""
    start, stop = span
    assert source.isascii() and 0 <= start < stop <= len(source)
    text = source.encode()[start:stop].decode()
    assert text == expected, (source, span, text, expected)
    return {"span": span, "source": text, "role": role}


def paths(node, source, guards=(), origins=()):
    """Reconstruct the typed guard and terminal roles from the checked stored projection."""
    kind = node["kind"]
    if kind == "branch":
        comparison = node["predicate"]
        operator = comparison["comparison"]
        value = comparison["limit_i64"]
        span = origin(source, comparison["range"], f"{operator} {value}", "comparison")
        term = [{"<": "lt", "==": "eq"}[operator], "input", ["literal", value]]
        for arm, choice in (("yes", True), ("no", False)):
            yield from paths(node[arm], source, (*guards, [term, choice]), (*origins, span | {"expected": choice}))
        return
    if kind == "return":
        span = origin(source, node["range"], "n", "return")
        yield {"path": {"guard": list(guards), "exit": ["returned", "input"], "cell": "entry_cell"},
               "guard_sources": list(origins), "terminal_source": span}
        return
    assert kind == "checked-add-return"
    value = node["rhs_i64"]
    term = ["add", "input", ["literal", value]]
    span = origin(source, node["range"], f"n + {value}", "checked-add")
    for checked, exit, cell, role in (
        (True, ["returned", term], term, "return-after-check"),
        (False, "overflow", "entry_cell", "arithmetic-overflow"),
    ):
        yield {"path": {"guard": [*guards, [["i64", term], checked]], "exit": exit, "cell": cell},
               "guard_sources": [*origins, span | {"expected": checked}],
               "terminal_source": span | {"role": role}}


def validate(expected, candidate):
    """Keep exact subject and typed path agreement separate from source attribution."""
    if candidate["binding"] != expected["binding"]:
        return "subject-binding"
    if [item["path"] for item in candidate["paths"]] != [item["path"] for item in expected["paths"]]:
        return "path-family"
    if candidate["paths"] != expected["paths"]:
        return "source-attribution"
    return "checked"


def controls(exact_artifacts):
    """Detect a dropped obligation, altered role, wrong origin and substituted subject."""
    expected = exact_artifacts["guarded"]
    choices = {key: deepcopy(expected) for key in ("omit-overflow", "moved-range", "wrong-role", "wrong-subject")}
    choices["omit-overflow"]["paths"].pop()
    choices["moved-range"]["paths"][0]["guard_sources"][0]["span"] = [0, 2]
    choices["wrong-role"]["paths"][-1]["terminal_source"]["role"] = "return-after-check"
    choices["wrong-subject"]["binding"] = exact_artifacts["increment"]["binding"]
    findings = {}
    for name, wanted in (("omit-overflow", "path-family"), ("moved-range", "source-attribution"),
                         ("wrong-role", "source-attribution"), ("wrong-subject", "subject-binding")):
        observed = validate(expected, choices[name])
        assert observed == wanted
        findings[name] = {"artifact_digest": digest(choices[name]), "disposition": observed}
    return findings


def main():
    """Check all actual emitted stored-source paths and preserve their exact attribution."""
    frozen = {str(path.relative_to(ROOT)): exact(path) for path in (PRODUCER, VIR, ADMISSION, TRANSFORMERS)}
    producer, vir, admission, _ = map(json.loads, frozen.values())
    symbolic = {row["case"]: row for row in producer["emitted"] if row["case"].startswith("stored-")}
    attributed = {}
    for name, subject in vir["subjects"].items():
        if name == "division":
            assert symbolic["stored-division"] == {"case": "stored-division", "refused": True}
            continue
        envelope = subject["binding"]
        bound = envelope["binding"]
        assert admission["verified_subjects"][name] == subject["identity"]
        assert digest(envelope) == subject["identity"]
        rows = list(paths(envelope["program"], bound["source"]))
        emitted = symbolic[f"stored-{name}"]["paths"]
        assert [row["path"] for row in rows] == emitted
        binding = {"vir_identity": subject["identity"], "source_digest": bound["source_sha256"],
                   "identities": bound["identities"], "target": bound["target"]}
        artifact = {"binding": binding, "paths": [row | {"path": path}
                                                   for row, path in zip(rows, emitted, strict=True)]}
        assert validate({"binding": binding, "paths": rows}, artifact) == "checked"
        attributed[name] = artifact
    assert sum(len(artifact["paths"]) for artifact in attributed.values()) == 8
    print(json.dumps({
        "revision": PIN, "python": platform.python_version(), "path_count": 8, "division_refused": True,
        "source_receipts": {key: sha256(raw).hexdigest() for key, raw in frozen.items()},
        "attributed": attributed, "replay_controls": controls(attributed),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
