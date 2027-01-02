"""Reconstruct one archived caller. Run from this directory with assertions enabled."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

if not __debug__:
    raise RuntimeError("Assertions required")


def encode(item):
    return json.dumps(item, sort_keys=True, separators=(",", ":")).encode()


def digest(item):
    return sha256(encode(item)).hexdigest()


def trace():
    subprocess.run(["sha256sum", "--quiet", "-c", "inputs.sha256"], check=True)
    spg = json.loads(Path("../STORED-CALLEE-ISSUER-01/evidence.json").read_text())["ordinary_spg"]
    directory = Path("../STORED-CALLEE-CHECKER-REPLAY-01")
    replay = json.loads((directory / "evidence.json").read_text())
    edge = spg["edge"]
    caller, callee, contract = [edge[k] for k in ("caller", "callee", "required_contract_hash")]
    assert spg["caller_signature"] == spg["callee_signature"] == "() -> I64"
    assert replay["caller"] == spg["caller_body"] == f'{{ return call("{callee}", "{contract}"); }}'
    assert replay["callee"] == spg["callee_body"]
    literal = int(re.fullmatch(r"\{ return (\d+); \}", replay["callee"])[1])
    rule = spg["rule"]
    assert rule["contractHash"] == contract and rule["kind"] == "ensures"
    goal = int(re.fullmatch(r"result == (\d+)", rule["predicate"]["expression"])[1])
    assert goal == literal == 42
    scope = spg["scope_context"]
    assert scope["caller_provided_contract_hash"] == scope["callee_provided_contract_hash"] == contract
    assert scope["dependencies"] == {}
    context = digest(["llmlang-verification-context/v1", scope])
    native = dict(kind="call_compatibility", caller_impl_hash=caller, callee_impl_hash=callee,
                  caller_required_contract_hash=contract, verification_context_hash=context)
    oid = digest(["llmlang-verification-obligation/v1", native])
    assert oid == "d788bb5d7c6c63ffd447b582a0b2dfcdd82e75d0327c96679cc11d97487a12dd"
    assert replay["exact"] == spg["obligation"] == dict(
        callerImplHash=caller, calleeImplHash=callee, callerRequiredContractHash=contract,
        verificationContextHash=context, obligationHash=oid, kind="call_compatibility")
    wire = replay["exact_source_wire"]
    query = sha256(wire.encode()).hexdigest()
    assert query == "06e78abc57598a4f115a195cbe8bb2f819844bdcbfd089f997ea04c1a7349a6c"
    phases = replay["ordinary_phases"]
    assert {k for k, row in phases.items() if "query" not in row} == {"restored_commit"}
    assert [row["query"] for row in phases.values() if "query" in row] == [query] * 6
    main, provider = ["function_" + sha256(f"{impl}:{contract}".encode()).hexdigest()
                      for impl in (caller, callee)]
    blocks = {part.split("(")[0]: part for part in wire.split("procedure ")[1:]}
    body = blocks["body_" + provider]
    user = blocks["body_" + main]
    assert f"result_error := 0;\n  result_value := {literal};\n  return;" in body
    assert f"call tmp_0, tmp_1 := required_body_{provider}();" in user
    assert "if (tmp_1 != 0) { result_error := tmp_1; return; }\n  result_value := tmp_0;" in user
    for block in (body, user, blocks["required_body_" + provider]):
        assert f"ensures ((result_error == 0 && ((result_value == {goal}))));" in block
    rows = []
    for seed in (37, 91):
        archive = json.loads((directory / f"exact-{seed}.json").read_text())
        assert {run["obligationHash"] for run in archive["origin_archive"]} == {oid}
        rows.append(archive["binding_rows"])
    assert rows[0] == rows[1] and rows[0]["candidate"] == rows[0]["published"]
    old, new = [list(rows[0][phase].values()) for phase in ("origin", "published")]
    (a,), (b,) = old, new
    assert a["implHash"] == caller and a != b and dict(a, versionHash=b["versionHash"]) == b
    proof = check_lean(literal, goal)
    return dict(domain="RT32 isolated test only", obligation=oid, edge=edge,
                query=query, symbols=[main, provider], proof=proof,
                consumed=["value", "error"]), [a, b]


def check_lean(literal, goal):
    lean = Path(os.environ["LEAN"])
    binary = sha256(lean.read_bytes()).hexdigest()
    assert binary == "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
    source = f"""def provider : Int × Int := ({literal}, 0)
noncomputable def caller (p : Int × Int) : Int × Int :=
  Int.rec (motive := fun _ => Int × Int)
    (fun n => Nat.rec (motive := fun _ => Int × Int) (p.1, 0) (fun _ _ => (0, p.2)) n)
    (fun _ => (0, p.2)) p.2
theorem modular (p : Int × Int) (v : p.1 = {goal}) (e : p.2 = 0) :
    caller p = ({goal}, 0) := by
  have hp : p = ({goal}, 0) := Eq.trans (congrArg (fun a => (a, p.2)) v) (congrArg (Prod.mk ({goal} : Int)) e)
  exact Eq.trans (congrArg caller hp) rfl
theorem value : provider.1 = {goal} := rfl
theorem error : provider.2 = 0 := rfl
theorem composed : caller provider = ({goal}, 0) := modular provider value error
#print axioms modular
#print axioms value
#print axioms error
#print axioms composed
"""
    results = {}
    with tempfile.TemporaryDirectory() as scratch:
        for case, text in {
            "exact": source, "changed": source.replace(f"({literal},", f"({literal+1},", 1),
            "no_value": source.split("theorem modular")[0] +
                        f"example : caller ({goal+1}, 0) = ({goal}, 0) := rfl\n",
            "no_error": source.split("theorem modular")[0] +
                        f"example : caller ({goal}, 1) = ({goal}, 0) := rfl\n",
        }.items():
            Path(scratch, "Test.lean").write_text(text)
            run = subprocess.run([lean, "Test.lean"], cwd=scratch, capture_output=True,
                                 text=True, timeout=30)
            out = run.stdout + run.stderr
            results[case] = [run.returncode, out]
            if case == "exact":
                assert run.returncode == 0 and out.splitlines() == [
                    f"'{name}' does not depend on any axioms"
                    for name in ("modular", "value", "error", "composed")], out
            else:
                assert run.returncode == 1 and "rfl" in out, out
    return dict(lean=binary, source=source, checks=results)


if __name__ == "__main__":
    print(json.dumps(trace(), indent=2))
