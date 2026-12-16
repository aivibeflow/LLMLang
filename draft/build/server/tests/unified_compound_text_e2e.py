"""Replay supported compound text independently of the Linux I/O admission tests."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package, exercise
from unified_stdlib_vector_e2e import run_native_witness

TARGET = "linux-x86_64"


def record_choice(owner, failure, types=None):
    ok = f'{{"struct_impl_hash":"{owner}"}}'
    err = f'{{"struct_impl_hash":"{failure}"}}'
    signature = f'(keep: Bool, file: {ok}, failure: {err}) -> {{"result":[{ok},{err}]}}'
    owner_type, failure_type = types or (owner, failure)
    body = f"""{{ let kept: Record_{owner_type} = file;
        let rejected: Record_{failure_type} = failure;
        if keep {{ return Ok(kept); }} Err(rejected) }}"""
    return signature, body


def archived(table):
    return json.loads((DRAFT / "packages" / "stdlib" / f"{table}.json").read_text())


def authored_records(client, workspace, name, stock):
    if stock:
        archive = {row["canonicalDeclaration"]["name"]: row for row in archived("structures")}
        owned = [archive[f"stdlib.{record}"] for record in ("DecimalDigits", "TransferError")]
        constant_pin = owned[1]["canonicalDeclaration"]["fields"][0]["kind"]["constantHash"]
        enum = next(row for row in archived("constants") if row["constantHash"] == constant_pin)
        variants = enum["canonicalDeclaration"]["enumeration"]["variants"]
        cause_name = enum["name"]
    else:
        variants = [{"name": "Interrupted"}, {"name": "WriteZero"}]
        cause_name = f"{name}.Cause"
    workspace = apply(client, workspace, "failure-kind", [{
        "op": "put_enum", "id": "cause", "name": cause_name, "copy_policy": "copyable",
        "variants": [{**variant, "payload": []} for variant in variants],
    }])
    cause = workspace["identities"]["cause"]
    if stock:
        assert cause == constant_pin
        declarations = []
        for label, row in zip(("Owner", "Failure"), owned):
            definition = row["canonicalDeclaration"]
            fields = [{"name": field["name"], "type": field["kind"].get("scalar") or
                       {"constant_hash": field["kind"]["constantHash"]}} for field in definition["fields"]]
            declarations.append({"op": "put_structure", "id": label, "name": definition["name"],
                "fields": fields, "parents": [], "copy_policy": definition["copyPolicy"]})
    else:
        declarations = [
            {"op": "put_structure", "id": "Owner", "name": f"{name}.Owner",
             "fields": [{"name": "token", "type": "I32"}], "parents": [], "copy_policy": "forbidden"},
            {"op": "put_structure", "id": "Failure", "name": f"{name}.Failure",
             "fields": [{"name": "cause", "type": {"constant_hash": cause}},
                        {"name": "transferred", "type": "U64"}],
             "parents": [], "copy_policy": "forbidden"},
        ]
    workspace = apply(client, workspace, "owned-declarations", declarations)
    owner, failure = (workspace["identities"][kind] for kind in ("Owner", "Failure"))
    if stock:
        tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "mode": "raw"})["tables"]
        for new, old in zip((owner, failure), owned):
            current = tables["structures"][new]["canonicalDeclaration"]
            previous = old["canonicalDeclaration"]
            assert all(current[key] == previous[key] for key in ("name", "fields", "copyPolicy")), current
        print(f"Exact declaration mapping: {owned[0]['structImplHash']} → {owner}; "
              f"{owned[1]['structImplHash']} → {failure}", flush=True)
    return workspace, owner, failure, cause


def stock_body(prefix):
    source = next(row for row in archived("functions") if row["implHash"].startswith(prefix))
    signature = next(row["functionSignatureContent"] for row in archived("function_signatures")
                     if row["functionSignatureHash"] == source["functionSignatureHash"])
    return signature, source["canonicalBody"], source["providedContractHash"]


def compound_projections(client, workspace, owner):
    def field(pin, result="U8"):
        return f'(digits: {{"struct_impl_hash":"{pin}"}}) -> {result}'

    def projection(name, signature, text):
        changes = public_function("stdlib", name, signature, text)
        for change in changes:
            if change["op"] in ("put_function", "bind"):
                change.update(arch="x86_64", os="linux")
        return changes

    ordinary = {"op": "put_contract", "id": "plain", "rules": []}
    signature, source, contract = stock_body("0f467c51")
    read = "{ return digits.digit_19; }"
    moved = "{ let owned = digits; return owned.digit_19; }"
    for label, operations, diagnostic in (
        ("wrong-structure-pin", [ordinary, *projection("field", field("a" * 64), read)], "missing structure pin"),
        ("wrong-member", [ordinary, *projection("field", field(owner), read.replace("digit_19", "digit_20"))],
         "unknown record member"),
        ("wrong-result", [ordinary, *projection("field", field(owner, "U16"), read)], "return type mismatch"),
        ("wrong-move", [ordinary, *projection("moved_field", field(owner), moved.replace("owned.digit", "digits.digit"))],
         "moved alias"),
        ("wrong-match", [ordinary, *projection("result_ok", signature, source.replace("Some(item)", "None"))],
         "by-value match"),
        ("borrowed-payload", [ordinary, *projection("result_ok", signature, source.replace("Ok(item)", "Ok(ref item)"))],
         "compound pattern"),
        ("false-contract", [
            {**ordinary, "rules": [{"kind": "ensures", "predicate": "true"}]},
            *projection("result_ok", signature, source),
        ], "empty provided contract"),
    ):
        refused = apply(client, workspace, label, operations, succeeds=False)
        assert diagnostic in refused["message"], refused
        state = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert state["revision"] == workspace["revision"]
        assert not state["exports"]

    source_operations = [
        *projection("result_ok", signature, source), *projection("field", field(owner), read),
        *projection("moved_field", field(owner), moved),
    ]
    spaced_operations = [
        projection("result_ok", signature, source.replace("match value", "match /* trivia */ value"))[0],
        projection("field", field(owner), "{ return  digits . digit_19 ; }")[0],
        projection("moved_field", field(owner), "{ let owned=digits; return  owned . digit_19 ; }")[0],
    ]
    return source_operations, spaced_operations, contract


def check_compound_projections(tables, staged, contract, owner_type):
    result = tables["functions"][staged["identities"]["result_ok"]]
    field = tables["functions"][staged["identities"]["field"]]
    moved = tables["functions"][staged["identities"]["moved_field"]]
    binding = lambda id_: {"kind": "binding", "id": id_}
    def arm(pattern, value):
        return {"pattern": pattern, "statements": [{"kind": "return", "value": value}]}
    expected = {"encoding_version": 1, "body": {
        "parameters": ["Result<T, U>"], "result": "Option<T>", "statements": [
            {"kind": "match", "scrutinee": binding(0), "arms": [
                arm({"kind": "ok", "payload": binding(1)}, {"kind": "some", "operand": binding(1)}),
                arm({"kind": "err", "payload": {"kind": "wildcard"}}, {"kind": "none", "payload": "T"}),
            ]},
        ],
    }}
    expected_field = {"encoding_version": 1, "body": {
        "parameters": [f"Record_{owner_type}"], "result": "u8", "statements": [
            {"kind": "return", "value": {"kind": "field_access", "base": binding(0),
                                         "field": "digit_19", "ty": "u8"}},
        ],
    }}
    assert result["providedContractHash"] == contract
    expected_move = json.loads(json.dumps(expected_field))
    read = expected_move["body"]["statements"][0]
    read["value"]["base"] = binding(1)
    expected_move["body"]["statements"].insert(0, {
        "kind": "let", "id": 1, "ty": f"Record_{owner_type}", "initializer": binding(0),
    })
    for row, projected in ((result, expected), (field, expected_field), (moved, expected_move)):
        assert row["canonicalTextVersion"] == 1
        assert row["semanticBody"] == projected, row
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", projected)
        print(f"Named compound {row['implHash']} BodyHash {row['bodyHash']}", flush=True)
    assert result["canonicalBody"] == "{\n    match value { Ok(item) => Some(item), Err(_) => None }\n}"
    assert field["canonicalBody"] == "{\n    return digits.digit_19;\n}"
    assert moved["canonicalBody"] == "{\n    let owned = digits;\n    return owned.digit_19;\n}"


def check_structural_result(server, work, stock=False):
    name = "stdlib" if stock else "record_outcome"
    with session(server, work / "author") as client:
        workspace = create(client, name)
        workspace, owner, failure, cause = authored_records(client, workspace, name, stock)
        if stock:
            no_layout = public_function(name, "field", f'(digits: {{"struct_impl_hash":"{owner}"}}) -> U8',
                                        "{ return digits.digit_19; }")[0]
            no_layout.update(arch="x86_64", os="linux")
            refused = apply(client, workspace, "missing-layout", [
                {"op": "put_contract", "id": "plain", "rules": []}, no_layout,
            ], succeeds=False)
            assert "missing exact record field layout" in refused["message"], refused
        abi = {"abi": "linux-x86_64-sysv", "version": 1}
        layouts = []
        for kind, declaration in (("owner", owner), ("failure", failure)):
            layouts.extend([
                {"op": "put_structure_layout", "id": kind + "_layout", "structure": declaration,
                 "target_abi_profile": abi, "fields": []},
                {"op": "put_structure_type", "id": kind + "_type", "layout": local(kind + "_layout")},
            ])
        workspace = apply(client, workspace, "owned-layouts", layouts)
        types = tuple(workspace["identities"][kind] for kind in ("owner_type", "failure_type"))
        signature, body = record_choice(owner, failure, types)
        if stock:
            projected, spaced_projections, contract = compound_projections(client, workspace, owner)
        else:
            projected, spaced_projections = [], []

        def operations(text):
            changes = public_function(name, "choose", signature, text)
            for change in changes:
                if change["op"] in ("put_function", "bind"):
                    change.update(arch="x86_64", os="linux")
            return [{"op": "put_contract", "id": "plain", "rules": []}, *changes]

        for label, text, diagnostic in (
            ("wrong-type", body.replace(f"Record_{types[0]}", f"Record_{types[1]}"), "declared host layout"),
            ("wrong-variant", body.replace("Ok(kept)", "Err(kept)"), "declared variant"),
            ("wrong-owner", body.replace("Err(rejected)", "Err(kept)"), "move its declared record"),
            ("reused-binding", body.replace("= failure", "= file"), "reused binding"),
        ):
            refused = apply(client, workspace, label, operations(text), succeeds=False)
            assert diagnostic in refused["message"], refused
            assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == workspace["revision"]
        staged = apply(client, workspace, "move-result", [*operations(body), *projected])
        verify(client, staged)
        package = publish(client, staged)
        pin = staged["identities"]["choose"]
        tables = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
        entry = tables["functions"][pin]
        if stock:
            check_compound_projections(tables, staged, contract, types[0])
        ok, err = (f"Record_{kind}" for kind in types)
        result = f"Result<{ok}, {err}>"
        binding = lambda id_: {"kind": "binding", "id": id_}
        expected = {"encoding_version": 1, "body": {"parameters": ["bool", ok, err], "result": result, "statements": [
            {"kind": "let", "id": 3, "ty": ok, "initializer": binding(1)},
            {"kind": "let", "id": 4, "ty": err, "initializer": binding(2)},
            {"kind": "if", "condition": binding(0), "else_branch": [], "then_branch": [
                {"kind": "return", "value": {"kind": "ok", "operand": binding(3)}}]},
            {"kind": "return", "value": {"kind": "err", "operand": binding(4)}},
        ]}}
        assert entry["semanticBody"] == expected
        assert entry["bodyHash"] == digest("llmlang-semantic-ast/v1", expected)
        assert entry["canonicalTextVersion"] == 1
        assert entry["canonicalBody"] == (
            f"{{\n    let kept: {ok} = file;\n    let rejected: {err} = failure;\n"
            "    if keep { return Ok(kept); }\n    Err(rejected)\n}"
        )
        selected = [tables["structure_layouts"][workspace["identities"][kind + "_layout"]] for kind in ("owner", "failure")]
        expected_layouts = [(list(range(20)), 20, 1) if stock else ([0], 4, 4), ([0, 8], 16, 8)]
        for row, (offsets, size, alignment) in zip(selected, expected_layouts):
            layout = row["layoutDescriptor"]
            geometry = ([int(offset) for offset in layout["fieldOffsets"]],
                        int(layout["size"]), int(layout["alignment"]))
            assert geometry == (offsets, size, alignment), row
        dump = Path(package["package_path"]) / "functions.dump"
        first = dump.read_bytes()
        reopened = client.call("open_workspace", {"package_name": name})
        spaced = apply(client, reopened, "formatting-only",
                      [*operations(body.replace("let kept:", "\n  let    kept :"))[:2], *spaced_projections])
        assert spaced["identities"]["choose"] == pin
        if stock:
            for id_ in ("result_ok", "field", "moved_field"):
                assert spaced["identities"][id_] == staged["identities"][id_]
        assert publish(client, spaced)["version_hash"] == package["version_hash"]
        assert dump.read_bytes() == first
        if stock:
            altered = client.call("open_workspace", {"package_name": name})
            changed_read = {**projected[3], "id": "changed_field", "canonical_body": "{ return digits.digit_18; }"}
            altered = apply(client, altered, "changed-field", [
                {"op": "put_contract", "id": "plain", "rules": []}, changed_read,
            ])
            changed_pin = altered["identities"]["changed_field"]
            changed = client.call("inspect_spg", {"workspace_id": altered["workspace_id"], "mode": "raw"})
            changed_row = changed["tables"]["functions"][changed_pin]
            original = tables["functions"][staged["identities"]["field"]]
            expected = json.loads(json.dumps(original["semanticBody"]))
            expected["body"]["statements"][0]["value"]["field"] = "digit_18"
            assert changed_row["semanticBody"] == expected
            assert changed_row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected)
            assert changed_row["bodyHash"] != original["bodyHash"]
        build_args = {"target": TARGET, "package_name": name}
        receipts = {level: client.call("build_package", {**build_args, "optimize": bool(level)})["build_inputs"]
                    for level in (0, 3)}

    for backend in ("file", "sqlite"):
        restored = clean_git_package(work / backend, package)
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(restored)})["version_hash"] == package["version_hash"]
            restored_tables = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
            assert restored_tables["functions"] == tables["functions"]
            for table in ("structures", "structure_layouts", "structure_types"):
                assert restored_tables[table] == tables[table]
            for level, receipt in receipts.items():
                built = client.call("build_package", {**build_args, "optimize": bool(level),
                                    "expected_build_inputs": receipt})
                assert built["build_inputs"] == receipt
                symbol = built["exports"][f"{name}.choose"]
                fields = ", ".join(f"digit_{i:02}: {i}" for i in range(20)) if stock else "token: 17"
                field, value = ("digit_19", 19) if stock else ("token", 17)
                extra = ""
                if stock:
                    result_symbol = built["exports"]["stdlib.result_ok"]
                    field_symbol = built["exports"]["stdlib.field"]
                    moved_symbol = built["exports"]["stdlib.moved_field"]
                    extra = f"""
    use std::rc::Rc;
    let token = Rc::new(37);
    let same = llmlang_native::{result_symbol}::<Rc<u8>, Rc<u8>>(Ok(Rc::clone(&token))).unwrap();
    assert!(Rc::ptr_eq(&same, &token));
    assert_eq!(Rc::strong_count(&token), 2);
    drop(same);
    assert!(llmlang_native::{result_symbol}::<Rc<u8>, Rc<u8>>(Err(Rc::clone(&token))).is_none());
    assert_eq!(Rc::strong_count(&token), 1);
    assert_eq!(llmlang_native::{field_symbol}(Owner {{ {fields} }}), 19);
    assert_eq!(llmlang_native::{moved_symbol}(Owner {{ {fields} }}), 19);
"""
                run_native_witness(work, built, level, backend, f"""
use llmlang_native::{{Record_{owner} as Owner, Record_{failure} as Failure, Constant_{cause} as Cause}};
fn main() {{
    assert_eq!(std::mem::size_of::<Owner>(), {expected_layouts[0][1]});
    assert_eq!(std::mem::align_of::<Owner>(), {expected_layouts[0][2]});
    assert_eq!(std::mem::size_of::<Failure>(), 16);
    assert_eq!(std::mem::align_of::<Failure>(), 8);
    assert_eq!(std::mem::offset_of!(Failure, transferred), 8);
    let result = llmlang_native::{symbol}(true, Owner {{ {fields} }},
        Failure {{ cause: Cause::Interrupted, transferred: 9 }});
    assert_eq!(result.ok().unwrap().{field}, {value});
    let result = llmlang_native::{symbol}(false, Owner {{ {fields} }},
        Failure {{ cause: Cause::WriteZero, transferred: 19 }});
    let failure = result.err().unwrap();
    assert_eq!(failure.transferred, 19);
    assert_eq!(failure.cause, Cause::WriteZero);
    {extra}
}}
""")
    print(f"Owned structural Result {pin}, BodyHash {entry['bodyHash']}, verified both branches through File and SQLite O0/O3")


def check_sum_try(server, work):
    name = "pure_sum_propagation"
    cases = {
        "option": ("Option<Bool>", "Option<Bool>", "Some"),
        "result": ('"Result<Bool, I32>"', "Result<Bool, I32>", "Ok"),
    }
    with session(server, work / "author") as client:
        workspace = create(client, name)
        plain = {"op": "put_contract", "id": "plain", "rules": []}
        operations = {}
        for label, (signature_type, _, constructor) in cases.items():
            signature = f"(candidate: {signature_type}) -> {signature_type}"
            source = f"{{ let payload = candidate?; {constructor}(payload) }}"
            operations[label] = public_function(name, label, signature, source)
        option, result = (operations[label][0] for label in cases)
        for label, function, diagnostic in (
            ("discard-payload", {**option, "canonical_body": "{ let payload = candidate?; Some(false) }"},
             "return of its success payload"),
            ("change-variant", {**result, "canonical_body": "{ let payload = candidate?; Err(0i32) }"},
             "return of its success payload"),
            ("change-error-type", {**result, "signature": '(candidate: "Result<Bool, Bool>") -> "Result<Bool, I32>"'},
             "unified profile does not admit"),
        ):
            error = apply(client, workspace, label, [plain, function], succeeds=False)
            assert diagnostic in error["message"], error
            assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == workspace["revision"]
        staged = apply(client, workspace, "sum-propagation", [plain, *operations["option"], *operations["result"]])
        verify(client, staged)
        publication = publish(client, staged)
        package = {"package_name": name}
        rows = client.call("inspect_spg", {**package, "mode": "raw"})["tables"]["functions"]
        binding = lambda id_: {"kind": "binding", "id": id_}
        for label, (_, ty, constructor) in cases.items():
            row = rows[staged["identities"][label]]
            expected = {"encoding_version": 1, "body": {
                "parameters": [ty], "result": ty, "statements": [
                    {"kind": "let", "id": 1, "ty": "bool",
                     "initializer": {"kind": "try", "operand": binding(0)}},
                    {"kind": "return", "value": {"kind": constructor.lower(), "operand": binding(1)}},
                ],
            }}
            assert row["semanticBody"] == expected, row
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected)
            assert row["implHash"] == digest("llmlang-implementation/v2", {
                "function_signature_hash": row["functionSignatureHash"],
                "body_hash": row["bodyHash"],
                "provided_contract_hash": row["providedContractHash"],
            })
            assert row["canonicalTextVersion"] == 1
            assert row["canonicalBody"] == f"{{\n    let payload = candidate?;\n    {constructor}(payload)\n}}"
        dump = Path(publication["package_path"]) / "functions.dump"
        original = dump.read_bytes()
        reopened = client.call("open_workspace", package)
        spaced = apply(client, reopened, "trivia-only", [plain, *(
            {**changes[0], "canonical_body": changes[0]["canonical_body"].replace("candidate?", "candidate /* trivia */ ?")}
            for changes in operations.values()
        )])
        assert all(spaced["identities"][label] == staged["identities"][label] for label in cases)
        assert publish(client, spaced)["version_hash"] == publication["version_hash"]
        assert dump.read_bytes() == original
        checkout = clean_git_package(work / "git", publication)
    for backend in ("file", "sqlite"):
        with session(server, work / backend, backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            restored = client.call("import_package", {"path": str(checkout)})
            assert restored["version_hash"] == publication["version_hash"]
            assert client.call("inspect_spg", {**package, "mode": "raw"})["tables"]["functions"] == rows
            for level in (0, 3):
                built = client.call("build_package", {**package, "target": TARGET, "optimize": bool(level)})
                option_symbol, result_symbol = (built["exports"][f"{name}.{label}"] for label in cases)
                run_native_witness(work, built, level, backend, f"""
fn main() {{
    for value in [false, true] {{
        assert_eq!(llmlang_native::{option_symbol}(Some(value)), Some(value));
        assert_eq!(llmlang_native::{result_symbol}(Ok(value)), Ok(value));
    }}
    assert_eq!(llmlang_native::{option_symbol}(None), None);
    for error in [i32::MIN, -1, 0, i32::MAX] {{
        assert_eq!(llmlang_native::{result_symbol}(Err(error)), Err(error));
    }}
}}
""")
    print("Pure Option and Result propagation verified through File and SQLite O0/O3", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-compound-text-") as directory:
        work = Path(directory)
        binary = args.server.resolve(strict=True)
        for backend in ("file", "sqlite"):
            option = work / f"option-{backend}"
            option.mkdir()
            result = exercise(binary, option, backend)
            print(f"Stock first_byte from {backend}: {result}", flush=True)
        check_structural_result(binary, work / "owned-result")
        check_structural_result(binary, work / "stock-records", stock=True)
        check_sum_try(binary, work / "sum-try")
