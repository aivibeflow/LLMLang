"""Attribute the archived 4.34 native obligations to the pinned Lean source."""
from collections import Counter, defaultdict
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
LOGOS = "cf18742973861b3718d04c5f25775448098ff474"
ARCHIVE = HERE.parent / "LOGOS-NATIVE-AXIOM-ORIGINS-01/origins.json.gz"
VERDICT = HERE.parent / "LOGOS-VERDICT-PROOF-01/evidence.json"
SITES = {
    "sequence": "__eo_typeof Term.Stuck ≠ Term.Apply Term.Seq Term.Char",
    "reglan": "__eo_typeof Term.Stuck ≠ Term.RegLan",
    "width": "native_zleq 0 1 = true",
    "pow_zero": "native_int_pow2 0 = 1",
    "pow_one": "native_int_pow2 1 = 2",
    "nat": "native_int_to_nat 1 = 1",
    "int": "native_nat_to_int 1 = 1",
    "bv": "__smtx_typeof (SmtTerm.Binary 1 1) ≠ SmtType.None",
    "empty": "native_string_valid [] = true",
    "lt": "native_zlt 0 0 = false",
    "sum": "(-1 : Int) + 1 = 0",
    "stuck": "__eo_typeof Term.Stuck ≠ Term.Bool",
    "negative": "native_zleq 0 (native_zneg 1) = false",
    "literal": "__eo_typeof (Term.Boolean true) = Term.Bool",
    "none": "__smtx_type_wf SmtType.None ≠ true",
}


def classify(text):
    normal = " ".join(text.split())
    result = []
    for prefix in normal.split("native_decide")[:-1]:
        matches = [name for name, prop in SITES.items()
                   if any(prefix.endswith(marker + prop + tail)
                          for marker in (" : ", "show ", "change ")
                          for tail in (" := by ", " by ", " "))]
        result.append(matches[0] if len(matches) == 1 else "other")
    return result


def main(checkout):
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=checkout, text=True).strip() == LOGOS
    prior = json.loads(VERDICT.read_bytes())
    archive = json.loads(gzip.decompress(ARCHIVE.read_bytes()))
    groups = defaultdict(list)
    for name, row in archive["declarations"].items():
        if name in prior["standard_axioms"]:
            continue
        module = row["module"]
        assert row["name"] == name and row["proposition_shape"] == "Bool equality to true"
        match = re.fullmatch(r"_private\." + re.escape(module) + r"\.0\.(.+)\._native\.native_decide\.(ax_\d+_\d+)", name)
        assert match, name
        groups[module,match[1]].append(match[2])
    counts = Counter()
    records = []
    for (module, owner), suffixes in sorted(groups.items()):
        path = checkout / (module.replace(".", "/") + ".lean")
        raw = path.read_bytes()
        digest = sha256(raw).hexdigest()
        assert digest == archive["module_inputs"][module]["module_source_sha256"]
        text = raw.decode()
        declarations = list(re.finditer(r"(?m)^[^\n]*?\b(?:theorem|lemma|def|instance)\s+([\w.']+)", text))
        index, = [i for i, d in enumerate(declarations) if d[1] == owner or owner.endswith("."+d[1])]
        start = declarations[index].start()
        end = declarations[index+1].start() if index+1 < len(declarations) else len(text)
        body = text[start:end]
        classes = classify(body)
        assert classes
        bucket = classes[0] if len(set(classes)) == 1 else "mixed"
        counts[bucket] += len(suffixes)
        records.append(dict(module=module, owner=owner, suffixes=sorted(suffixes), source_sha256=digest,
                            line=1+text.count("\n", 0, start), category=bucket, sites=classes,
                            locations=[1+text.count("\n", 0, start+m.start()) for m in re.finditer("native_decide", body)]))
    print(json.dumps(dict(logos=LOGOS, counts=counts, patterns=SITES, families=records), sort_keys=True, indent=2))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
