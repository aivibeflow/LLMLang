#!/usr/bin/env python3
"""Generate scoped Lean obligations from fresh ordinary Toolchain SPG records."""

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
PIN = "ab2087a6f6c99d8c67ec77f472aad56d7433a023"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
EDITION = "2.5.8.1.1"
REGISTRY = "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6"
SHAPES = ("baseline", "changed-result", "stalled")
SIGNATURE = "(n: U64) -> U64"
MAX_INPUT = 8
HELPERS = (
    "draft/build/server/tests/mcp_e2e.py", "draft/build/server/tests/mcp_test_daemon.py",
    "draft/build/server/mcp_client.py", "draft/build/server/run_timing.py",
)
TOOLS = {
    "server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
    "lean": "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
    "boogie": "d5c8bb87daac2646d29af778b689841838f657c6880b56dd0b79cc28265bdd82",
    "z3": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
    "dotnet": "d9f0b8455e9402bfbd91de629d561e3d249d747f623054df25e48a5f33bdd09f",
}
BODY = re.compile(
    r"\{ let mut remaining = n; while remaining > 0u64 \{ remaining = remaining - ([01])u64; \} "
    r"remaining(?: \+ ([01])u64)? \}"
)


def require(condition, detail):
    if not condition:
        raise SystemExit(f"Production SPG countdown mismatch: {detail}")


def digest(data):
    return sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def pinned_inputs(args):
    """Compare the exact maintained Toolchain route and explicit tool binaries."""
    tools = {name: (args.dotnet_root / "dotnet" if name == "dotnet" else getattr(args, name)) for name in TOOLS}
    for name, path in tools.items():
        with path.open("rb") as stream:
            require(file_digest(stream, "sha256").hexdigest() == TOOLS[name], (name, "exact tool"))
    require(not subprocess.check_output(["git", "diff", "--name-only", SERVER_SOURCE, PIN, "--",
                                         "draft/src", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock"],
                                        cwd=ROOT), "exact server and library build sources at both revisions")
    helpers = {}
    for path in HELPERS:
        actual = (ROOT / path).read_bytes()
        require(actual == subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT),
                (path, "exact ordinary helper"))
        helpers[path] = digest(actual)
    return helpers


def selected_subject(program, identities):
    """Decode only the declared no-dependency profile and exact selected contract/export."""
    manifest = program["manifest"]
    require(manifest == {"language_version": EDITION, "language_component_registry_digest": REGISTRY,
                         "dependencies": {}}, "exact source profile")
    tables = program["tables"]
    function, = tables["functions"].values()
    signature, = tables["function_signatures"].values()
    contract, = tables["contracts"].values()
    binding, = tables["bindings"].values()
    interface, = tables["interfaces"].values()
    export, = tables["exports"].values()
    contract_id = identities["c"]
    require(function["impl_hash"] == identities["countdown"] == binding["impl_hash"] and
            function["function_signature_hash"] == signature["function_signature_hash"] and
            signature["function_signature_content"] == f"safe {SIGNATURE}" and
            not (function["arch"] or function["os"] or binding["arch"] or binding["os"]),
            "exact implementation and safe callable identity")
    require(function["provided_contract_hash"] == interface["public_contract_hash"] ==
            contract["contract_hash"] == contract_id and
            binding["interface_hash"] == interface["interface_hash"] == export["interface_hash"] == identities["api"] and
            export["version_hash"] == binding["version_hash"] and
            export["declaration"] == {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_countdown"},
            "same actual provided/public Contract and selected native export")
    rules = sorted(tables["contract_rules"].values(), key=lambda row: row["kind"])
    require(len(rules) == 2 and all(row["contract_hash"] == contract_id for row in rules), "exact contract rule scope")
    assert_requires = re.fullmatch(r"n <= (\d+)", rules[1]["predicate"])
    assert_ensures = re.fullmatch(r"result == (\d+)", rules[0]["predicate"])
    require([row["kind"] for row in rules] == ["ensures", "requires"] and assert_requires and assert_ensures,
            "admitted precondition and postcondition grammar")
    parsed = BODY.fullmatch(function["canonical_body"])
    require(parsed is not None, "admitted countdown body and fixed-width operations")
    return {
        "manifest": manifest, "body": function, "signature": signature, "binding": binding, "interface": interface,
        "export": export, "contract": contract, "rules": rules,
        "domain_max": int(assert_requires[1]), "expected_result": int(assert_ensures[1]),
        "stride": int(parsed[1]), "exit_offset": int(parsed[2] or 0),
    }


def observe(args, scratch):
    """Use the exact MCP helper to retain real workspaces and failing ordinary verification."""
    sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
    from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

    variants = {}
    env = {"BOOGIE": str(args.boogie), "DOTNET_ROOT": str(args.dotnet_root), "Z3": str(args.z3),
           "RUSTC": str(args.rustc), "LC_ALL": "C"}
    with patch.dict(os.environ, env):
        try:
            with server(args.server, scratch, state_store="json") as client:
                for name in SHAPES:
                    body = json.loads((HERE / f"{name}.body.json").read_bytes())["canonicalBody"]
                    package_name = f"rt32_{name.replace('-', '_')}"
                    template = [
                        {"op": "set_version", "version": "1", "expected_version": None},
                        {"op": "put_contract", "id": "c", "rules": [
                            {"kind": "requires", "predicate": f"n <= {MAX_INPUT}"},
                            {"kind": "ensures", "predicate": "result == 0"}]},
                        {"op": "put_function", "id": "countdown", "canonical_body": body,
                         "signature": SIGNATURE, "provided_contract": local("c")},
                        {"op": "put_interface", "id": "api", "name": "countdown", "public_contract": local("c")},
                        {"op": "bind", "interface": local("api"), "implementation": local("countdown"),
                         "expected_implementation": None},
                        {"op": "put_export", "interface": local("api"),
                         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_countdown"}},
                    ]
                    plain = client.call("create_package", {"name": package_name + "_plain", "language_version": EDITION})
                    refusal = client.call("apply_change_set", apply_request(plain["workspace_id"], 0, "plain", template),
                                          succeeds=False)
                    require(refusal["code"] == "ValidationFailed" and
                            "expected a plain immutable local name" in refusal["message"], (name, "plain scalar refusal"))
                    native = deepcopy(template)
                    native[2]["signature"] = f"safe {SIGNATURE}"
                    workspace = client.call("create_package", {"name": package_name, "language_version": EDITION})
                    edit = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "safe", native))
                    state = json.loads((scratch / "state.json").read_bytes())["workspaces"][edit["workspace_id"]]
                    subject = selected_subject(state["program"], edit["identities"])
                    prefix = f"llmlang://workspace/{edit['workspace_id']}/object"
                    implementation = subject["body"]["impl_hash"]
                    for table, key, source in (
                        ("functions", implementation, subject["body"]),
                        ("function_signatures", subject["signature"]["function_signature_hash"], subject["signature"]),
                        ("interfaces", subject["interface"]["interface_hash"], subject["interface"]),
                    ):
                        require(read_object(client, f"{prefix}/{table}/{key}")["row"] == source,
                                (name, table, "independent MCP object read"))
                    require(subject["body"]["canonical_body"] == body, (name, "ordinary stored source"))
                    verification = client.call("verify_workspace", scope(edit))["report"]
                    report = verification["report"]
                    require(not verification["ok"] and report["status"] == "UNSUPPORTED" and
                            {item["kind"] for item in report["unsupported"]} == {"body_conformance", "public_refinement"} and
                            all(item["implementation_hash"] == implementation for item in report["unsupported"]),
                            (name, "ordinary verifier retains both unresolved checks"))
                    commit = None
                    if name == "baseline":
                        failed = client.call("commit_workspace", scope(edit), succeeds=False)
                        require(failed["code"] == "VerificationFailed" and not (scratch / "packages" / package_name).exists(),
                                "ordinary commit blocked and package absent")
                        commit = {"code": failed["code"], "message": failed["message"], "publication_absent": True}
                    variants[name] = {"subject": subject, "workspace_snapshot_id": edit["snapshot_id"],
                                      "plain_apply_refusal": refusal, "verification": report, "commit": commit,
                                      "native_build": "unattempted-required-gate-blocked"}
        finally:
            shutdown_suite_daemons()
    return variants


def model_source(name, subject, key):
    """Generate the bounded natural interpretation of the exact stored U64 loop."""
    stride, offset, upper, expected = (subject[k] for k in ("stride", "exit_offset", "domain_max", "expected_result"))
    return f"""import Scope
namespace {name}
def subject : String := "{key}"
def countdown (n : Nat) : Nat :=
  if n > 0 then countdown (n - {stride}) else n + {offset}
termination_by n
decreasing_by omega
theorem exitValue (n : Nat) : countdown n = {offset} := by
  rw [countdown]
  split
  · exact exitValue (n - {stride})
  · omega
termination_by n
decreasing_by omega

theorem decreaseAndRange (n : Nat) (positive : 0 < n) (bounded : n ≤ {upper}) :
    n - {stride} < n ∧ n - {stride} ≤ 18446744073709551615 := by
  omega

def claim : Prop := ∀ n : Nat, n ≤ {upper} → countdown n = {expected}
#eval ({name}.countdown <$> List.range {upper + 1})
#print axioms exitValue
#print axioms decreaseAndRange
end {name}
"""


def proof_checks(executable, scratch, variants):
    """Kernel-check semantics, exact subject reuse and two independent refusal classes."""
    scratch.mkdir()
    model_names = {"baseline": "BaselineModel", "changed-result": "ChangedResult", "stalled": "Stalled"}
    sources = {
        "Scope": """structure ExactProof (subject : String) (claim : Prop) : Prop where
  checked : claim
""",
        "BaselineProof": """import BaselineModel
theorem baselinePinned : ExactProof BaselineModel.subject BaselineModel.claim :=
  ⟨fun n _ => BaselineModel.exitValue n⟩
#print axioms baselinePinned
""",
        "WrongContract": """import ChangedResult
example : ChangedResult.claim := by
  intro n _
  rw [ChangedResult.exitValue]
""",
        "WrongSubject": """import BaselineProof
import ChangedResult
example : ExactProof ChangedResult.subject BaselineModel.claim := baselinePinned
""",
    }
    outcomes = {}
    allowed_axioms = {"propext", "Classical.choice", "Quot.sound"}

    def check_axioms(lines, expected_names):
        require(len(lines) == len(expected_names), "every expected axiom report present")
        for line, theorem in zip(lines, expected_names, strict=True):
            match = re.fullmatch(r"'([^']+)' depends on axioms: \[([^]]*)\]", line)
            require(match and match[1] == theorem and set(match[2].split(", ")) <= allowed_axioms,
                    (theorem, "bounded reported axiom profile"))

    for name, variant in variants.items():
        subject = variant["subject"]
        key = digest(canonical(subject))
        outcomes[name] = {"exact_subject_sha256": key}
        sources[model_names[name]] = model_source(model_names[name], subject, key)
    require(len({result["exact_subject_sha256"] for result in outcomes.values()}) == len(model_names),
            "different exact SPG identities have different admission scope")
    for name, source in sources.items():
        (scratch / f"{name}.lean").write_text(source)
    env = {"LEAN_PATH": str(scratch), "LC_ALL": "C"}

    def run(name, compile_module=True):
        flags = ["-o", f"{name}.olean"] if compile_module else []
        return subprocess.run([executable, "-DwarningAsError=true", *flags, f"{name}.lean"],
                              cwd=scratch, env=env, text=True, capture_output=True, timeout=30)

    scope = run("Scope")
    require(scope.returncode == 0 and not scope.stdout and not scope.stderr, "scope declaration compilation")
    for name, expected_value in (("baseline", 0), ("changed-result", 1)):
        module = model_names[name]
        result = run(module)
        require(result.returncode == 0 and not result.stderr, (module, result.stdout[-2000:]))
        lines = result.stdout.splitlines()
        values = json.loads(lines[0])
        # Explicit step-by-step oracle, independent of theorem generation and result literals.
        body = variants[name]["subject"]["body"]["canonical_body"]
        add_one = body.endswith("remaining + 1u64 }")
        states = []
        for argument in range(MAX_INPUT + 1):
            remaining = argument
            observed_steps = 0
            while remaining:
                remaining -= 1
                observed_steps += 1
            states.append({"argument": argument, "steps": observed_steps, "result": remaining + int(add_one)})
        require(values == [obs["result"] for obs in states] == [expected_value] * 9,
                (module, "Lean and independently evaluated bounded input vectors"))
        check_axioms(lines[1:], [f"{module}.exitValue", f"{module}.decreaseAndRange"])
        outcomes[name].update(axioms=lines[1:], interpreted_observations=states,
                              module_sha256=digest((scratch / f"{module}.olean").read_bytes()))
    stalled = run("Stalled", compile_module=False)
    require(stalled.returncode == 1 and "omega could not prove" in stalled.stdout,
            ("zero stride must fail decrease", stalled.stdout[-2000:]))
    outcomes["stalled"]["decrease_obligation"] = "kernel-refused"
    outcomes["stalled"]["positive_input_witness"] = {"remaining_before": 1, "remaining_after": 1}
    positive = run("BaselineProof")
    require(positive.returncode == 0 and not positive.stderr, positive.stdout)
    check_axioms(positive.stdout.splitlines(), ["baselinePinned"])
    wrong_contract = run("WrongContract", compile_module=False)
    require(wrong_contract.returncode == 1 and "unsolved goals" in wrong_contract.stdout and "1 = 0" in wrong_contract.stdout,
            ("changed result reaches genuine postcondition failure", wrong_contract.stdout))
    wrong_subject = run("WrongSubject", compile_module=False)
    require(wrong_subject.returncode == 1 and "Type mismatch" in wrong_subject.stdout and
            "ExactProof BaselineModel.subject BaselineModel.claim" in wrong_subject.stdout and
            "ExactProof ChangedResult.subject BaselineModel.claim" in wrong_subject.stdout,
            ("valid old theorem cannot adopt changed stored body identity", wrong_subject.stdout))
    outcomes["baseline"]["contract_axioms"] = positive.stdout.splitlines()
    outcomes["changed-result"]["contract_obligation"] = "kernel-refused-with-1-equals-0"
    proof = {name: source for name, source in sources.items()}
    return {"generated_sources": proof, "models": outcomes, "wrong_binding_of_valid_proof": "kernel-refused",
            "checked_proof_sha256": digest((scratch / "BaselineProof.olean").read_bytes())}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("server", "lean", "rustc", "boogie", "z3", "dotnet_root"):
        parser.add_argument(f"--{flag.replace('_', '-')}", required=True,
                            type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    helpers = pinned_inputs(args)
    with TemporaryDirectory(prefix="rt32-production-countdown-") as path:
        scratch = Path(path)
        variants = observe(args, scratch / "catalog")
        proof = proof_checks(args.lean, scratch / "proof", variants)
    require({(row["subject"]["domain_max"], row["subject"]["expected_result"]) for row in variants.values()} ==
            {(8, 0)}, "exact admitted numeric contract")
    print(json.dumps({"schema": "llmlang.rt32.production-spg-countdown.v1", "baseline": PIN,
                      "server_source": SERVER_SOURCE, "tools_sha256": TOOLS, "helpers_sha256": helpers,
                      "python": platform.python_version(), "variants": variants, "proof": proof},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
