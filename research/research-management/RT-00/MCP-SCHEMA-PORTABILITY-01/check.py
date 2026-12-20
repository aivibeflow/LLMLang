"""Validate an exact MCP snapshot and compare named request shapes across two engines."""

import argparse
from copy import deepcopy
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory
import sys

from jsonschema import Draft202012Validator, SchemaError

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "5f7ef3d21980dfb9c47a2cba564f93ec94df066f"
SOURCE = "research/references/snapshots/MCP/schema.json"
SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
META = {"io.modelcontextprotocol/clientCapabilities": {}, "io.modelcontextprotocol/protocolVersion": "2026-07-28"}
LIST = {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"_meta": META}}
LEGACY_LIST = {**LIST, "params": {}}
CALL = {**LIST, "method": "tools/call", "params": {"_meta": META, "name": "catalog", "arguments": {}}}
CASES = [
    ("empty-bundle-instance", None, {}, True, True),
    ("list-current", "ListToolsRequest", LIST, True, True),
    ("list-legacy-envelope", "JSONRPCMessage", LEGACY_LIST, True, True),
    ("list-legacy-operation", "ListToolsRequest", LEGACY_LIST, False, False),
    ("list-version-missing", "ListToolsRequest", {**LIST, "params": {"_meta": {
        "io.modelcontextprotocol/clientCapabilities": {}}}}, False, False),
    ("list-cursor-wrong-type", "ListToolsRequest", {**LIST, "params": {"_meta": META, "cursor": 5}}, False, False),
    ("list-with-string-id", "ListToolsRequest", {**LIST, "id": "item"}, True, True),
    ("list-with-null-id", "ListToolsRequest", {**LIST, "id": None}, False, False),
    ("call-current", "CallToolRequest", CALL, True, True),
    ("call-arguments-wrong-type", "CallToolRequest", {**CALL, "params": {**CALL["params"], "arguments": []}}, False, False),
    ("call-name-missing", "CallToolRequest", {**CALL, "params": {"_meta": META}}, False, False),
    ("call-name-missing-envelope", "JSONRPCMessage", {**CALL, "params": {"_meta": META}}, True, True),
    ("call-wrong-method", "CallToolRequest", LIST, False, False),
    ("resource-valid-uri", "Resource", {"name": "Project", "uri": "llmlang://doc/lang.md"}, True, True),
    ("resource-invalid-uri", "Resource", {"name": "Project", "uri": "not an absolute uri"}, True, False),
]


def digest(data):
    """Identify the immutable bytes evaluated by the experiment."""
    return sha256(data).hexdigest()


def valid_schema(document):
    """Report the draft 2020-12 meta-schema disposition."""
    try:
        Draft202012Validator.check_schema(document)
    except SchemaError:
        return False
    return True


def validator(schema, definition, formats):
    """Select the named definition at the root of the same immutable definition bundle."""
    selected = {**schema, "$ref": f"#/$defs/{definition}"} if definition else schema
    return Draft202012Validator(selected, format_checker=Draft202012Validator.FORMAT_CHECKER if formats else None)


def live_list(server_path):
    """Observe the ordinary read-only list call on the older negotiated Toolchain profile."""
    sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="llmlang-mcp-schema-") as directory:
        try:
            with server(server_path, Path(directory)) as session:
                assert session.client.server["protocolVersion"] == "2025-11-25"
                result = session.request("tools/list")
                names = sorted(tool["name"] for tool in result["tools"])
                assert "inspect_workspace" in names
        finally:
            shutdown_suite_daemons()
    return {"negotiated_version": "2025-11-25", "server_revision": SERVER, "tools": names,
            "server_sha256": digest(server_path.read_bytes())}


def main():
    """Compare both independent schema engines, mutation controls and the legacy list request."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("node_package_dir", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    raw = subprocess.check_output(["git", "-C", ROOT, "show", f"{PIN}:{SOURCE}"])
    schema = json.loads(raw)
    assert "uri" in Draft202012Validator.FORMAT_CHECKER.checkers, "Install the pinned URI format dependency"
    bad_keyword, weaker = deepcopy(schema), deepcopy(schema)
    bad_keyword["$defs"]["CallToolRequest"]["type"] = "record"
    weaker["$defs"]["CallToolRequestParams"]["required"].remove("name")
    cases = [{"name": name, "definition": definition, "instance": instance} for name, definition, instance, *_ in CASES]
    mutations = {"bad_type_keyword": bad_keyword, "name_no_longer_required": weaker}
    meta = {"original": valid_schema(schema), **{name: valid_schema(document) for name, document in mutations.items()}}
    assert meta == {"original": True, "bad_type_keyword": False, "name_no_longer_required": True}
    missing_name = {**CALL, "params": {"_meta": META}}
    assert validator(weaker, "CallToolRequest", False).is_valid(missing_name)
    observed = []
    for name, definition, instance, structural, formats in CASES:
        got = [validator(schema, definition, enabled).is_valid(instance) for enabled in (False, True)]
        assert got == [structural, formats], (name, got)
        observed.append({"name": name, "structural": got[0], "formats": got[1]})
    request = {"schema": schema, "mutations": mutations, "cases": cases, "missingName": missing_name}
    process = subprocess.run(["node", HERE / "check.mjs", args.node_package_dir], input=json.dumps(request),
                             text=True, check=True, capture_output=True, timeout=60)
    assert not process.stderr, process.stderr
    node = json.loads(process.stdout)
    assert node["meta"] == meta and node["results"] == observed and node["weakerAcceptsMissingName"], node
    assert len(schema["$defs"]) == 155
    print(json.dumps({"pin": PIN, "schema_sha256": digest(raw), "defs": len(schema["$defs"]), "node": node["versions"],
                      "python": {"version": platform.python_version(), "jsonschema": version("jsonschema"),
                                 "jsonschema_specifications": version("jsonschema-specifications"),
                                 "uri_checker": version("rfc3986-validator")},
                      "meta_schema": meta, "weaker_accepts_missing_name": True,
                      "cases": [row | result for row, result in zip(cases, observed, strict=True)],
                      "legacy_toolchain_list": live_list(args.server),
                      "sources_sha256": {file: digest((HERE / file).read_bytes())
                                         for file in ("check.py", "check.mjs", "package-lock.json")},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
