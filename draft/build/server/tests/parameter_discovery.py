"""Exercise pinned parameter-type discovery over the HTTP MCP entry point."""

import json
from pathlib import Path
import subprocess

from associated_operations_target import PLAIN, function as ordinary_function, publish_as, version
from mcp_e2e import apply_request, local, scope, server


TOOL = "find_functions_by_parameter_types"
OWNER = "parameter_discovery_provider"
EDITION = "2.5.8.1.1"
LINUX = {"arch": "x86_64", "os": "linux"}


def named(letter):
    return {"type": {"name": f"{OWNER}.{letter}"}}


def exact(pin):
    return {"type": {"descriptor": {"struct_impl_hash": pin}}}


def record(letter, field, previous=None):
    name = f"{OWNER}.{letter}"
    return [
        {"op": "put_structure", "id": letter, "name": name, "parents": [],
         "fields": [{"name": field, "type": "I64"}], "copy_policy": "copyable"},
        {"op": "bind_structure", "name": name, "structure": local(letter),
         "expected_structure": previous},
    ]


def function(name, letters, target=None):
    def type_text(letter, passing):
        base = f"Structure<{OWNER}.{letter}>"
        if passing == "value":
            return base
        return json.dumps({"borrow": passing, "type": base}, separators=(",", ":"))

    parameters = ", ".join(
        f"arg{index}: {type_text(letter, passing)}"
        for index, (letter, passing) in enumerate(letters)
    )
    return {"op": "put_function", "id": name, "signature": f"({parameters}) -> I64",
            "canonical_body": "{ return 7; }", "provided_contract": local("contract"),
            **(target or {})}


def binding(name, provider, target=None):
    return [
        {"op": "put_interface", "id": name, "name": name, "public_contract": local("contract")},
        {"op": "bind", "interface": local(name), "implementation": local(provider),
         "expected_implementation": None, **(target or {})},
    ]


def check_parameter_discovery(executable, root):
    def package_bytes(snapshot):
        return {path.name: path.read_bytes()
                for path in Path(snapshot["package_path"]).iterdir() if path.is_file()}

    with server(executable, root) as client:
        definitions = {tool["name"]: tool for tool in client.request("tools/list")["tools"]}
        assert definitions[TOOL]["annotations"]["readOnlyHint"]

        def query(selection, parameters, **options):
            return client.call(TOOL, {"scope": selection, "parameters": parameters, **options})

        workspace = client.call("create_package", {"name": OWNER, "language_version": EDITION})
        workspace_id = workspace["workspace_id"]
        state_input = {"workspace_id": workspace_id}
        operations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "contract", "rules": []},
            *record("A", "first"), *record("B", "second"), *record("C", "third"),
            function("ab", [("A", "value"), ("B", "value")]),
            function("ba", [("B", "value"), ("A", "value")]),
            function("abc", [("A", "value"), ("B", "value"), ("C", "value")]),
            function("aa", [("A", "shared"), ("A", "exclusive")]),
            function("linux_ab", [("A", "value"), ("B", "value")], LINUX),
            function("empty", []),
            *binding("first", "ab"),
            *binding("alias", "ab"),
            *binding("targeted", "linux_ab", LINUX),
        ]
        authored = client.call("apply_change_set", apply_request(workspace_id, 0, "author", operations))
        ids = authored["identities"]
        selected = scope(authored)
        workspace_before = client.call("inspect_workspace", state_input)
        spg_before = client.call("inspect_spg", state_input)
        rows = spg_before["tables"]

        parameters = [exact(ids["A"]), exact(ids["B"])]
        matches = query(selected, parameters)["matches"]
        assert {match["impl_hash"] for match in matches} == {ids["ab"], ids["ba"]}, matches
        assert len(matches) == 4, matches
        assert len({match["function_signature_hash"] for match in matches}) == 2, matches
        for match in matches:
            implementation = rows["functions"][match["impl_hash"]]
            assert match["function_signature_hash"] == implementation["functionSignatureHash"], match
            signature = rows["function_signatures"][match["function_signature_hash"]]
            assert match["function_signature_content"] == signature["functionSignatureContent"], match
            assert match["contract_hash"] == ids["contract"], match
        assert [match["impl_hash"] for match in query(selected, [named("A"), named("A")])["matches"]] == [ids["aa"]]
        shared_a = {**named("A"), "passing": "shared"}
        assert [match["impl_hash"] for match in query(selected, [named("A"), shared_a])["matches"]] == [ids["aa"]]
        assert query(selected, [shared_a, shared_a]) == {"matches": []}
        assert query(selected, [named("A"), named("C")]) == {"matches": []}
        assert [match["impl_hash"] for match in query(selected, [])["matches"]] == [ids["empty"]]
        assert query(selected, [named("B"), named("A")], target="macos-aarch64")["matches"] == matches
        assert {match["impl_hash"] for match in query(selected, parameters, target="linux-x86_64")["matches"]} == {
            ids["ab"], ids["ba"], ids["linux_ab"],
        }

        page = query(selected, parameters, limit=1)
        assert page["matches"] == matches[:1], page
        cursor = page["next_cursor"]
        assert query(selected, [named("B"), named("A")], cursor=cursor) == {"matches": matches[1:]}
        for bad in (
            {"scope": selected, "parameters": [named("A")], "cursor": cursor},
            {"scope": selected, "parameters": parameters, "cursor": cursor, "target": "linux-x86_64"},
            {"scope": {**selected, "snapshot_id": "other"}, "parameters": parameters},
            {"scope": selected, "parameters": [{"type": {"descriptor": {"bogus": 42}}}]},
            {"scope": selected, "parameters": [{"type": {"descriptor": {
                "borrow": "shared", "type": {"struct_impl_hash": ids["A"]},
            }}}]},
        ):
            assert client.call(TOOL, bad, succeeds=False)["code"] == "InvalidArguments", bad
        assert client.call("inspect_workspace", state_input) == workspace_before
        assert client.call("inspect_spg", state_input) == spg_before

        snapshot = client.call("commit_workspace", selected)
        snapshot_scope = {"snapshot_id": snapshot["snapshot_id"]}
        before = package_bytes(snapshot)
        assert query(snapshot_scope, parameters)["matches"] == matches
        assert package_bytes(snapshot) == before

        revision = client.call("open_workspace", snapshot_scope)
        revised = client.call("apply_change_set", apply_request(revision["workspace_id"],
                              revision["revision"], "revise-type", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            *record("A", "changed", ids["A"]),
        ]))
        assert query(scope(revised), [named("A"), named("B")]) == {"matches": []}
        assert query(scope(revised), parameters)["matches"]
        assert query(snapshot_scope, [exact(revised["identities"]["A"]), named("B")]) == {"matches": []}
        stale = client.call(TOOL, {"scope": scope(revision), "parameters": parameters}, succeeds=False)
        assert stale["code"] == "StaleRevision", stale

        consumer = client.call("create_package", {
            "name": "parameter_discovery_consumer", "language_version": EDITION,
        })
        consumer = client.call("apply_change_set", apply_request(consumer["workspace_id"], 0, "pin", [
            {"op": "pin_dependency", "name": OWNER, "version": "1", "expected_version": None},
        ]))
        public = query(scope(consumer), [named("A"), named("B")])["matches"]
        assert public == [match for match in matches if "interface_name" in match], public
        assert {match["interface_name"] for match in public} == {f"{OWNER}.first", f"{OWNER}.alias"}, public
        assert all(match["binding_version"] == "1" for match in public), public
        assert query(scope(consumer), [named("A"), named("A")]) == {"matches": []}

        # The lookup ignores selector order; a qualified call still uses the
        # signature selected by the existing binding.
        reverse = query(scope(consumer), [named("B"), named("A")])["matches"]
        assert reverse == public, reverse
        match = next(row for row in reverse if row["interface_name"] == f"{OWNER}.first")
        callee = match["interface_name"].replace(".", "::")

        def author_call(workspace, arguments):
            return client.call("apply_change_set", apply_request(
                workspace["workspace_id"], workspace["revision"], "call", [
                    version("1"), PLAIN,
                    ordinary_function("main", "() -> ExitStatus", f"""{{
                        let a = record::{OWNER}::A {{ first: 1i64 }};
                        let b = record::{OWNER}::B {{ second: 2i64 }};
                        if {callee}({arguments}) == 7i64 {{ 0 }} else {{ 1 }}
                    }}"""),
                    *publish_as("main"),
                ],
            ))

        ordered = client.call("commit_workspace", scope(author_call(consumer, "a, b")))
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": ordered["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            subprocess.run([built["artifact"]], check=True, timeout=10)

        misordered = client.call("create_package", {
            "name": "parameter_discovery_misordered", "language_version": EDITION,
        })
        misordered = client.call("apply_change_set", apply_request(misordered["workspace_id"], 0, "pin", [
            {"op": "pin_dependency", "name": OWNER, "version": "1", "expected_version": None},
        ]))
        candidate = client.call("commit_workspace", scope(author_call(misordered, "b, a")))
        rejected = client.call("build_package", {
            "snapshot_id": candidate["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed", rejected
        assert "arguments to this function are incorrect" in rejected["message"], rejected
        for expected, found in (("A", "B"), ("B", "A")):
            assert f"expected `Record_{ids[expected]}`, found `Record_{ids[found]}`" in rejected["message"], rejected
