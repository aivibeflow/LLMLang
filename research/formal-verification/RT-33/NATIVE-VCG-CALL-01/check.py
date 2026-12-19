"""Recheck a single pinned I64 forwarding rule on four archived Toolchain calls."""

import argparse
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ARCHIVE = HERE.parent / "I64-CALL-ERROR-01"
PIN = "6ef25f869f710c6882549a8f9e5c6c270c471fab"
TOP = 2 ** 63 - 1
LOW = -(2 ** 63)
RANGE = f"  requires (({LOW} <= arg_0 && arg_0 <= {TOP}));"
VALUE_RANGE = f"  ensures ({LOW} <= result_value && result_value <= {TOP});"
SUCCESS = "(result_error == 0 && ((result_value == (arg_0 + 1))))"
PROCEDURE = "(arg_0: int) returns (result_value: int, result_error: int)"
CASES = {
    "forward_overflow": (True, True, True),
    "omit_caller_overflow": (True, False, False),
    "call_outside_required_domain": (False, True, True),
    "abstract_extra_overflow": (True, False, True),
}


def archive(path):
    """Read archived bytes only after matching the exact pinned Git object."""
    raw = path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return raw


def interval(text):
    """Decode the required bound in the known declaration or assertion grammar."""
    restricted = re.fullmatch(r"\(\(arg_0 < (\d+)\) && \(arg_0 >= (\d+)\)\)", text)
    if restricted:
        return int(restricted[2]), int(restricted[1]) - 1
    whole = re.fullmatch(r"\(\(arg_0 >= (\d+)\)\)", text)
    assert whole, text
    return int(whole[1]), TOP


def guarantee(line):
    """Decode the optional error tag threshold and require the exact success shape."""
    if line == f"  ensures ({SUCCESS});":
        return None
    pattern = r"  ensures \(" + re.escape(SUCCESS) + r" \|\| \(result_error == 1 && \(\(arg_0 >= (\d+)\)\)\)\);"
    found = re.fullmatch(pattern, line)
    assert found, line
    return int(found[1])


def decode(program, caller, callee):
    """Validate the declarations and exact caller and provider commands."""
    lines = program.splitlines()
    start = lines.index(f"procedure body_{caller}{PROCEDURE}")
    decl = lines.index(f"procedure required_body_{callee}{PROCEDURE};")
    provider_start = lines.index(f"procedure body_{callee}{PROCEDURE}")
    body = lines[start + 1:start + 17]
    required = lines[decl + 1:decl + 5]
    provider = lines[provider_start + 1:provider_start + 15]
    assert body[0] == required[0] == provider[0] == RANGE
    assert body[2] == required[2] == provider[2] == VALUE_RANGE
    assert body[1].startswith("  requires ") and body[1].endswith(";")
    assert required[1].startswith("  requires ") and required[1].endswith(";")
    call_domain = interval(required[1][11:-1])
    entry = interval(body[1][11:-1])
    assert provider[1].startswith("  requires ") and provider[1].endswith(";")
    assert interval(provider[1][11:-1]) == (TOP - 3, TOP) and guarantee(provider[3]) == TOP
    assert provider[4:] == [
        "{", "  var tmp_0: int;", "  result_value := 0;", "  result_error := 0;", "  tmp_0 := (arg_0 + 1);",
        f"  if (!({LOW} <= tmp_0 && tmp_0 <= {TOP})) {{ result_error := 1; return; }}",
        "  result_value := tmp_0;", "  return;", "  assert false;", "}",
    ]
    asserted = f'  assert {{:msg "callee public precondition: {callee}"}} {required[1][11:]}'
    assert body[4:] == [
        "{", "  var tmp_0: int;", "  var tmp_1: int;", "  result_value := 0;", "  result_error := 0;",
        asserted, f"  call tmp_0, tmp_1 := required_body_{callee}(arg_0);",
        "  if (tmp_1 != 0) { result_error := tmp_1; return; }",
        "  result_value := tmp_0;", "  return;", "  assert false;", "}",
    ]
    assert entry[1] == TOP and guarantee(required[3]) is not None
    return (entry[0], *call_domain, guarantee(required[3]), guarantee(body[3]))


def fixtures(observations):
    """Generate Lean properties and independently validate their legacy witness roles."""
    rows = {}
    text = ["import Call", "open ModularScalarCall"]
    for subject, (pre, modular, replay) in CASES.items():
        rec = observations[subject]
        program = archive(ARCHIVE / "generated" / f"{subject}.bpl")
        assert sha256(program).hexdigest() == rec["boogie_sha256"]
        caller, callee = rec["caller_alias"], rec["callee_alias"]
        decoded = decode(program.decode(), caller, callee)
        first, cmin, cmax, guard, declared = decoded
        assert (pre, modular, replay) == tuple(rec["z3_checks"][key] == "unsat" for key in (
            "call-precondition-failure", "abstract-caller-postcondition-failure",
            "concrete-caller-postcondition-failure"))
        assert rec["status"] == ("VERIFIED" if pre and modular else "UNKNOWN" if pre and replay else "REJECTED")
        assert rec["published"] == (pre and modular)
        target = "none" if declared is None else f"(some {declared})"
        entry = f"domain {first} top n"
        call = f"domain {cmin} {cmax} n"
        post = f"contract {target} n (forwarded value tag) tag"
        model = f"contract {target} n (forwarded (increment n).1 (increment n).2) (increment n).2"
        name = subject
        text.extend([
            f"theorem {name}_provider (n : Int) (input : {call}) :",
            f"    contract (some {guard}) n (increment n).1 (increment n).2 :=",
            f"  increment_conforms {cmin} {cmax} {guard} (by decide) (by decide) (by decide) n input",
            f"#print axioms {name}_provider",
        ])
        statements = {
            "pre": (f"∀ n, {entry} → {call}", pre,
                    f"  intro n hn\n  simp [domain, top] at *\n  omega" if pre else
                    f"  intro h\n  have bad := h top (by unfold domain; decide)\n  simp [domain, top] at bad"),
            "modular": (
                f"∀ n value tag, {entry} → {call} → contract (some {guard}) n value tag → {post}",
                modular,
                "  rw [outcomeVC]\n  intro n _ hc hg\n  simp [domain, top] at * <;> omega" if modular else
                f"  rw [outcomeVC]\n  intro h\n  have bad := h {guard} (by unfold domain; decide) "
                "(by unfold domain; decide) (by decide)\n  simp at bad"),
            "replay": (
                f"∀ n, {entry} → {call} → {model}",
                replay,
                f"  intro n hn hc\n  unfold increment\n  split <;> simp [contract, forwarded, domain, low, top] at * <;> omega"
                if replay else "  intro h\n  have bad := h top (by unfold domain; decide) (by unfold domain; decide)\n"
                "  simp [increment, contract, top] at bad"),
        }
        for role, (statement, holds, proof) in statements.items():
            identifier = f"{name}_{role}"
            text.extend([f"theorem {identifier} : {'(' + statement + ')' if holds else '¬ (' + statement + ')'} := by",
                         proof, f"#print axioms {identifier}"])
        if pre and modular:
            text.extend([
                f"theorem {name}_composed (n : Int) (input : {entry}) : {model} := by",
                f"  exact compose (domain {first} top) (domain {cmin} {cmax}) (contract (some {guard}))",
                f"    (contract {target}) increment {name}_pre {name}_modular",
                f"    (increment_conforms {cmin} {cmax} {guard} (by decide) (by decide) (by decide)) n input",
                f"#print axioms {name}_composed",
            ])
        if rec["witnesses"]:
            witness, = rec["witnesses"]
            value = witness["arguments"]["n"]
            assert value == (TOP - 1 if replay and pre else TOP)
            assert witness["status"] == ("unconfirmed" if replay and pre else "confirmed-source")
            expected = {"error": None, "value": TOP} if replay and pre else {
                "error": "ArithmeticOverflow", "value": None}
            assert witness["observed_outcome"] == expected
        rows[subject] = {"archived_identity": rec["identities"], "boogie_sha256": rec["boogie_sha256"],
                         "decoded": decoded, "workspace_status": rec["status"], "published": rec["published"],
                         "witnesses": rec["witnesses"], "proved": dict(zip(statements, (pre, modular, replay), strict=True))}
        altered = program.decode().replace("result_error := tmp_1; return;", "result_error := 0; return;", 1)
        assert altered != program.decode()
        try:
            decode(altered, caller, callee)
        except AssertionError:
            rows[subject]["changed_forwarding_refused"] = True
        else:
            raise AssertionError("changed forwarding admitted")
    return "\n".join(text) + "\n", rows


def main():
    """Compile the pure rule and generated properties without solver or managed runtime."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    old = archive(ARCHIVE / "evidence.json")
    theory, rows = fixtures(json.loads(old)["observations"])
    version = subprocess.check_output([args.lean, "--version"], text=True).strip()
    assert "version 4.36.0," in version
    with TemporaryDirectory(prefix="llmlang-vcg-call-") as temp:
        root = Path(temp)
        model = (HERE / "Call.lean").read_text()
        (root / "Call.lean").write_text(model)
        (root / "Fixtures.lean").write_text(theory)
        env = environ | {"LEAN_PATH": temp}
        invoke = [args.lean, "-DwarningAsError=true"]
        policy = subprocess.run([*invoke, "-o", "Call.olean", "Call.lean"], cwd=root, env=env,
                                capture_output=True, text=True)
        assert policy.returncode == 0 and not policy.stderr, policy.stdout + policy.stderr
        process = subprocess.run([*invoke, "Fixtures.lean"], cwd=root, env=env, capture_output=True, text=True)
        assert process.returncode == 0 and not process.stderr, process.stdout + process.stderr
        axioms = policy.stdout.splitlines() + process.stdout.splitlines()
    assert len(axioms) == 22
    for report in axioms:
        if "[" in report:
            assert set(report.partition("[")[2].rstrip("]").split(", ")) <= {"propext", "Classical.choice", "Quot.sound"}
        else:
            assert report.endswith("does not depend on any axioms"), report
    print(json.dumps({"base_revision": PIN, "lean": version, "python": platform.python_version(),
                      "lean_sha256": sha256(args.lean.read_bytes()).hexdigest(),
                      "model_sha256": sha256(model.encode()).hexdigest(),
                      "legacy_receipt_sha256": sha256(old).hexdigest(), "theory": theory, "axioms": axioms,
                      "rows": rows}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
