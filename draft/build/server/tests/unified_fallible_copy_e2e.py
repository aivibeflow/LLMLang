"""Guarded copy via the shipped append, including caller-controlled refusal."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from bootstrap_fallible_output_e2e import TARGET
from mcp_e2e import scope
from unified_borrowed_update_e2e import inspect
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_owned_byte_vec_e2e import PLAIN
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_bounded_append_e2e import BUILD, CONTRACT, PACKAGE, clean_git_package, shipped_append
from unified_stdlib_vector_e2e import run_native_witness

SIGNATURE = '(input: ByteSlice, spare: USize, failure: U8) -> {"result":["ByteVec","U8"]}'


def source(writer, required):
    return f"""{{
        let count = slice::len(input);
        if count > 18446744073709551615usize - spare {{ return Err(failure); }}
        let reserved: Option<Allocation<U8>> = allocation::try_values(spare + count);
        match reserved {{
            Some(storage) => {{
                let mut output = storage;
                if !call("{writer}", "{required}", &mut output, input) {{ return Err(failure); }}
                Ok(allocation::into_values(output))
            }},
            None => Err(failure),
        }}
    }}"""


def expected(writer, required):
    def arithmetic(op, left, right):
        return dict(kind="checked_arithmetic", operator=op, left=left, right=right)

    def refuse(condition):
        return dict(kind="if", condition=condition, then_branch=[error], else_branch=[])

    error = dict(kind="return", value=dict(kind="err", operand=binding(2)))
    maximum = dict(kind="integer", ty="usize", value=str(2**64 - 1))
    limit = arithmetic("subtract", maximum, binding(1))
    capacity = arithmetic("add", binding(1), binding(3))
    call = dict(kind="direct_call", reference=dict(impl_hash=writer, required_contract_hash=required),
                signature=dict(parameters=["&mut Allocation<U8>", "Sequence<U8>"], result="bool",
                               argument_roles=["exclusive", "shared"]), arguments=[binding(6), binding(0)])
    owner = dict(kind="allocation_into_values", owner=binding(6))
    success = dict(pattern=dict(kind="some", payload=binding(5)), statements=[
        dict(kind="let", id=6, ty="Allocation<U8>", initializer=binding(5)),
        refuse(dict(kind="logical_not", operand=call)),
        dict(kind="return", value=dict(kind="ok", operand=owner)),
    ])
    return dict(encoding_version=1, body=dict(
        parameters=["Sequence<U8>", "usize", "u8"], result="Result<Vector<U8>, U8>", statements=[
            dict(kind="let", id=3, ty="usize", initializer=dict(kind="slice_len", operand=binding(0))),
            refuse(dict(kind="compare", operator="greater", left=binding(3), right=limit)),
            dict(kind="let", id=4, ty="Option<Allocation<U8>>",
                 initializer=dict(kind="allocation_try_values", capacity=capacity)),
            dict(kind="match", scrutinee=binding(4),
                 arms=[success, dict(pattern=dict(kind="none"), statements=[error])]),
        ]))


def edits(body, sig=SIGNATURE):
    function, api, binding_op = public_function(PACKAGE, "copy", sig, body)
    return [PLAIN, {**function, **TARGET}, api, {**binding_op, **TARGET}]


def check(client, ws, pin, writer):
    report = verify(client, ws)["report"]["report"]
    assert report["status"] == "VERIFIED", report
    checks = report["sequence_checks"]

    def receipt(item, kind):
        row, = [c for c in checks if c["implementation_hash"] == item and c["kind"] == kind]
        assert row["status"] == "VERIFIED" and not row.get("primitive_assumptions")
        return row

    leaf = receipt(writer, "body_conformance")
    owner = receipt(pin, "fallible_byte_copy")
    assert owner["owned_byte_provider"] == {k: leaf[k] for k in ("implementation_hash", "contract_hash", "rule_hash")}
    assert pin not in report.get("no_behavioral_obligations", [])


PAIR_SIGNATURE = '(directory: ByteSlice, suffix: ByteSlice, failure: U8) -> {"result":["ByteVec","U8"]}'


def pair_source(writer, contract):
    # Same two complete slices and order as bootstrap_spg_framing.helper_987d.
    body = source(writer, contract).replace("input", "directory").replace("spare", "slice::len(suffix)")
    step = next(line for line in body.splitlines() if "if !call" in line)
    return body.replace(step, step + "\n" + step.replace("directory", "suffix"))


def pair_expected(writer, contract):
    ast = expected(writer, contract)
    body = ast["body"]
    body["parameters"][1] = "Sequence<U8>"
    _, guard, reserve, match = body["statements"]
    length = dict(kind="slice_len", operand=binding(1))
    guard["condition"]["right"]["right"] = length
    reserve["initializer"]["capacity"]["left"] = length
    steps = match["arms"][0]["statements"]
    second = deepcopy(steps[1])
    second["condition"]["operand"]["arguments"][1] = binding(1)
    steps.insert(2, second)
    return ast


def author(client, pair=False):
    signature = PAIR_SIGNATURE if pair else SIGNATURE
    make = pair_source if pair else source
    projection = pair_expected if pair else expected

    def operations(text):
        return edits(text, signature)

    sig, original, contract = shipped_append()
    mutation = original.replace("allocation::push(output, *byte)", "allocation::push(output, 0u8)")
    assert mutation != original
    bad = apply(client, create(client, PACKAGE), "constant", [
        CONTRACT, *public_function(PACKAGE, "append", sig, mutation)])
    changed = make(bad["identities"]["append"], contract)
    refused = apply(client, bad, "false_copy", operations(changed), succeeds=False)
    assert "exact local bounded input copy" in refused["message"], refused
    counterexample = client.call("commit_workspace", scope(bad), succeeds=False)
    assert counterexample["code"] == "VerificationFailed", counterexample
    checks = counterexample["verification"]["report"]["report"]["sequence_checks"]
    assert checks and all("countermodel" in c["reason"] for c in checks)
    assert not client.call("inspect_spg", {})["packages"]

    ws = apply(client, create(client, PACKAGE), "append", [
        CONTRACT, public_function(PACKAGE, "append", sig, original)[0]])
    writer, required = (ws["identities"][key] for key in ("append", "plain"))
    assert required == contract
    if pair:
        # Wave6 selects this body for Linux. The local proof is portable.
        # A platform pin requires a package binding even on the same target.
        placed = public_function(PACKAGE, "linux_writer", sig, original)[0]
        staged = apply(client, ws, "placed", [{**placed, **TARGET, "provided_contract": required}])
        platform = staged["identities"]["linux_writer"]
        assert platform == "c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a"
        refused = apply(client, staged, "wrong_role", operations(make(platform, required)), succeeds=False)
        assert "platform-dependent calls require a binding" in refused["message"], refused
        # Keep the test publication free of unselected rows.
        ws = apply(client, create(client, PACKAGE), "local", [
            CONTRACT, public_function(PACKAGE, "append", sig, original)[0]])
        assert ws["identities"]["append"] == writer
    body = make(writer, required)
    ws = apply(client, ws, "owner", operations(body))
    pin = ws["identities"]["copy"]
    print("authored", pin)
    if pair:
        step = next(line for line in body.splitlines() if "output, suffix" in line)
        first = step.replace("suffix", "directory")
        for key, wrong in [
            ("wrong_second", body.replace(step, step.replace(writer, "2" * 64))),
            ("wrong_rule", body.replace(step, step.replace(required, "3" * 64))),
            ("no_second", body.replace(step, "")),
            ("reverse", body.replace(first + "\n" + step, step + "\n" + first)),
        ]:
            assert wrong != body
            error = apply(client, ws, key, operations(wrong)[:2], succeeds=False)
            assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
    extra = "slice::len(suffix)" if pair else "spare"
    specific = [
        ("repeated", "output, suffix", "output, directory"),
        ("swapped", "output, directory", "output, suffix"),
        ("wrong_size", "slice::len(suffix)", "slice::len(directory)"),
        ("partial", "output, suffix", "output, suffix[1..]"),
    ] if pair else [("suffix", "output, input", "output, input[1..]")]
    for key, before, after in [*specific,
        ("overflow", "count >", "count <"),
        ("boundary", "count >", "count >="),
        ("width", "15usize", "15u64"),
        ("short", extra + " + count", extra),
        ("growth", extra + " + count", extra + " + count + 1usize"),
        ("abort", "allocation::try_values", "allocation::values"),
        ("uninitialized", "let mut output = storage", "let mut output: Allocation<U8>"),
        ("alias", "if !call", "let other = &mut output; if !call"),
        ("move", "into_values(output)", "into_values(storage)"),
        ("duplicate", "if !call", "let second = output; if !call"),
        ("shared", "&mut output", "&output"),
        ("constructor", "storage", "None"),
        ("escape", "into_values(output)", "into_values(&mut output)"),
        ("ignored", "if !call", "if call"),
        ("lost_error", "None => Err(failure)", "None => Err(0u8)"),
        ("stale", required, "1" * 64),
        ("missing", writer, "2" * 64),
        ("wrong_provider", writer, pin),
    ]:
        assert before in body
        error = apply(client, ws, key, operations(body.replace(before, after))[:2], succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
    for key, change in [
        ("wrong_target", {"arch": "", "os": ""}),
        ("wrong_contract", {"provided_contract": required}),
        ("wrong_input", {"signature": signature.replace("ByteSlice", "ByteVec")}),
    ]:
        ops = operations(body)[:2]
        ops[1].update(change)
        error = apply(client, ws, key, ops, succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
    assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    alt = body.replace("U8>>", "U8> >").replace("storage", "buffer")
    alt = alt.replace("count", "length").replace("let mut", "// move\nlet   mut")
    ws = apply(client, ws, "renamed", operations(alt)[:2])
    assert ws["identities"]["copy"] == pin
    check(client, ws, pin, writer)
    pub = publish(client, ws)
    tables = inspect(client)
    row = tables["functions"][pin]
    assert row["canonicalTextVersion"] == 1 and "let mut output = storage;" in row["canonicalBody"]
    assert row["semanticBody"] == projection(writer, required), row
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", projection(writer, required))
    assert pin == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"], **TARGET,
    })
    print("published", pub["version_hash"], row["bodyHash"], "append", writer)
    return pub, tables, (pin, writer)


def native(root, built, level, pair):
    assert set(built["exports"]) == {"stdlib.copy"}, built["exports"]
    driver = Path(__file__).with_name("fixtures") / "fallible_copy_driver.rs"
    witness = driver.read_text()
    if pair:
        witness = witness.split("fn main()")[0] + driver.with_name("fallible_pair_main.rs").read_text()
    run_native_witness(root, built, level, "capacity",
                       witness.replace("__copy_symbol", built["exports"]["stdlib.copy"]))


def exercise(binary, root, pair=False):
    versions = []
    for store in ("file", "sqlite"):
        with session(binary, root / ("author-" + store), store) as client:
            pub, tables, ids = author(client, pair)
            versions.append((pub["version_hash"], tables, ids, clean_git_package(root / ("git-" + store), pub)))
    assert versions[0][0] == versions[1][0]
    assert versions[0][1]["functions"] == versions[1][1]["functions"]
    for store, (version, tables, ids, package) in zip(("sqlite", "file"), versions):
        state = root / store
        with session(binary, state, store) as client:
            restored = client.call("import_package", {"path": str(package)})
            assert restored["verification_status"] == "unchecked" and restored["version_hash"] == version
        with session(binary, state, store) as client:
            assert inspect(client) == tables
            stale = client.call("build_package", {**BUILD, "expected_version_hash": ids[0]}, succeeds=False)
            assert stale["code"] == "MissingDependency", stale
            for level in (0, 3):
                built = client.call("build_package", {**BUILD, "optimize": bool(level), "expected_version_hash": version})
                native(root, built, level, pair)
            ws = client.call("open_workspace", {"package_name": PACKAGE})
            ws = apply(client, ws, "replay", edits(tables["functions"][ids[0]]["canonicalBody"], PAIR_SIGNATURE if pair else SIGNATURE)[:2])
            assert ws["identities"]["copy"] == ids[0]
            check(client, ws, *ids)
            print(store, "restored, verified and executed O0/O3")


if __name__ == "__main__":
    for pair in (False, True):
        with TemporaryDirectory() as temp:
            exercise(Path(sys.argv[1]).resolve(), Path(temp), pair)
