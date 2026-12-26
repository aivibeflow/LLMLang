"""Publish the stored calculator operations as named scalar text through MCP."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_decimal_reference import arithmetic, binding, integer, local as ast_local, return_value
from bootstrap_length_reference import fingerprint
from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import author as author_pure_entry, publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

PACKAGE = "named_calculator"
OPERATORS = {"+": "add", "-": "subtract", "*": "multiply", "/": "divide"}


def stock_calculator():
    stock = DRAFT / "examples" / "0003-calculator"

    def read(table):
        return json.loads((stock / f"{table}.json").read_text())

    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in read("function_signatures")}
    rules = read("contract_rules")
    found = {}
    for row in read("functions"):
        for operator, name in OPERATORS.items():
            if row["canonicalBody"] != f"{{ return left {operator} right; }}":
                continue
            function_rules = []
            for rule in rules:
                if rule["contractHash"] == row["providedContractHash"]:
                    entry = {"kind": rule["kind"]}
                    if "predicate" in rule:
                        entry["predicate"] = rule["predicate"]["expression"]
                    if "errorLabel" in rule:
                        entry["error_label"] = rule["errorLabel"]
                    function_rules.append(entry)
            assert signatures[row["functionSignatureHash"]] == "(left: I64, right: I64) -> I64"
            found[name] = (row, function_rules)
    assert set(found) == set(OPERATORS.values())
    return found


def operations(stock, *, renamed=False, whitespace=False, historical=False, restage=False):
    result = []
    if historical:
        result.append({"op": "set_version", "version": "1", "expected_version": None})
    for name, (row, rules) in sorted(stock.items()):
        declaration = {"op": "put_contract", "id": name + "_rules", "rules": rules}
        result.append(declaration)
        source = row["canonicalBody"]
        if whitespace:
            source = source.replace("{ ", "{\n  // retained names\n  ").replace(" right", "    right")
        changes = public_function(PACKAGE, name, "(left: I64, right: I64) -> I64", source)
        result += [with_contract(change, declaration["id"], historical) for change in changes]
        if name == "add" and not historical:
            label = "subtotal" if renamed else "total"
            body = f"{{ let {label} = left + right; return {label}; }}"
            if whitespace:
                body = "\n" + body.replace("let ", "\n let   ") + "\n"
            changes = public_function(PACKAGE, "named_local", "(left: I64, right: I64) -> I64", body)
            result += [with_contract(change, declaration["id"], historical) for change in changes]
    if restage:
        return [change for change in result if change["op"] in ("put_contract", "put_function")]
    return result


def with_contract(operation, name, historical):
    value = local(name)
    if operation["op"] == "put_function":
        operation["provided_contract"] = value
    if operation["op"] == "put_interface":
        operation["public_contract"] = value
        if historical:
            operation.pop("signature")
    return operation


def inspect(client, changes, stock):
    tables = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    rows = {name: tables["functions"][changes["identities"][name]] for name in (*stock, "named_local")}
    for name, row in rows.items():
        operator = "add" if name == "named_local" else name
        original = stock[operator][0]
        assert row["functionSignatureHash"] == original["functionSignatureHash"]
        assert row["providedContractHash"] == original["providedContractHash"]
        expr = arithmetic(operator, binding(0), binding(1))
        statements = [return_value(expr)] if name != "named_local" else [
            ast_local(2, "i64", expr), return_value(binding(2)),
        ]
        assert row["canonicalTextVersion"] == 1 and "left" in row["canonicalBody"] and "right" in row["canonicalBody"]
        assert row["bodyHash"] == fingerprint(["i64", "i64"], "i64", *statements)
        assert row["implHash"] == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"],
            "body_hash": row["bodyHash"], "provided_contract_hash": row["providedContractHash"],
        })
        assert tables["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"] == (
            "(left: I64, right: I64) -> I64"
        )
    return rows


def native(work, artifact, level, mode):
    checks = []
    for name, method in (("add", "checked_add"), ("subtract", "checked_sub"),
                         ("multiply", "checked_mul"), ("divide", "checked_div")):
        symbol = artifact["exports"][f"{PACKAGE}.{name}"]
        label = 'if right == 0 { "DivisionByZero" } else { "ArithmeticOverflow" }' if name == "divide" else '"ArithmeticOverflow"'
        checks.append(f"""assert_eq!(
            llmlang_native::{symbol}(left, right).map_err(|error| format!("{{error:?}}")),
            left.{method}(right).ok_or_else(|| ({label}).to_owned())
        );""")
    if f"{PACKAGE}.named_local" in artifact["exports"]:
        symbol = artifact["exports"][f"{PACKAGE}.named_local"]
        checks.append(f"assert_eq!(llmlang_native::{symbol}(left, right).ok(), left.checked_add(right));")
    run_native_witness(work, artifact, level, mode, f"""
fn main() {{
    let samples: [i64; 9] = [i64::MIN, i64::MIN + 1, -7, -1, 0, 1, 4, i64::MAX - 1, i64::MAX];
    for left in samples {{
        for right in samples {{
            {" ".join(checks)}
        }}
    }}
}}
""")


def check_exit_status(executable, work):
    # Reuse the existing published MCP cycle example. Its entry performs
    # only two scalar calls and exits with 2 + 1.
    with session(executable, work / "entry-author") as client:
        provider, publication = author_pure_entry(client)
        name = publication["package_name"]
        package = {"package_name": name}
        view = client.call("inspect_spg", {**package, "mode": "raw"})["tables"]
        entry, = (row for row in view["functions"].values()
                  if view["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
                  == "() -> ExitStatus")
        direct, = (row for row in view["functions"].values()
                   if row["providedContractHash"] == entry["providedContractHash"]
                   and row["implHash"] != entry["implHash"])
        required = client.call("inspect_spg", {
            "package_name": provider["package_name"], "mode": "raw",
        })["tables"]
        interface_hash, interface = next(iter(required["interfaces"].items()))
        reference = {
            "package_slot": provider["package_name"],
            "qualified_interface": f'{provider["package_name"]}.value',
            "required_interface_hash": interface_hash,
            "required_contract_hash": entry["providedContractHash"],
            "function_signature_hash": interface["functionSignatureHash"],
        }
        assert entry["canonicalTextVersion"] == 1 and "let n =" in entry["canonicalBody"], entry
        assert entry["bodyHash"] == fingerprint([], "i32",
            ast_local(0, "i32", {
                "kind": "package_call", "reference": reference,
                "signature": {"parameters": [], "result": "i32"}, "arguments": [],
            }),
            return_value({
                "kind": "direct_call", "reference": {
                    "impl_hash": direct["implHash"],
                    "required_contract_hash": direct["providedContractHash"],
                },
                "signature": {"parameters": ["i32", "i32"], "result": "i32"},
                "arguments": [binding(0), integer(1, "i32")],
            }),
        )
        assert entry["implHash"] == digest("llmlang-implementation/v2", {
            "function_signature_hash": entry["functionSignatureHash"],
            "body_hash": entry["bodyHash"], "provided_contract_hash": entry["providedContractHash"],
        })
        checkouts = [(item, clean_git_package(work / item["package_name"], item))
                     for item in (provider, publication)]

    for backend in ("file", "sqlite"):
        with session(executable, work / f"entry-restore-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            for item, checkout in checkouts:
                imported = client.call("import_package", {"path": str(checkout)})
                assert imported["version_hash"] == item["version_hash"]
                assert imported["imports"] == item["imports"]
            rows = client.call("inspect_spg", {**package, "mode": "raw"})["tables"]["functions"]
            assert rows[entry["implHash"]] == entry
            for level in (0, 3):
                artifact = client.call("build_package", {
                    **package, "target": "linux-x86_64", "optimize": bool(level),
                })
                process = subprocess.run([artifact["artifact"]], capture_output=True, timeout=10)
                assert process.returncode == 3 and process.stdout == process.stderr == b"", process
    return entry["implHash"]


def exercise(executable, work):
    stock = stock_calculator()
    saved = []
    target = {"target": "linux-x86_64"}
    for index, renamed in enumerate((False, True)):
        with session(executable, work / f"author-{index}") as client:
            workspace = create(client, PACKAGE)
            staged = apply(client, workspace, "original", operations(stock, renamed=renamed, whitespace=renamed))
            verify(client, staged)
            published = publish(client, staged)
            rows = inspect(client, staged, stock)
            dump = Path(published["package_path"]) / "functions.dump"
            initial = dump.read_bytes()
            reopened = client.call("open_workspace", {"package_name": PACKAGE})
            restaged = apply(client, reopened, "trivia-only", operations(stock, renamed=renamed, whitespace=not renamed, restage=True))
            assert all(restaged["identities"][name] == staged["identities"][name] for name in rows)
            verify(client, restaged)
            assert publish(client, restaged)["version_hash"] == published["version_hash"]
            assert dump.read_bytes() == initial and inspect(client, restaged, stock) == rows

            reopened = client.call("open_workspace", {"package_name": PACKAGE})
            alias = apply(client, reopened, "immutable-local-rename", operations(stock, renamed=not renamed, restage=True))
            assert alias["identities"]["named_local"] == staged["identities"]["named_local"]
            assert len(alias["diagnostics"]) == len(rows)
            verify(client, alias)
            assert publish(client, alias)["version_hash"] == published["version_hash"]
            assert dump.read_bytes() == initial and inspect(client, staged, stock) == rows
            checkout = clean_git_package(work / f"git-{index}", published)
            saved.append((published, staged, rows, checkout))

    first, renamed = saved
    assert first[0]["version_hash"] == renamed[0]["version_hash"]
    assert (first[3] / "functions.dump").read_bytes() != (renamed[3] / "functions.dump").read_bytes()
    for name in (*stock, "named_local"):
        left, right = first[2][name], renamed[2][name]
        assert (left["bodyHash"], left["implHash"]) == (right["bodyHash"], right["implHash"])
        assert left["canonicalBody"].replace("total", "subtotal") == right["canonicalBody"]

    for index, backend in enumerate(("file", "sqlite")):
        publication, staged, rows, checkout = saved[index]
        with session(executable, work / f"restore-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(checkout)})["version_hash"] == publication["version_hash"]
            assert inspect(client, staged, stock) == rows
            for level in (0, 3):
                artifact = client.call("build_package", {
                    **target, "optimize": bool(level), "package_name": PACKAGE,
                })
                native(work, artifact, level, backend)

    with session(executable, work / "historical") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
        staged = apply(client, workspace, "previous-profile-exact-sources", operations(stock, historical=True))
        for name, (row, _) in stock.items():
            assert staged["identities"][name] == row["implHash"]
        published = client.call("commit_workspace", scope(staged))
        for level in (0, 3):
            artifact = client.call("build_package", {
                **target, "optimize": bool(level), "snapshot_id": published["snapshot_id"],
            })
            native(work, artifact, level, "historical")
    entry = check_exit_status(executable, work)
    print(json.dumps({"version_hash": first[0]["version_hash"], "exit_status_impl": entry,
                      "bodies": {name: row["bodyHash"] for name, row in first[2].items()},
                      "operand_pairs_per_operation_per_build": 81}, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-named-calculator-") as directory:
        exercise(args.server.resolve(strict=True), Path(directory))
