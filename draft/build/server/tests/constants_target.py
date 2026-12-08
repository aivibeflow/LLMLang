"""Exercise typed constants and enums through MCP and persisted package imports."""

import json
from pathlib import Path
import subprocess

from associated_operations_target import PLAIN, function, package_bytes, publish_as, version
from mcp_e2e import apply_request, read_object, scope, server, unique_version


PROVIDER = "constants_values"
CONSUMER = "constants_consumer"


def literal(id, name, kind, value):
    return {"op": "put_constant", "id": id, "name": f"{PROVIDER}.{name}",
            "type": kind, "value": value}


def create(client, name, edition):
    return client.call("create_package", {"name": name, "language_version": edition})["workspace_id"]


def check_constants(executable, root, edition="2.5.8.1.1"):
    # Both edition runs share the suite catalog; the publication versions are
    # keyed by edition so the two runs cannot collide on one version.
    with server(executable, root) as client:
        provider, pins = author_provider(client, edition)
        consumer = author_consumer(client, provider, pins, edition)
    packages = [provider, consumer]
    published_bytes = [package_bytes(package) for package in packages]
    with server(executable, root) as client:
        for package in packages:
            restored = client.call("import_package", {"path": package["package_path"]})
            assert restored["snapshot_id"] == package["snapshot_id"]
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": consumer["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            subprocess.run([built["artifact"]], check=True, timeout=10)
    assert published_bytes == [package_bytes(package) for package in packages]


def author_provider(client, edition):
    workspace = create(client, PROVIDER, edition)
    for label, kind, value in (
        ("unsigned-overflow", "U8", "256"),
        ("signed-overflow", "I64", "-9223372036854775809"),
        ("padded", "U64", "01"),
        ("bool-string", "Bool", "true"),
    ):
        rejected = client.call("apply_change_set", apply_request(workspace, 0, label, [
            version("1"), literal("overflow", "OVERFLOW", kind, value),
        ]), succeeds=False)
        assert kind in rejected["message"] or "out of range" in rejected["message"], rejected
    rejected = client.call("apply_change_set", apply_request(workspace, 0, "utf8-profile", [
        version("1"), literal("text", "TEXT", "Utf8", "é\0"),
    ]), succeeds=False)
    assert "Utf8 constants require an adopting repository profile" in rejected["message"], rejected
    operations = [
        version(unique_version("1", edition)), PLAIN,
        literal("wide", "WIDE", "U64", "18446744073709551615"),
        literal("negative", "NEGATIVE", "I64", "-9223372036854775808"),
        literal("byte", "BYTE", "U8", "255"),
        literal("enabled", "ENABLED", "Bool", True),
        {"op": "put_enum", "id": "reading", "name": f"{PROVIDER}.Reading",
         "variants": [{"name": "Absent", "payload": []}, {"name": "Present", "payload": ["U64"]}],
         "copy_policy": "copyable"},
        function("choose", f"(enabled: Bool) -> Enum<{PROVIDER}.Reading>", f"""{{
            if enabled {{
                constant::{PROVIDER}::Reading::Present(constant::{PROVIDER}::WIDE)
            }} else {{
                constant::{PROVIDER}::Reading::Absent
            }}
        }}"""),
        *publish_as("choose"),
    ]
    edited = client.call("apply_change_set", apply_request(workspace, 0, "values", operations))
    identities = edited["identities"]
    workspace_uri = f"llmlang://workspace/{workspace}/object"
    choose = read_object(client, f"{workspace_uri}/functions/{identities['choose']}")
    source = choose["row"]["canonical_body"]
    for id in ("reading", "wide"):
        assert f"Constant_{identities[id]}" in source, choose
        assert any(edge["uri"].endswith(f"/constants/{identities[id]}") for edge in choose["outgoing"]), choose
    snapshot = client.call("commit_workspace", scope(edited))
    package_path = Path(snapshot["package_path"])
    manifest = json.loads((package_path / "manifest.json").read_text())
    assert manifest["profile"] == "llmlang.spg.tables.v15", manifest
    for name in ("constants.dump", "constants.index.json", "exports.dump", "exports.index.json"):
        assert (package_path / name).stat().st_size > 0
    return snapshot, identities


def author_consumer(client, provider, pins, edition):
    workspace = create(client, CONSUMER, edition)
    operations = [
        version(unique_version("1", edition)), PLAIN,
        {"op": "pin_dependency", "name": PROVIDER, "version": provider["version"], "expected_version": None},
        function("main", "() -> ExitStatus", f"""{{
            let flag: Bool = constant::{PROVIDER}::ENABLED;
            let byte: U8 = constant::{PROVIDER}::BYTE;
            let negative: I64 = constant::{PROVIDER}::NEGATIVE;
            if byte != 255u8 || negative != -9223372036854775808i64 {{ return 1; }}
            match {PROVIDER}::choose(flag) {{
                constant::{PROVIDER}::Reading::Present(value) => {{
                    if value != 18446744073709551615u64 {{ return 2; }}
                }},
                constant::{PROVIDER}::Reading::Absent => return 3,
            }}
            match {PROVIDER}::choose(false) {{
                constant::{PROVIDER}::Reading::Present(_) => 4,
                constant::{PROVIDER}::Reading::Absent => 0,
            }}
        }}"""),
        *publish_as("main"),
    ]
    edited = client.call("apply_change_set", apply_request(workspace, 0, "consumer", operations))
    main = read_object(client, f"llmlang://workspace/{workspace}/object/functions/{edited['identities']['main']}")
    for id in ("enabled", "byte", "negative", "reading"):
        assert f"Constant_{pins[id]}" in main["row"]["canonical_body"], main
    snapshot = client.call("commit_workspace", scope(edited))
    manifest = json.loads((Path(snapshot["package_path"]) / "manifest.json").read_text())
    assert manifest["profile"] == "llmlang.spg.tables.v15", manifest
    return snapshot
