"""Check public sources and the exact tool properties used by the solver proof-format inventory."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import subprocess
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "ca8f2243f7519af6b1f34f962d67063a6f1e3084"
NEEDLES = {
    "z3-license": ["MIT License"],
    "cvc5-license": ["modified", "BSD license", "GPLed libraries"],
    "cvc5-proofs": ["retrieving a proof object via the API", "external formats"],
    "cpc": ["Ethos", "Eunoia", "trust", "no provided justification"],
    "alethe": ["veriT", "Carcara"],
    "verit-component": ["verit-2026.05"],
    "verit-builder": ["verit-2026.05.tar.gz", "LICENSE"],
    "smtcoq-readme": ["certified checker for proof witnesses", "veriT", "CVC4"],
    "smtcoq-license": ["CeCILL-C FREE SOFTWARE LICENSE AGREEMENT"],
    "ethos-license": ["Redistribution and use in source and binary forms"],
    "carcara-readme": ["Alethe", "checker", "elaborator"],
    "carcara-license": ["Apache License", "Version 2.0"],
    "logos-readme": ["verified proof checker", "correctness theorem does not apply to it"],
    "lean-lrat": ["def check", "theorem check_sound"],
    "drat-trim": ["DIMACS format and a clausal proof in the DRAT format"],
    "drat-license": ["Permission is hereby granted, free of charge"],
    "lfsc-readme": ["LFSC Proof Checker"],
    "lfsc-license": ["BSD license"],
    "cadical-license": ["Permission is hereby granted, free of charge"],
}
LOCAL = {
    "direct": "NATIVE-VCG-DIRECT-SMT-01",
    "lrat": "LRAT-CHECKER-BASELINE-01",
    "alethe": "ALETHE-CERTIFICATE-SCOPE-01",
    "cpc": "CPC-SCALAR-CLOSURE-01",
}


def verify_source(item):
    """Match the exact public Git blob and retain the lines that support inventory claims."""
    name, pin = item
    repo, commit, path = (pin[key] for key in ("repo", "commit", "path"))
    url = f"https://raw.githubusercontent.com/{repo}/{commit}/{path}"
    with urlopen(url, timeout=25) as response:
        content = response.read(524289)
    assert len(content) <= 524288
    blob_input = f"blob {len(content)}\0".encode() + content
    assert sha1(blob_input).hexdigest() == pin["git_blob"], name  # Git object identifier
    lines = content.decode("latin-1" if name == "smtcoq-license" else "utf-8").splitlines()
    anchors = {}
    for needle in NEEDLES[name]:
        matches = [(line, value.strip()) for line, value in enumerate(lines, 1) if needle in value]
        assert matches, (name, needle)
        anchors[needle] = matches[:3]
    return name, pin | {"source_url": url, "sha256": sha256(content).hexdigest(), "anchors": anchors}


def local_receipts():
    """Bind each observed format result to its original exact research receipt."""
    evidence = {}
    for key, name in LOCAL.items():
        path = HERE.parent / name / "evidence.json"
        raw = path.read_bytes()
        expected = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
        assert raw == expected
        evidence[key] = {"path": str(path.relative_to(ROOT)), "sha256": sha256(raw).hexdigest()}
    return evidence


def tool_inventory(args):
    """Record exact executables, listed output formats and licensing dependencies."""
    versions = {}
    for key, executable in vars(args).items():
        version = subprocess.check_output([executable, "--version"], text=True, timeout=10).splitlines()[0]
        versions[key] = {"version": version, "sha256": sha256(executable.read_bytes()).hexdigest()}
    listing = subprocess.run([args.cvc5, "--proof-format-mode=help"], text=True, capture_output=True, timeout=10)
    assert listing.returncode == 1 and not listing.stdout
    help_text = listing.stderr
    formats = re.findall(r"^\+ (\w+)", help_text, re.MULTILINE)
    assert formats == ["none", "dot", "alethe", "cpc"]
    copyright = subprocess.check_output([args.cvc5, "--copyright"], text=True, timeout=10)
    for fragment in ("BSD license (modified)", "LGPLv3 license", "GMP - Gnu Multi Precision Arithmetic Library", "LibPoly"):
        assert fragment in copyright
    return {"versions": versions, "cvc5_format_help": help_text, "cvc5_formats": formats,
            "cvc5_format_help_exit": listing.returncode,
            "cvc5_binary_copyright": copyright}


def main():
    """Reproduce source and local receipt checks without running solver search."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("z3", "cvc5", "cadical", "carcara"):
        parser.add_argument(tool, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    pins = json.loads((HERE / "pins.json").read_bytes())
    assert pins.keys() == NEEDLES.keys()
    with ThreadPoolExecutor(max_workers=4) as pool:
        sources = dict(pool.map(verify_source, pins.items()))
    print(json.dumps({"base_revision": PIN, "python": platform.python_version(), "sources": sources,
                      "local_research": local_receipts(), "tools": tool_inventory(args)},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
