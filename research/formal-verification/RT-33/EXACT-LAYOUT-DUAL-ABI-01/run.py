"""Compare two production target layout selections through exact Rust and C ABI artifacts."""

import argparse
from hashlib import sha256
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
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from exact_layout_target import EDITION, TARGET, exported
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons, stop_suite_daemon

SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
PACKAGE = "exact_dual_abi"
OWNED = f"Structure<{PACKAGE}.Packet>"
SHARED = json.dumps({"borrow": "shared", "type": OWNED}, separators=(",", ":"))
EXCLUSIVE = json.dumps({"borrow": "exclusive", "type": OWNED}, separators=(",", ":"))
FIELDS = [("tag", "U16"), ("port", "U16"), ("counter", "U32")]
LAYOUTS = {"wire_port": ("be", "le"), "wire_counter": ("le", "be")}
FUNCTIONS = {
    "construct_packet": (
        f"(tag: U16, port: U16, counter: U32) -> {OWNED}",
        f"{{ record::{PACKAGE}::Packet {{ counter: counter, tag: tag, port: port }} }}",
    ),
    "read_port": (f"(packet: {SHARED}) -> U16", "{ packet.port }"),
    "read_counter": (f"(packet: {SHARED}) -> U32", "{ packet.counter }"),
    "replace_port": (f"(packet: {EXCLUSIVE}, next: U16) -> U16",
                     "{ let previous = packet.port; packet.port = next; previous }"),
}
INPUTS = (
    (0, 0, 0, 65535), (65535, 65535, 4294967295, 0), (1, 255, 65536, 256),
    (256, 256, 255, 255), (0x1234, 0xfedc, 0x89abcdef, 0x1020),
    (0x3412, 0xdcfe, 0xefcdab89, 0x2010), (0x8000, 0x7fff, 0x80000000, 0x8000),
    (0x7fff, 0x8000, 0x7fffffff, 0x7fff), (0x00ff, 0xffff, 0x0000ffff, 0x1111),
    (0xff00, 0x8181, 0x81818181, 0x8181), (0x5a5a, 0x4040, 0x11223344, 0x5151),
    (0x0000, 0x0000, 0x01000000, 0x0001),
)


def checksum(path):
    """Digest reproduced inputs and artifacts without loading large binaries whole."""
    digest = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def operations(selection):
    """Construct one common declaration, both candidate layouts and one selection."""
    ops = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_structure", "id": "packet", "name": f"{PACKAGE}.Packet", "parents": [],
         "fields": [{"name": name, "type": type_name} for name, type_name in FIELDS], "copy_policy": "copyable"},
    ]
    for label, orders in LAYOUTS.items():
        opts = [{"name": name, "options": [{"byte_order": encoding}]}
                for name, encoding in zip(("port", "counter"), orders, strict=True)]
        ops.extend((
            {"op": "put_structure_layout", "id": f"{label}_layout", "structure": local("packet"),
             "target_abi_profile": TARGET, "fields": opts},
            {"op": "put_structure_type", "id": f"{label}_type", "layout": local(f"{label}_layout")},
        ))
    ops.append({"op": "bind_structure_type", "name": f"{PACKAGE}.Packet", "target_abi_profile": TARGET,
                "chosen_type": local(f"{selection}_type"), "expected_type": None})
    for name, (signature, body) in FUNCTIONS.items():
        ops.extend(exported(name, signature, body, local("plain"), owner=PACKAGE))
    return ops


def reference(selection, inputs):
    """Compute physical bytes and logical reads from independent integer encodings."""
    port_order, counter_order = ("little" if order == "le" else "big" for order in LAYOUTS[selection])
    result = []
    for tag, port, counter, next_port in inputs:
        original = tag.to_bytes(2, "little") + port.to_bytes(2, port_order) + counter.to_bytes(4, counter_order)
        after = original[:2] + next_port.to_bytes(2, port_order) + original[4:]
        result.append({"original_bytes": original.hex(), "changed_bytes": after.hex(),
                       "original_port": port, "original_counter": counter,
                       "previous_port": port, "changed_port": next_port, "changed_counter": counter})
    return result


def auth(client, selection):
    """Publish the exact selection and reject the incompatible fixture in the same workspace."""
    package = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    request = operations(selection)
    work = client.call("apply_change_set", apply_request(package["workspace_id"], package["revision"], "packet", request))
    ids = work["identities"]
    alternate, = set(LAYOUTS) - {selection}
    stale_pin = ids[f"{alternate}_type"]
    stale_view = json.dumps({"borrow": "shared", "type": {"type_hash": stale_pin}}, separators=(",", ":"))
    inspection = {"workspace_id": work["workspace_id"]}
    before = client.call("inspect_workspace", inspection)
    refused = client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "stale-type",
        exported("stale_read", f"(packet: {stale_view}) -> U16", "{ packet.port }",
                 ids["plain"], c_symbol=False, owner=PACKAGE)), succeeds=False)
    assert refused["code"] == "ValidationFailed" and "conflicting layouts" in refused["message"], refused
    assert all(ids[f"{label}_layout"] in refused["message"] for label in LAYOUTS), refused
    assert before == client.call("inspect_workspace", inspection)
    verification = client.call("verify_workspace", scope(work))["report"]
    assert verification["ok"], verification
    checked = verification["report"]
    assert checked["status"] == "NO_OBLIGATIONS" and not checked["checks"], checked
    assert set(checked["no_behavioral_obligations"]) == {ids[name] for name in FUNCTIONS}, checked
    published = client.call("commit_workspace", scope(work))
    bindings = json.loads((Path(published["package_path"]) / "bindings.json").read_text())
    actual = {(row["interfaceHash"], row["implHash"]) for row in bindings}
    assert actual == {(ids[f"{name}_api"], ids[name]) for name in FUNCTIONS}, bindings
    return published, {"identities": ids, "authoring": request, "stale_type_refusal": refused,
                       "verification": checked, "bindings": bindings}


def selected_types(client, snapshot, ids, selection):
    """Check each published body and its outgoing signature pin after fresh import."""
    expected = ids[f"{selection}_type"]
    uri = f"llmlang://snapshot/{snapshot}/object"
    resolved = {}
    for name, (_, source) in FUNCTIONS.items():
        function = read_object(client, f'{uri}/functions/{ids[name]}')
        canonical = function["row"]["canonical_body"]
        expected_body = source.replace(f"record::{PACKAGE}::Packet", f"Record_{expected}")
        assert re.sub(r"\s+", "", canonical) == re.sub(r"\s+", "", expected_body), (name, expected_body, canonical)
        signature_hash = function["row"]["function_signature_hash"]
        signature = read_object(client, f"{uri}/function_signatures/{signature_hash}")
        pins = [link["uri"].removeprefix(f"{uri}/structure_types/")
                for link in signature["outgoing"] if f"{uri}/structure_types/" in link["uri"]]
        assert pins == [expected], (name, pins, expected)
        resolved[name] = {"function_content_hash": function["content_hash"], "canonical_body": canonical,
                          "signature_hash": signature_hash, "type_pin": expected}
    return resolved


def rust_probe(exports):
    """Generate an independent Rust consumer using the actual rlib export names."""
    names = {name: exports[f"{PACKAGE}.{name}"] for name in FUNCTIONS}
    assert all(re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", name) for name in names.values()), names
    rows = ",\n        ".join(f"({a}u16, {b}u16, {c}u32, {d}u16)" for a, b, c, d in INPUTS)
    return f"""use llmlang_native as provider;
fn capture<T>(value: &T) -> String {{
    assert_eq!(core::mem::size_of::<T>(), 8);
    assert_eq!(core::mem::align_of::<T>(), 4);
    // The admitted record has three scalar fields occupying all eight bytes.
    let raw = unsafe {{ core::slice::from_raw_parts(core::ptr::from_ref(value).cast::<u8>(), 8) }};
    raw.iter().map(|byte| format!("{{byte:02x}}")).collect()
}}
fn main() {{
    for (tag, port, counter, next) in [
        {rows}
    ] {{
        let mut packet = provider::{names['construct_packet']}(tag, port, counter);
        let original = capture(&packet);
        let first_port = provider::{names['read_port']}(&packet);
        let first_counter = provider::{names['read_counter']}(&packet);
        let previous = provider::{names['replace_port']}(&mut packet, next);
        let changed = capture(&packet);
        println!("{{original}} {{changed}} {{first_port}} {{first_counter}} {{previous}} {{}} {{}}",
                 provider::{names['read_port']}(&packet), provider::{names['read_counter']}(&packet));
    }}
}}
"""


def c_probe(type_pin):
    """Generate a System V consumer that compiles against the production C declaration."""
    rows = ",\n        ".join(f"{{{a}, {b}, UINT32_C({c}), {d}}}" for a, b, c, d in INPUTS)
    return f"""#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
typedef struct llmlang_record_{type_pin} Packet;
_Static_assert(sizeof(Packet) == 8 && _Alignof(Packet) == 4, "ABI extents");
_Static_assert(offsetof(Packet, llmlang_field_tag) == 0, "tag offset");
_Static_assert(offsetof(Packet, llmlang_field_port) == 2, "port offset");
_Static_assert(offsetof(Packet, llmlang_field_counter) == 4, "counter offset");
static void capture(const Packet *value) {{
    const unsigned char *bytes = (const unsigned char *)value;
    for (size_t i = 0; i < sizeof(*value); ++i) printf("%02x", (unsigned)bytes[i]);
}}
int main(void) {{
    const struct {{ uint16_t tag, port; uint32_t counter; uint16_t next; }} cases[] = {{
        {rows}
    }};
    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); ++i) {{
        Packet packet = llmlang_c_exact_construct_packet(cases[i].tag, cases[i].port, cases[i].counter);
        const unsigned original_port = llmlang_c_exact_read_port(&packet);
        const unsigned original_counter = llmlang_c_exact_read_counter(&packet);
        capture(&packet);
        putchar(' ');
        const unsigned previous = llmlang_c_exact_replace_port(&packet, cases[i].next);
        capture(&packet);
        printf(" %u %u %u %u %u\\n", original_port, original_counter, previous,
               (unsigned)llmlang_c_exact_read_port(&packet), (unsigned)llmlang_c_exact_read_counter(&packet));
    }}
    return 0;
}}
"""


def observe(command, keys, expected, env):
    """Run a compiled consumer and compare its full rows to the separate byte oracle."""
    result = subprocess.run(command, capture_output=True, text=True, timeout=10, env=env)
    assert result.returncode == 0 and not result.stderr, result
    observations = []
    for row in result.stdout.splitlines():
        prefix, after, *logical = row.split()
        observations.append(dict(zip(keys, (prefix, after, *(int(value) for value in logical)), strict=True)))
    assert observations == expected, (command, observations, expected)
    return observations


def archive_members(archive, ar):
    """Measure Rust archive members independently of the compiler's packaging."""
    members = subprocess.check_output([ar, "t", archive], text=True).splitlines()
    assert len(members) == len(set(members)) and members, members
    return {name: sha256(subprocess.check_output([ar, "p", archive, name])).hexdigest() for name in members}


def binary_observations(client, snapshot, ids, selection, work, args):
    """Build and execute both ordinary artifact kinds, matching one shared input sequence."""
    expect = reference(selection, INPUTS)
    other, = set(LAYOUTS) - {selection}
    substitute = reference(other, INPUTS)
    discriminators = [index for index, (left, right) in enumerate(zip(expect, substitute, strict=True)) if left != right]
    assert len(discriminators) == 9, discriminators
    outcomes = {}
    raw_archives = {}
    for route in ("native", "c_shared"):
        for level in (0, 3):
            built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                 "artifact_kind": route, "optimize": level == 3})
            assert built["snapshot_id"] == snapshot and built["target"] == "linux-x86_64", built
            assert built["verification_status"] == "unchecked", built
            artifact = Path(built["artifact"])
            binary = work / "probe"
            env = dict(os.environ)
            if route == "native":
                assert artifact.suffix == ".rlib" and artifact.read_bytes().startswith(b"!<arch>\n")
                source = work / "consumer.rs"
                source.write_text(rust_probe(built["exports"]))
                command = [args.rustc, "--edition=2021", f"-Copt-level={level}", "-Cstrip=symbols",
                           "--extern", f"llmlang_native={artifact}", source, "-o", binary]
                members = archive_members(artifact, args.ar)
                metadata = members.pop("lib.rmeta")
                member, = members
                assert member.endswith(".o"), member
                artifact_identity = {"archive_code_members": members}
                raw_archives[f"O{level}"] = {"rlib_sha256": checksum(artifact), "rust_metadata_sha256": metadata}
            else:
                assert artifact.suffix == ".so" and artifact.read_bytes()[:4] == b"\x7fELF"
                source = work / "consumer.c"
                source.write_text(c_probe(ids[f"{selection}_type"]))
                header_path = Path(built["header"])
                command = [args.cc, "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-include", header_path,
                           source, artifact, "-o", binary]
                artifact_identity = {"artifact_sha256": checksum(artifact), "header_sha256": checksum(header_path),
                                     "header": header_path.read_text()}
            build = subprocess.run(command, capture_output=True, text=True, timeout=30, env=env)
            assert build.returncode == 0 and not build.stderr, build
            observed = observe([binary], expect[0].keys(), expect, env)
            outcomes[f"{route}_O{level}"] = {
                "artifact_bytes": artifact.stat().st_size,
                "consumer_source_sha256": checksum(source), "exports": built["exports"],
                "verification_status": built["verification_status"], "observations": observed, **artifact_identity,
            }
            artifact.unlink()
            binary.unlink()
    rejected = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                           "artifact_kind": "c_shared", "runtime_profile": "independent"}, succeeds=False)
    assert rejected["code"] == "UnsupportedProfile", rejected
    assert "requires a native executable" in rejected["message"], rejected
    return ({"observations": outcomes, "substituted_layout_discriminator_indices": discriminators,
             "independent_shared_refusal": rejected}, raw_archives)


def reproduce(args, selection, work):
    """Compose publication, fresh catalog import and exact native observation."""
    author_state, builder_state = work / "author", work / "builder"
    with server(args.server, author_state) as client:
        published, evidence = auth(client, selection)
    stop_suite_daemon(author_state)
    with server(args.server, builder_state) as client:
        restored = client.call("import_package", {"path": published["package_path"]})
        snapshot = restored["snapshot_id"]
        assert snapshot == published["snapshot_id"]
        pins = selected_types(client, snapshot, evidence["identities"], selection)
        targets, raw_archives = binary_observations(client, snapshot, evidence["identities"], selection, work, args)
    stop_suite_daemon(builder_state)
    return evidence | {"published_snapshot": snapshot, "selected_pins": pins, "targets": targets}, raw_archives


def main():
    """Replay the two layout selections serially and record exact evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("server", "rustc", "cc", "ar"):
        parser.add_argument(option, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--raw-archives", required=True, type=Path)
    args = parser.parse_args()
    assert checksum(args.server) == SERVER_SHA
    maintained = [ROOT / path for path in (
        "draft/src/server/native.rs", "draft/src/server/lib.rs", "draft/src/server/c_abi.rs",
        "draft/build/server/tests/exact_layout_target.py", "draft/build/server/tests/mcp_e2e.py")]
    for path in maintained:
        pinned = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
        assert pinned == path.read_bytes(), path
    results = {}
    raw = {}
    try:
        with patch.dict(os.environ, {"RUSTC": str(args.rustc), "CC": str(args.cc), "LC_ALL": "C"}):
            for selection in LAYOUTS:
                with TemporaryDirectory(prefix="llmlang-dual-abi-") as work:
                    results[selection], raw[selection] = reproduce(args, selection, Path(work))
    finally:
        shutdown_suite_daemons()
    first, second = results.values()
    assert first["identities"].keys() == second["identities"].keys()
    difference = {name for name in first["identities"] if first["identities"][name] != second["identities"][name]}
    assert difference == FUNCTIONS.keys(), difference
    assert first["published_snapshot"] != second["published_snapshot"]
    assert first["selected_pins"] != second["selected_pins"]
    args.raw_archives.write_text(json.dumps(raw, indent=2, sort_keys=True) + "\n")
    print(json.dumps({
        "server_source_revision": PIN, "python": platform.python_version(), "machine": platform.machine(),
        "edition": EDITION, "artifact_targets": ("x86_64-unknown-linux-gnu", "linux-x86_64-sysv"),
        "tools": {name: checksum(getattr(args, name)) for name in ("server", "rustc", "cc", "ar")},
        "versions": {name: subprocess.check_output([path, "--version"], text=True).splitlines()[0]
                     for name, path in (("rustc", args.rustc), ("cc", args.cc))},
        "source_sha256": {str(path.relative_to(ROOT)): checksum(path) for path in (Path(__file__), *maintained)},
        "vectors": INPUTS, "changed_authored_identities": sorted(difference), "profiles": results,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
