"""Check proof options in the exact seven declared upstream ExecSpec sessions."""

import argparse
from hashlib import sha1
import json
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
RT = HERE.parent
REVISION = "12c300e75bb0ca0c82f76496fafacd7e614c0aba"
FORBIDDEN = {"skip_proofs", "quick_and_dirty", "condition", "document_variants"}
EXPECTED = {"Basics", "Eisbach_Tools", "ExecSpec", "Lib", "ML_Utils", "Monads", "Word_Lib"}


def root_block(tokens, name):
    starts = [i for i, token in enumerate(tokens) if token.kind == "word" and token.value == "session"]
    position, = [i for i in starts if tokens[i + 1].value == name]
    end = next((i for i in starts if i > position), len(tokens))
    return tokens[position:end]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("--session", choices=("ExecSpec", "ASpec"), default="ExecSpec")
    args = parser.parse_args()
    checkout = args.checkout.resolve(strict=True)
    head = subprocess.check_output(["git", "-C", checkout, "rev-parse", "HEAD"], text=True).strip()
    assert head == REVISION
    scope = json.loads((HERE / "evidence.json").read_bytes())["declared_session_closures"][args.session]
    declarations = json.loads((RT / "SEL4-X64-PROOF-INPUT-READY-01/evidence.json").read_bytes())["declared_sessions"]
    scanner = runpy.run_path(str(RT / "X64-PROOF-ADMISSION-CENSUS-01/check.py"))
    expected = EXPECTED | ({"ASpec"} if args.session == "ASpec" else set())
    assert set(scope["local"]) == expected
    result = {}
    for name in scope["local"]:
        file = declarations["local"][name]["source"]
        data = (checkout / file).read_bytes()
        expected = subprocess.check_output(["git", "-C", checkout, "rev-parse", f"{REVISION}:{file}"], text=True).strip()
        assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == expected
        tokens = root_block(list(scanner["scan"](data.decode())), name)
        matches = [(token.value, token.line) for token in tokens if token.value in FORBIDDEN]
        if matches:
            raise ValueError(f"unchecked proof override in {name}: {matches}")
        parsed = scanner["session_input"](data.decode(), file, name)
        result[name] = {"root": file, "git_blob": expected,
                        "directories": parsed["directories"], "theories": parsed["theories"],
                        "proof_overrides_found": matches}
    assert "lib/Word_Lib/X64" in result["Word_Lib"]["directories"]
    assert "spec/design/X64" in result["ExecSpec"]["directories"]
    print(json.dumps({"session_root_options": result, "l4v": REVISION, "runtime_proof_options_checked": False},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
