"""Compare the exact mandatory closed scalar workload with independent Lean checks."""

import argparse
from copy import deepcopy
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "e0e1dfb32d147ccb9d9ada361a08d8c8d3f6783c"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
TESTS = "draft/build/server/tests"
CAPTURE = HERE.parent / "SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
MANAGED_LEDGER = HERE.parent / "../RT-36/TOOLCHAIN-VERDICTS-01/evidence.json"
ID = r"[0-9a-f]{64}"
LOW, HIGH = -(2**63), 2**63 - 1
EXPECTED_ROLES = ("provider_body", "required_refinement", "caller_body", "public_refinement")
MAIN_EDITION = "0.1.0.0.0"
ALT_EDITION = "0.2.1.0.0"
CASES = {
    "baseline": (42, 42, 42, 42, 42),
    "changed_body": (41, 42, 42, 42, 42),
    "changed_premise": (42, 41, 41, 41, 41),
    "caller_guarantee": (42, 42, 42, 41, 41),
    "required_promise": (42, 42, 41, 41, 41),
    "public_guarantee": (42, 42, 42, 42, 41),
    "other_edition": (42, 42, 42, 42, 42),
}

sys.path.insert(0, str(ROOT / TESTS))
from mcp_e2e import apply_request, contract, first_operations, local, scope, server, shutdown_suite_daemons


def digest(data):
    """Hash a captured source or artifact with its exact bytes."""
    return sha256(data).hexdigest()


def file_hash(path):
    """Hash a selected executable without retaining it in mutable state."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def git(*args):
    """Read pinned repository inputs from the existing Git object store."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def exact(path):
    """Check that a working input matches the pinned Git source."""
    expected = git("show", f"{PIN}:{path.relative_to(ROOT)}")
    assert path.read_bytes() == expected
    return digest(expected)


def operations(name):
    """Use the required fixture verbatim except for the explicitly isolated controls."""
    if name == "changed_body":
        return first_operations(result=41)
    if name == "changed_premise":
        return first_operations(promised=41)
    work = first_operations()
    if name not in ("caller_guarantee", "required_promise", "public_guarantee"):
        return work
    work.insert(2, contract("alternate", 41))
    main = next(row for row in work if row.get("id") == "main")
    public = next(row for row in work if row.get("id") == "public")
    public["public_contract"] = local("alternate")
    if name in ("caller_guarantee", "required_promise"):
        main["provided_contract"] = local("alternate")
    if name == "required_promise":
        main["canonical_body"][0][1]["required_contract_hash"] = local("alternate")
    return work


def decode(program):
    """Read one exact two-function SPG package in the closed I64 equality fragment."""
    manifest = program["manifest"]
    if manifest["language_version"] not in (MAIN_EDITION, ALT_EDITION) or manifest["dependencies"]:
        raise ValueError("unsupported edition or external dependency")
    tables = program["tables"]
    signatures = tables["function_signatures"]
    functions = tables["functions"]
    bindings = list(tables["bindings"].values())
    if len(functions) != 2 or len(bindings) != 1 or len(signatures) != 1:
        raise ValueError("unsupported function or binding inventory")
    caller_hash = program["selection"]["entry_point"]
    binding = bindings[0]
    if binding["impl_hash"] != caller_hash or binding["arch"] or binding["os"] or caller_hash not in functions:
        raise ValueError("public binding does not identify the exact closed caller")
    caller = functions[caller_hash]
    call = re.fullmatch(r'\{ return call\("(' + ID + r')", "(' + ID + r')"\); \}', caller["canonical_body"])
    if not call or call[1] not in functions or call[1] == caller_hash:
        raise ValueError("unsupported or unresolved direct pinned call")
    provider = functions[call[1]]
    literal = re.fullmatch(r"\{ return (-?\d+); \}", provider["canonical_body"])
    if not literal or not LOW <= int(literal[1]) <= HIGH:
        raise ValueError("unsupported or out-of-range constant body")
    for function in (caller, provider):
        if function["arch"] or function["os"] or signatures[function["function_signature_hash"]]["function_signature_content"] != "() -> I64":
            raise ValueError("unsupported selected target or signature")
    interface = tables["interfaces"][binding["interface_hash"]]
    items = (provider["provided_contract_hash"], call[2], caller["provided_contract_hash"],
             interface["public_contract_hash"])
    rules = {}
    for key in sorted(set(items)):
        rows = [row for row in tables["contract_rules"].values() if row["contract_hash"] == key]
        if len(rows) != 1 or rows[0]["kind"] != "ensures":
            raise ValueError("contract is not one exact equality without a precondition")
        row = rows[0]
        equality = re.fullmatch(r"result == (-?\d+)", row["predicate"])
        if not equality or not LOW <= int(equality[1]) <= HIGH:
            raise ValueError("unsupported result guarantee")
        rules[key] = {"value": int(equality[1]), "rule": row}
    data = (int(literal[1]), *(rules[key]["value"] for key in items))
    return data, {
        "manifest": manifest, "selection": program["selection"], "binding": binding, "interface": interface,
        "provider": provider, "caller": caller, "signature": signatures[caller["function_signature_hash"]],
        "provides": items[0], "requires": items[1], "caller_contract": items[2], "public_contract": items[3],
        "exact_contract_rules": rules,
    }


def controls(program, subject):
    """Check bounded decoder refusal without modifying any live package or evidence."""
    caller = subject["caller"]["impl_hash"]
    provider = subject["provider"]["impl_hash"]
    result = {}
    for control in ("missing_public_binding", "unresolved_callee", "unknown_required_contract",
                    "wrong_signature", "out_of_range_constant", "new_edition"):
        changed = deepcopy(program)
        tables = changed["tables"]
        if control == "missing_public_binding":
            tables["bindings"].clear()
        elif control == "unresolved_callee":
            old = tables["functions"][caller]["canonical_body"]
            tables["functions"][caller]["canonical_body"] = old.replace(provider, "0" * 64)
        elif control == "unknown_required_contract":
            old = tables["functions"][caller]["canonical_body"]
            tables["functions"][caller]["canonical_body"] = old.replace(subject["requires"], "0" * 64)
        elif control == "wrong_signature":
            signature, = tables["function_signatures"].values()
            signature["function_signature_content"] = "(i: I64) -> I64"
        elif control == "out_of_range_constant":
            tables["functions"][provider]["canonical_body"] = f"{{ return {HIGH + 1}; }}"
        else:
            changed["manifest"]["language_version"] = "99.0.0.0.0"
        try:
            decode(changed)
        except ValueError as error:
            result[control] = str(error)
        else:
            raise AssertionError(f"unexpected decoded scope: {control}")
    return result


def judge(values):
    """Evaluate each independently derived premise and the actual forwarded result."""
    actual, provided, required, caller, public_value = values
    return dict(zip(EXPECTED_ROLES, (actual == provided, provided == required, required == caller, caller == public_value)))


def split_boogie(source):
    """Identify the generated procedure blocks without using the legacy verifier to prove them."""
    blocks = list(re.finditer(r"^procedure (\w+)\(", source, re.MULTILINE))
    return {m[1]: source[m.start(): blocks[index + 1].start() if index + 1 < len(blocks) else len(source)]
            for index, m in enumerate(blocks)}


def guarantee(value):
    """Render one outcome line in the exact subset used by the captured legacy emitter."""
    return f"((result_error == 0 && ((result_value == {value}))))"


def compare_legacy(report, source, subject, values):
    """Bind each reported role to its emitted legacy contract and corresponding SPG rows."""
    actual, provided, required, caller, public_value = values
    provider_hash = subject["provider"]["impl_hash"]
    caller_hash = subject["caller"]["impl_hash"]
    assert report["calls"] == [{"caller_impl_hash": caller_hash, "callee_impl_hash": provider_hash,
                                "required_contract_hash": subject["requires"]}]
    aliases = report["identities"]
    rows = { (identity["implementation_hash"], identity["required_or_public_contract_hash"]): alias
             for alias, identity in aliases.items()}
    required_alias = rows[(provider_hash, subject["requires"])]
    blocks = split_boogie(source)
    compared = []
    for row in report["checks"]:
        alias = row["function"]
        identity = aliases[alias]
        implementation = identity["implementation_hash"]
        source_value = subject["exact_contract_rules"][identity["provided_contract_hash"]]["value"]
        promised = subject["exact_contract_rules"][identity["required_or_public_contract_hash"]]["value"]
        assert implementation in (provider_hash, caller_hash)
        assert source_value == (provided if implementation == provider_hash else caller)
        body = blocks[row["body_procedure"]]
        abstract = blocks[f"required_body_{alias}"]
        refinement = blocks[row["refinement_procedure"]]
        assert body.count("requires true;") == abstract.count("requires true;") == refinement.count("requires true;") == 2
        assert f"  ensures {guarantee(source_value)};" in body
        assert f"  ensures {guarantee(promised)};" in abstract
        assert f"  assume {guarantee(source_value)};" in refinement
        assert f'  assert {{:msg "provider weakens public guarantees"}} {guarantee(promised)};' in refinement
        if implementation == provider_hash:
            assert f"  result_value := {actual};\n  return;" in body
            valid_body = actual == provided
        else:
            assert f"call tmp_0, tmp_1 := required_body_{required_alias}();" in body
            assert "if (tmp_1 != 0) { result_error := tmp_1; return; }" in body
            assert "result_value := tmp_0;\n  return;" in body
            valid_body = required == caller
        assert row["body"] == ("verified" if valid_body else "error")
        assert row["refinement"] == ("verified" if source_value == promised else "error")
        if not valid_body:
            counterexample, = row["body_counterexamples"]
            assert counterexample["status"] == "confirmed-source"
            assert counterexample["observed_outcome"] == {"error": None, "value": actual}
        if source_value != promised:
            counterexample, = row["refinement_counterexamples"]
            assert counterexample["status"] == "confirmed-source"
            assert counterexample["model_outcome"] == {"error": None, "value": source_value}
        compared.append({
            key: row[key] for key in ("function", "body", "refinement", "body_procedure",
                                      "refinement_procedure", "body_counterexamples", "refinement_counterexamples")
            if key in row
        } | {"identity": identity})
    needed = {
        (provider_hash, subject["requires"]),
        (caller_hash, subject["public_contract"]),
    }
    assert needed <= {(row["identity"]["implementation_hash"], row["identity"]["required_or_public_contract_hash"])
                      for row in compared}
    return sorted(compared, key=lambda row: row["function"])


def collect(executable, root):
    """Create, check and commit the exact source profiles through the normal Toolchain."""
    data, refusals = {}, {}
    state = root / "state"
    with server(executable, state, state_store="json") as client:
        for name, expected in CASES.items():
            created = client.call("create_package", {"name": name, "language_version":
                                  ALT_EDITION if name == "other_edition" else MAIN_EDITION})
            edited = client.call("apply_change_set", apply_request(created["workspace_id"], 0, "proof", operations(name)))
            request = scope(edited)
            program = json.loads((state / "state.json").read_text())["workspaces"][created["workspace_id"]]["program"]
            subject_values, subject = decode(program)
            assert subject_values == expected
            if name == "baseline":
                refusals = controls(program, subject)
            result = client.call("verify_workspace", request)
            report = result["report"]["report"]
            verdicts = judge(subject_values)
            accepts = all(verdicts.values())
            assert report["status"] == ("VERIFIED" if accepts else "REJECTED")
            assert bool(result["report"]["ok"]) is accepts
            artifact = report["boogie_source_sha256"]
            wire = (root / f"{artifact}.bpl").read_bytes()
            assert digest(wire) == artifact
            proofs = compare_legacy(report, wire.decode(), subject, subject_values)
            commit = client.call("commit_workspace", request, succeeds=accepts)
            assert (state / "packages" / name / "1.0.0").is_dir() is accepts
            if accepts:
                bindings = json.loads((Path(commit["package_path"]) / "bindings.json").read_text())
                binding, = bindings
                assert binding["implHash"] == subject["caller"]["impl_hash"]
                assert binding["interfaceHash"] == subject["interface"]["interface_hash"]
            else:
                assert commit["code"] == "VerificationFailed"
            data[name] = {
                "subject": subject, "decoded_values": list(subject_values), "native_role_dispositions": verdicts,
                "source_result": {"error": None, "value": subject_values[0]},
                "managed_status": report["status"], "managed_checks": proofs, "package_published": accepts,
                "boogie_sha256": artifact, "exact_boogie": wire.decode(),
            }
    return data, refusals


def checked_lean(tools, root, cases):
    """Compile the detached Lean role propositions with managed tools outside discovery."""
    template = HERE / "ClosedCall.lean"
    lines = [template.read_text(), "namespace MandatoryScalarCall\n"]
    theorem_names = []
    for name, case in cases.items():
        a, p, r, c, q = case["decoded_values"]
        propositions = {
            "provider_body": (f"guarantee {p} {a} 0", f"body_iff {a} {p} (by unfold machine; decide)"),
            "required_refinement": (f"∀ v e, guarantee {p} v e → guarantee {r} v e",
                                     f"refinement_iff {p} {r} (by unfold machine; decide)"),
            "caller_body": (f"∀ v e, guarantee {r} v e → guarantee {c} (forwardValue v e) e",
                            f"caller_iff {r} {c} (by unfold machine; decide)"),
            "public_refinement": (f"∀ v e, guarantee {c} v e → guarantee {q} v e",
                                   f"refinement_iff {c} {q} (by unfold machine; decide)"),
        }
        for role, (prop, rule) in propositions.items():
            theorem = f"{name}_{role}"
            theorem_names.append(theorem)
            if not case["native_role_dispositions"][role]:
                prop = f"¬ ({prop})"
            lines.append(f"theorem {theorem} : {prop} := by\n  rw [{rule}] <;> decide\n")
        if case["package_published"]:
            theorem = f"{name}_end_to_end"
            theorem_names.append(theorem)
            lines.append(f"theorem {theorem} : guarantee {q} (forwardValue {a} 0) 0 :=\n"
                         f"  compose {a} {p} {r} {c} {q} {name}_provider_body {name}_required_refinement "
                         f"{name}_caller_body {name}_public_refinement\n")
    lines.extend(f"#print axioms {name}" for name in theorem_names)
    lines.append("end MandatoryScalarCall\n")
    snippet = "\n".join(lines)
    entry = root / "Replay.lean"
    entry.write_text(snippet)
    empty = root / "empty-path"
    empty.mkdir()
    result = subprocess.run([tools.lean, entry], cwd=root, env={"PATH": str(empty), "LC_ALL": "C"},
                            capture_output=True, text=True, timeout=60)
    assert result.returncode == 0 and not result.stderr, result.stdout + result.stderr
    proofs = sorted(result.stdout.splitlines())
    assert len(proofs) == 5 + len(theorem_names) and all("axioms" in line and "sorryAx" not in line for line in proofs)
    assert all("[" not in line or "[propext]" in line for line in proofs)
    return {"lean_template_sha256": file_hash(template), "compiled_instance_source": snippet,
            "axiom_reports": proofs, "instance_count": len(theorem_names), "managed_discovery": "empty PATH"}


def main():
    """Run exact legacy authoring comparisons and a source-bound detached check."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3", "lean", "output"):
        parser.add_argument(f"--{name}", type=lambda path: Path(path).resolve(), required=True)
    tools = parser.parse_args()
    originals = (ROOT / ".github/workflows/llmlang-server.yml", ROOT / TESTS / "mcp_e2e.py",
                 ROOT / TESTS / "verification_reuse_target.py", CAPTURE)
    sources = {str(path.relative_to(ROOT)): exact(path) for path in originals}
    assert not git("diff", "--name-only", BUILD, PIN, "--", "draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    identity = {name: file_hash(getattr(tools, name)) for name in ("server", "boogie", "z3", "lean")}
    baseline = json.loads(MANAGED_LEDGER.read_text())["binary_sha256"]
    assert all(identity[name] == baseline[name] for name in ("server", "boogie", "z3"))
    with TemporaryDirectory(prefix="mandatory-scalar-") as directory:
        root = Path(directory)
        env = {"BOOGIE": str(CAPTURE), "LLMLANG_REAL_BOOGIE": str(tools.boogie),
               "Z3": str(tools.z3), "LLMLANG_BPL_CAPTURE": directory}
        try:
            with patch.dict(os.environ, env):
                cases, refusals = collect(tools.server, root)
        finally:
            shutdown_suite_daemons()
        lean = checked_lean(tools, root, cases)
    receipt = {"source_revision": PIN, "server_build_revision": BUILD, "tools_sha256": identity,
               "source_sha256": sources, "python": platform.python_version(),
               "cases": cases, "detached_decoder_refusals": refusals, "detached_lean": lean}
    tools.output.write_text(json.dumps(receipt, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
