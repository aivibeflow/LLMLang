"""Publish the shipped field reader and exercise the byte dispatch and USize boundaries."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, logical, return_value
from bootstrap_index_reference import conversion
from bootstrap_length_reference import CONTRACT, FIELD, SLICE, fingerprint, shift_left
from mcp_e2e import local as contract_ref, scope
from unified_duplicates_e2e import create, session
from unified_guarded_byte_read_e2e import COMPILER, HISTORICAL, TARGET, original, publish, run_oracle
from unified_size_spelling_e2e import apply, digest, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

ACTIVE = "active_bootstrap_fields"
BYTE_DISPATCH = """{
    match byte {
        b'0'..=b'9' | b'a'..=b'f' => return b'a',
        b'd'..=b'h' | b'\\xff' => return b'b',
        _ => return b'c',
    }
}"""


def field_hash():
    data, start, length, count = map(binding, range(4))
    four = integer(4)
    remaining = arithmetic("subtract", length, start)
    sentinel = return_value(arithmetic("add", length, integer(1)))
    decoded = conversion("u8", "usize", index(data, start))
    for relative in (1, 2, 3):
        at = arithmetic("add", start, integer(relative))
        digit = conversion("u8", "usize", index(data, at))
        decoded = arithmetic("add", decoded, shift_left(digit, 8 * relative))
    return fingerprint(
        [SLICE, "usize"], "usize",
        local(2, "usize", dict(kind="slice_len", operand=data)),
        guard(logical("logical_or", compare("greater", start, length),
                      compare("less", remaining, four)), sentinel),
        local(3, "usize", decoded),
        guard(compare("greater", count, arithmetic("subtract", remaining, four)), sentinel),
        return_value(arithmetic("add", arithmetic("add", start, four), count)),
    )


def dispatch_hash():
    def arm(ranges, result):
        pattern = dict(kind="wildcard") if ranges is None else dict(
            kind="byte_ranges", ranges=[dict(start=lo, end=hi) for lo, hi in ranges])
        return dict(pattern=pattern, statements=[return_value(integer(result, "u8"))])

    return fingerprint(["u8"], "u8", dict(kind="match", scrutinee=binding(0), arms=[
        arm([(48, 57), (97, 102)], 97), arm([(100, 104), (255, 255)], 98), arm(None, 99),
    ]))


def check_fields(build, name, checked, work, level, *, stage0_rust=None):
    export = build["exports"][f"{name}.field_end"]
    unwrap = ".unwrap()" if checked else ""
    callers = f"""
fn main() {{
    let check = |bytes: &[u8], start: u64| {{
        let mut expected = bytes.len() as u64 + 1;
        if let Ok(at) = usize::try_from(start) {{
            if let Some(header) = bytes.get(at..).and_then(|tail| tail.get(..4)) {{
                let count = u32::from_le_bytes(header.try_into().unwrap()) as u64;
                let end = start + 4 + count;
                if end <= bytes.len() as u64 {{ expected = end; }}
            }}
        }}
        let actual = native::{export}(bytes, start as _){unwrap};
        assert_eq!(actual as u64, expected);
        println!("{{actual}}");
    }};
    for count in [0u32, 1, 2, 7, 255, 256, 511, 65536, 16777216, u32::MAX] {{
        let mut bytes = vec![0x34, 0x12];
        bytes.extend(count.to_le_bytes());
        bytes.extend([0x83, 0x09, 0x6f, 0x18, 0x50, 0x97, 0x22]);
        for length in 0..=bytes.len() {{
            for start in [0, 1, 2, 3, 5, length as u64, length as u64 + 1, u64::MAX] {{
                check(&bytes[..length], start);
            }}
        }}
    }}
}}
"""
    if stage0_rust is not None:
        return run_oracle(work, stage0_rust + callers.replace("native::", "").encode(), level)
    return run_oracle(work, callers.encode(), level, "--extern", f"native={build['artifact']}")


def check_controls(build, work, level, *, stage0_rust=None):
    exports = build["exports"]
    def name(key):
        return exports[f"{ACTIVE}.{key}"]
    source = f"""
fn main() {{
    for value in 0..=255u8 {{
        let expected = if value.is_ascii_hexdigit() && !value.is_ascii_uppercase() {{ b'a' }}
              else if value == b'g' || value == b'h' || value == 255 {{ b'b' }} else {{ b'c' }};
        assert_eq!(native::{name('classify')}(value).unwrap(), expected);
    }}
    let samples = [0u64, 1, 2, 3, 0x5555_5555_5555_5555, 1u64 << 63, u64::MAX];
    for value in samples {{
        assert_eq!(native::{name('shift_zero')}(value).unwrap(), value);
        assert_eq!(native::{name('shift_left')}(value).unwrap(), (value & 1) * (1u64 << 63));
        assert_eq!(native::{name('shift_right')}(value).unwrap(), u64::from(value >= 1u64 << 63));
    }}
}}
"""
    if stage0_rust is not None:
        run_oracle(work, stage0_rust + source.replace("native::", "").encode(), level)
    else:
        run_oracle(work, source.encode(), level, "--extern", f"native={build['artifact']}")


def check_dispatch_contract(client, byte):
    domain = "((byte >= 48 and byte <= 57) or (byte >= 97 and byte <= 102))"
    overlap_only = "(byte == 103 or byte == 104 or byte == 255)"
    rule = f"((result == 97) == {domain}) and ((result == 98) == {overlap_only}) and ((result == 99) == (not {domain} and not {overlap_only}))"
    for package, negative in (("range_contract", False), ("range_bad_contract", True)):
        workspace = create(client, package)
        contract = {"op": "put_contract", "id": "plain", "rules": [{
            "kind": "ensures", "predicate": rule if not negative else "byte != 100 or result == 98",
        }]}
        staged = apply(client, workspace, "ordered-ranges", [contract, *public_function(
            package, "classify", byte, BYTE_DISPATCH,
        )])
        report = client.call("verify_workspace", scope(staged))["report"]
        assert report["ok"] != negative, report
        if negative:
            error = client.call("commit_workspace", scope(staged), succeeds=False)
            assert error["code"] == "VerificationFailed", error


def exercise(server, stage0, work):
    row, old_signature = original(COMPILER, FIELD, 5)
    old_source = row["canonicalBody"]
    active_signature, active_source = (text.replace("Usize", "USize") for text in (old_signature, old_source))
    size = "(offset: USize) -> USize"
    byte = "(byte: U8) -> U8"
    sources = {"field_end": (active_signature, active_source), "classify": (byte, BYTE_DISPATCH)}
    hashes = {"field_end": field_hash(), "classify": dispatch_hash()}
    for name, left, count in (("shift_zero", True, 0), ("shift_left", True, 63), ("shift_right", False, 63)):
        operator = "<<" if left else ">>"
        sources[name] = size, f"{{ offset {operator} {count} }}"
        hashes[name] = fingerprint(["usize"], "usize", return_value(
            dict(kind="word_shift", left_shift=left, operand=binding(0), count=count)))
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    rejected = [
        (active_signature, old_source),
        (active_signature, active_source.replace("input[start + 3]", "input[start + 2]")),
        (active_signature, active_source.replace("length - start < 4", "length - start <= 4")),
        (active_signature, active_source.replace("count > length - start - 4", "count < length - start - 4")),
        (size, "{ offset << 64 }"), (size, "{ offset >> 64 }"),
        (size, "{ offset << -1 }"), (size, "{ offset | offset }"),
        (byte, BYTE_DISPATCH.replace("b'0'..=b'9'", "b'9'..=b'0'")),
        (byte, BYTE_DISPATCH.replace("b'0'..=b'9'", "b'0'..b'9'")),
        (byte, BYTE_DISPATCH.replace("        _ => return b'c',\n", "")),
        ("(byte: U16) -> U8", BYTE_DISPATCH),
    ]
    snapshots = []
    for run, (writer, reader) in enumerate((("file", "sqlite"), ("sqlite", "file"))):
        folder = work / str(run)
        folder.mkdir()
        with session(server, folder / "state", writer) as client:
            workspace = create(client, ACTIVE)
            for i, (signature, body) in enumerate(rejected):
                apply(client, workspace, f"refused-{i}", [plain, function("reject", signature, body)], succeeds=False)
            ids, package = publish(client, workspace, ACTIVE, sources)
            assert ids["plain"] == CONTRACT and ids["field_end"] != FIELD
            if run == 0:
                check_dispatch_contract(client, byte)
                wrong = public_function("stale_field_provider", "field_end", active_signature, active_source)
                wrong[2]["implementation"] = FIELD
                refused = create(client, "stale_field_provider")
                error = apply(client, refused, "stale-pin", [plain, *wrong], succeeds=False)
                assert FIELD in error["message"], error
                claimed = function("field_end", active_signature, active_source)
                claimed["provided_contract"] = contract_ref("false_claim")
                error = apply(client, refused, "field-postcondition", [{
                    "op": "put_contract", "id": "false_claim",
                    "rules": [{"kind": "ensures", "predicate": False}],
                }, claimed], succeeds=False)
                assert "requires the exact empty provided contract" in error["message"], error
            old = client.call("create_package", {"name": HISTORICAL, "language_version": "2.5.8.1.1"})
            historical_ids, historical = publish(client, old, HISTORICAL, {"field_end": (old_signature, old_source)})
            assert historical_ids["field_end"] == FIELD
            historical_builds = {level: client.call("build_package", {
                "snapshot_id": historical["snapshot_id"], "target": TARGET, "optimize": bool(level),
            }) for level in (0, 3)}

        cold_path = clean_git_package(folder, package)
        stage0_rust = None
        if stage0 is not None:
            stage0_rust = subprocess.check_output([stage0, cold_path], timeout=60)
            assert stage0_rust
        observations = {}
        with session(server, folder / "cold", reader) as client:
            imported = client.call("import_package", {"path": str(cold_path)})
            assert imported["version_hash"] == package["version_hash"]
            graph = client.call("inspect_spg", {"package_name": ACTIVE, "mode": "raw"})["tables"]
            for name, body_hash in hashes.items():
                function_row = graph["functions"][ids[name]]
                assert function_row["canonicalTextVersion"] == 1, function_row
                assert function_row["bodyHash"] == body_hash, (name, function_row)
                assert function_row["implHash"] == digest("llmlang-implementation/v2", {
                    "function_signature_hash": function_row["functionSignatureHash"],
                    "body_hash": body_hash, "provided_contract_hash": function_row["providedContractHash"],
                })
                if name == "field_end":
                    assert "let count" in function_row["canonicalBody"]
                    assert "as USize" in function_row["canonicalBody"]
            bad_pin = client.call("build_package", {"package_name": ACTIVE, "target": TARGET,
                    "expected_version_hash": historical["snapshot_id"]}, succeeds=False)
            assert bad_pin["code"] == "MissingDependency", bad_pin
            for level in (0, 3):
                build = client.call("build_package", {"package_name": ACTIVE,
                    "expected_version_hash": package["version_hash"], "target": TARGET, "optimize": bool(level)})
                assert build["build_inputs"]["version_hash"] == package["version_hash"]
                actual = check_fields(build, ACTIVE, True, folder, level)
                assert actual == check_fields(historical_builds[level], HISTORICAL, False, folder, level)
                assert len(actual) == 1120
                observations[level] = hashlib.sha256(b"\n".join(actual)).hexdigest()
                check_controls(build, folder, level)
                if stage0_rust is not None:
                    assert check_fields(build, ACTIVE, True, folder, level, stage0_rust=stage0_rust) == actual
                    check_controls(build, folder, level, stage0_rust=stage0_rust)
        assert observations[0] == observations[3]
        snapshots.append((package["version_hash"], ids, observations,
                          hashlib.sha256(stage0_rust).hexdigest() if stage0_rust else None))
    assert snapshots[0] == snapshots[1]
    version, identities, observations, seed_rust_sha256 = snapshots[0]
    print(json.dumps({"version": version, "identities": identities, "body_hashes": hashes,
                      "field_observations": observations, "field_cases_per_build": 1120,
                      "match_cases_per_build": 256, "shift_cases_per_build": 21,
                      "seed_rust_sha256": seed_rust_sha256,
                      "negative_cases_per_replay": len(rejected) + 1}, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--stage0", type=Path)
    arguments = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-bootstrap-fields-") as root:
        exercise(arguments.server.resolve(strict=True),
                 arguments.stage0 and arguments.stage0.resolve(strict=True), Path(root))
