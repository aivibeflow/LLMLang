"""Distinguish named presentation, binding identity and workspace revision through MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, request, session
from unified_guarded_byte_range_e2e import BOUNDED_SIG, BOUNDED_SOURCE, expected
from unified_local_identity_e2e import inspect
from unified_size_spelling_e2e import function, public_function

PACKAGE = "named_print"
SIG = "(input: I32, flag: Bool) -> I32"
TEXT = "{ let item = input; if flag { let item = 8i32; return item; } return item; }"
TRIVIA = """{
    // total_scalar try_arithmetic builtin__thread_
    let item=input;
    if flag /* calculator_ops write_all */ {
        let item = 8i32;
        return /* balance_ops */ item;
    }
    return item;
}"""


def byte_literal(client):
    # Comment delimiters, operation names and escapes inside a byte literal are data.
    literal = b"calculator_ops write_all // /* \x00\xff"
    text = BOUNDED_SOURCE.replace(r"\0\xff\x00", r"calculator_ops write_all // /* \0\xff")
    workspace = create(client, "literal_case")
    staged = client.call("apply_change_set", request(
        workspace, "bytes", function("guard", BOUNDED_SIG, text)))
    pin = staged["identities"]["guard"]
    address = {"workspace_id": workspace["workspace_id"]}
    row = inspect(client, **address)[pin]
    assert row["semanticBody"] == expected(literal, "bounded")
    assert r'let marker = b"calculator_ops write_all // /* \0\xFF";' in row["canonicalBody"]
    replay = client.call("apply_change_set", request(
        staged, "bytes-again", function("guard", BOUNDED_SIG, row["canonicalBody"]),
        function("changed", BOUNDED_SIG, text.replace(r"\xff", r"\xfe"))))
    assert replay["identities"]["guard"] == pin
    changed = inspect(client, **address)[replay["identities"]["changed"]]
    assert changed["bodyHash"] != row["bodyHash"]
    assert changed["semanticBody"] == expected(literal[:-1] + b"\xfe", "bounded")


def local_spellings(client):
    # These words describe operations only in their call or qualified path roles.
    text = ("{ let calculator_ops = input; let write_all = calculator_ops; "
            "let try_arithmetic = write_all; let total_scalar = try_arithmetic; return total_scalar; }")
    workspace = create(client, "local_case")
    staged = client.call("apply_change_set", request(workspace, "locals", function("orig", SIG, text)))
    pin = staged["identities"]["orig"]
    address = {"workspace_id": workspace["workspace_id"]}
    row = inspect(client, **address)[pin]
    assert row["canonicalBody"] == text
    ordinary = text
    for i, name in enumerate(("calculator_ops", "write_all", "try_arithmetic", "total_scalar")):
        ordinary = ordinary.replace(name, f"copy{i}")
    changed = client.call("apply_change_set", request(staged, "other", function("other", SIG, ordinary)))
    assert changed["identities"]["other"] == pin
    assert inspect(client, **address)[pin] == row


def exercise(server, state, store, source):
    with session(server, state, store) as client:
        local_spellings(client)
        byte_literal(client)
        workspace = create(client, PACKAGE)
        address = {"workspace_id": workspace["workspace_id"]}
        initial = client.call("apply_change_set", request(
            workspace, "first", *public_function(PACKAGE, "choose", SIG, source)))
        pin = initial["identities"]["choose"]
        first = inspect(client, **address)
        row = first[pin]
        assert row["canonicalBody"] == TEXT
        outer, branch, tail = row["semanticBody"]["body"]["statements"]
        inner, early = branch["then_branch"]
        assert outer["initializer"]["id"] == 0 and branch["condition"]["id"] == 1
        assert outer["id"] == tail["value"]["id"] == 2
        assert inner["id"] == early["value"]["id"] == 3
        assert inner["initializer"] == {"kind": "integer", "ty": "i32", "value": "8"}

        def change(ws, key, text):
            return request(ws, key, function("case", SIG, text))

        replay = change(initial, "reparse", row["canonicalBody"])
        again = client.call("apply_change_set", replay)
        assert again["revision"] == initial["revision"] + 1
        assert client.call("apply_change_set", replay) == again
        alias = client.call("apply_change_set", change(again, "alias", TEXT.replace("item", "quantity")))
        assert alias["identities"]["case"] == again["identities"]["case"] == pin
        assert inspect(client, **address) == first

        for key, bad in (
            ("escape", "{ if flag { let inner = 8i32; return inner; } return inner; }"),
            ("literal", TEXT.replace("8i32", "0x08i32")),
            ("unsupported", "{ return try_arithmetic(input); }"),
            ("wrong-role", "{ return calculator_ops::write_all(input); }"),
            ("syntax", TEXT + " /*"),
        ):
            error = client.call("apply_change_set", change(alias, key, bad), succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
            assert client.call("inspect_workspace", address)["revision"] == alias["revision"]
            assert inspect(client, **address) == first

        verify(client, alias)
        publication = publish(client, alias)
        dump = (Path(publication["package_path"]) / "functions.dump").read_bytes()
    with session(server, state, store) as client:
        raw = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})
        wire = archived_function_rows(Path(publication["package_path"]))
        check_source_identities(raw["tables"], raw["manifest"], wire)
        assert raw["tables"]["functions"] == first
        assert raw["tables"]["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"] == SIG
        draft = client.call("open_workspace", {"package_name": PACKAGE})
        changed = client.call("apply_change_set", request(
            draft, "distinct",
            function("capture", SIG, TEXT.replace("return item;", "return input;", 1)),
            function("literal", SIG, TEXT.replace("8i32", "9i32")),
            function("parameter", SIG.replace("input", "seed"), TEXT.replace("input", "seed"))))
        rows = inspect(client, workspace_id=draft["workspace_id"])
        ids = changed["identities"]
        assert len({ids[k] for k in ("literal", "capture", "parameter")} | {pin}) == 4
        assert len({rows[ids[k]]["bodyHash"] for k in ("capture", "literal")} | {row["bodyHash"]}) == 3
        parameter = rows[ids["parameter"]]
        assert parameter["bodyHash"] == row["bodyHash"]
        assert parameter["canonicalBody"] == TEXT.replace("input", "seed")
        assert parameter["functionSignatureHash"] != row["functionSignatureHash"]
        assert inspect(client, package_name=PACKAGE) == first
    return publication["version_hash"], pin, row["bodyHash"], dump


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve(strict=True)
    with TemporaryDirectory() as tmp:
        results = [exercise(binary, Path(tmp) / store / str(i), store, source)
                   for store in ("file", "sqlite") for i, source in enumerate((TEXT, TRIVIA))]
        assert all(result == results[0] for result in results)
        print("File and SQLite, two presentations each", *results[0][:3])
