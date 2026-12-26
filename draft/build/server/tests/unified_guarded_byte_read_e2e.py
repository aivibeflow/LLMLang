"""Compare three shipped guarded byte readers with their unified MCP publications."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_index_reference import index_hash
from mcp_e2e import local, scope
from unified_duplicates_e2e import create, session
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_size_spelling_e2e import apply, public_function

PACKAGES = Path(__file__).resolve().parents[3] / "packages"
COMPILER = historical_package("bootstrap_rust_compiller")
FRAMING = Path(__file__).resolve().parent / "fixtures/bootstrap_spg_framing"
ROWS = {
    "read": (COMPILER, "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c",
             index_hash(), 2),
    "hex": (FRAMING, "a4a69c6cb551d3c3675afeae00a15f7e6c730d00656da5b21c37ad2bcbbcbf2c",
            "68152b8de41179d4e6eb4a57a3b2909841f2569a8c3ae5f13143568cc6c05ef8", 3),
    "identifier": (FRAMING, "d16444f4ae7ba772dd8ad237363cf1e5efdeda15c902ee6164f9dbe9c275a852",
                   "f05032ce0630ba689c119511fa690ff94b0090fae9bb10816a2e3421c14bf9a7", 3),
}
ACTIVE = "active_guarded_byte"
HISTORICAL = "historical_guarded_byte"
TARGET = "linux-x86_64"
VECTORS = {
    "row_projector": "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
    "prefix_rewrite": "747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868",
}


def rows(package, table):
    return json.loads((package / f"{table}.json").read_bytes())


def original(package, implementation, incoming):
    row, = (row for row in rows(package, "functions") if row["implHash"] == implementation)
    signature, = (candidate["functionSignatureContent"] for candidate in rows(package, "function_signatures")
                  if candidate["functionSignatureHash"] == row["functionSignatureHash"])
    if incoming is not None:
        refs = [ref for ref in rows(package, "verification_obligations") if ref.get("calleeImplHash") == implementation]
        assert len(refs) == incoming
        assert all(ref["callerRequiredContractHash"] == row["providedContractHash"] for ref in refs)
    return row, signature


def publish(client, workspace, package, sources):
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "plain", "rules": []}]
    for name, (signature, source) in sources.items():
        group = public_function(package, name, signature, source)
        if package == HISTORICAL:
            # Historical interfaces obtain their signature from their binding.
            del group[1]["signature"]
        operations.extend(group)
    staged = apply(client, workspace, "publish-reads", operations)
    report = client.call("verify_workspace", scope(staged))["report"]
    assert report["ok"], report
    return staged["identities"], client.call("commit_workspace", scope(staged))


def oracle(exports, package, *, checked, namespace):
    runner = """fn main() {{
    let read = |bytes: &[u8], offset: i32, expected: i32| {{
        let result = {namespace}{read}(bytes, offset){unwrap};
        assert_eq!(result, expected);
        println!("{{result}}");
    }};
    for byte in 0..=255u8 {{ read(&[byte], 0, i32::from(byte)); }}
    let sample = [0u8, 1, 127, 128, 254, 255];
    for offset in [i32::MIN, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, i32::MAX] {{
        let expected = usize::try_from(offset).ok().and_then(|i| sample.get(i))
            .copied().map_or(-1, i32::from);
        read(&sample, offset, expected);
    }}
    for offset in [-1, 0, 1] {{ read(&[], offset, -1); }}
    let hex = |bytes: &[u8]| {{
        let expected = bytes.len() == 64 && bytes.iter().all(|b| (b'0'..=b'9').contains(b)
                                                               || (b'a'..=b'f').contains(b));
        let result = {namespace}{hex}(bytes){unwrap};
        assert_eq!(result, expected);
        println!("{{result}}");
    }};
    let ident = |bytes: &[u8], mixed: bool| {{
        let expected = !bytes.is_empty() && bytes.len() <= 64
            && bytes.iter().enumerate().all(|(index, b)| b.is_ascii_uppercase()
                || (mixed && b.is_ascii_lowercase()) || *b == b'_' || (index != 0 && b.is_ascii_digit()));
        let result = {namespace}{identifier}(bytes, mixed){unwrap};
        assert_eq!(result, expected);
        println!("{{result}}");
    }};
    for byte in 0..=255u8 {{
        let mut text = [b'a'; 64];
        text[0] = byte;
        hex(&text);
        text[0] = b'a';
        text[63] = byte;
        hex(&text);
        for mixed in [false, true] {{
            ident(&[byte, b'A'], mixed);
            ident(&[b'A', byte], mixed);
        }}
    }}
    for size in [0, 63, 65] {{ hex(&vec![b'a'; size]); }}
    for size in [0, 64, 65] {{ ident(&vec![b'A'; size], false); }}
}}
"""
    return runner.format(**{name: exports[f"{package}.{name}"] for name in ROWS},
                         namespace=namespace, unwrap=".unwrap()" if checked else "")


def run_oracle(work, source, level, *rustc_args):
    rustc = os.environ.get("RUSTC", "rustc")
    path = work / "read.rs"
    path.write_bytes(source)
    binary = work / "compare"
    compilation = subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={level}",
                                  *rustc_args, str(path), "-o", str(binary)],
                                 capture_output=True, timeout=60)
    assert compilation.returncode == 0, compilation.stderr.decode()
    return subprocess.check_output([binary], timeout=10).splitlines()


def compare(work, active, historical, level):
    # Each artifact has the same internal Rust crate name.
    observations = []
    for build, package in ((active, ACTIVE), (historical, HISTORICAL)):
        source = oracle(build["exports"], package, checked=package == ACTIVE, namespace="native::")
        observations.append(run_oracle(work, source.encode(), level,
                                       "--extern", f"native={build['artifact']}"))
    assert observations[0] == observations[1] and len(observations[0]) == 1813
    return observations[0]


def predicate_oracle(exports, namespace):
    fixed = exports[f"{ACTIVE}.fixed_predicate"]
    mode = exports[f"{ACTIVE}.mode_predicate"]
    return f"""fn main() {{
        let mut bytes = [235u8; 64];
        assert!({namespace}{fixed}(&bytes).unwrap());
        bytes[0] = b'!';
        assert!(!{namespace}{fixed}(&bytes).unwrap());
        assert!(!{namespace}{fixed}(&bytes[..63]).unwrap());
        bytes[0] = 235;
        bytes[63] = b'!';
        assert!(!{namespace}{fixed}(&bytes).unwrap());
        for mixed in [false, true] {{
            assert!(!{namespace}{mode}(&[], mixed).unwrap());
            assert!(!{namespace}{mode}(&[b'A'; 65], mixed).unwrap());
            assert!({namespace}{mode}(b"AA", mixed).unwrap());
            assert_eq!({namespace}{mode}(b"A!", mixed).unwrap(), mixed);
            assert!(!{namespace}{mode}(b"!A", mixed).unwrap());
        }}
    }}\n"""


def check_vectors(client, workspace, plain):
    barriers = {}
    for name, implementation in VECTORS.items():
        row, signature = original(COMPILER, implementation, None)
        assert signature.endswith(" -> ByteVec"), signature
        operation = public_function(ACTIVE, name, signature,
                                    row["canonicalBody"].replace("as Usize", "as USize"))[0]
        error = apply(client, workspace, name, [plain, operation], succeeds=False)
        assert "does not admit the ByteVec type" in error["message"], error
        barriers[name] = error["message"]
    return barriers


def exercise(server, stage0, work):
    originals = {name: original(package, implementation, incoming)
                 for name, (package, implementation, _, incoming) in ROWS.items()}
    historical_sources = {name: (signature, row["canonicalBody"]) for name, (row, signature) in originals.items()}
    active_sources = {name: (signature, source.replace("Usize", "USize"))
                      for name, (signature, source) in historical_sources.items()}
    predicates = {
        "fixed_predicate": ("(data: ByteSlice) -> Bool", """{
            if slice::len(data) != 64 { return false; }
            let mut at: USize = 0;
            while at < 64 {
                let value = data[at];
                if value < 235 { return false; }
                at += 1;
            }
            true
        }"""),
        "mode_predicate": ("(data: ByteSlice, allow_tail: Bool) -> Bool", """{
            let width = slice::len(data);
            if width == 0 || width > 64 { return false; }
            let mut at: USize = 0;
            while at < width {
                let value = data[at];
                if value != b'A' && !(allow_tail && 0usize < at) { return false; }
                at += 1;
            }
            true
        }"""),
    }
    assert all(source.count("Usize") == 1 for _, source in historical_sources.values())
    with session(server, work / "state") as client:
        workspace = create(client, ACTIVE)
        plain = {"op": "put_contract", "id": "plain", "rules": []}
        controls = {
            "read": [
                ("old-spelling", historical_sources["read"][1]),
                ("missing-signed-guard", ("if offset < 0_i32 { return -1_i32; }", "")),
                ("allows-length", ("index >= slice::len(input)", "index > slice::len(input)")),
                ("different-index", ("input[index]", "input[index + 1]")),
                ("different-sentinel", ("return -1_i32; }\n    return input",
                                        "return -2_i32; }\n    return input")),
            ],
            "hex": [
                ("old-spelling", historical_sources["hex"][1]),
                ("allows-length", ("while i < 64", "while i <= 64")),
                ("different-index", ("value[i]", "value[i + 1]")),
                ("wrong-length-guard", ("!= 64", "< 64")),
            ],
            "identifier": [
                ("old-spelling", historical_sources["identifier"][1]),
                ("allows-length", ("while i < length", "while i <= length")),
                ("bad-step", ("i += 1", "i += 2")),
            ],
        }
        for name, cases in controls.items():
            signature, source = active_sources[name]
            for key, mutation in cases:
                bad = source.replace(*mutation) if isinstance(mutation, tuple) else mutation
                assert bad != source, (name, key)
                error = apply(client, workspace, f"{name}-{key}", [
                    plain, *public_function(ACTIVE, name, signature, bad),
                ], succeeds=False)
                assert error["code"] in {"ValidationFailed", "InvalidRequest"}, error
                assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == 0

        claim = {"op": "put_contract", "id": "claim", "rules": [{"kind": "ensures", "predicate": False}]}
        signature, source = active_sources["read"]
        wrong_binding = public_function(ACTIVE, "read", signature, source)
        wrong_binding[2]["implementation"] = ROWS["read"][1]
        error = apply(client, workspace, "historical-implementation", [plain, *wrong_binding],
                      succeeds=False)
        assert ROWS["read"][1] in error["message"], error
        claimed = public_function(ACTIVE, "read", signature, source)
        claimed[0]["provided_contract"] = local("claim")
        error = apply(client, workspace, "false-provided", [plain, claim, *claimed], succeeds=False)
        assert error["code"] == "ValidationFailed", error
        assert error["message"] == "unsupported guarded byte read contract or signature", error
        barriers = check_vectors(client, workspace, plain)

        rejected = create(client, "guarded_byte_bad_contract")
        claimed = public_function("guarded_byte_bad_contract", "read", signature, source)
        claimed[1]["public_contract"] = local("claim")
        staged = apply(client, rejected, "false-public", [plain, claim, *claimed])
        verification = client.call("verify_workspace", scope(staged))["report"]
        assert not verification["ok"], verification
        error = client.call("commit_workspace", scope(staged), succeeds=False)
        assert error["code"] == "VerificationFailed", error

        ids, active = publish(client, workspace, ACTIVE, active_sources | predicates)
        graph = client.call("inspect_spg", {"package_name": ACTIVE, "mode": "raw"})["tables"]
        active_rows = graph["functions"]
        hashes = {}
        for name, (_, implementation, expected_body_hash, _) in ROWS.items():
            canonical = graph["functions"][ids[name]]
            assert canonical["bodyHash"] == expected_body_hash
            assert canonical["implHash"] != implementation
            assert canonical["canonicalTextVersion"] == 1
            assert isinstance(canonical["canonicalBody"], str)
            semantic = canonical["semanticBody"]
            assert semantic["body"]["parameters"][0] == "Sequence<U8>"
            if name == "read":
                assert "let index = offset as USize" in canonical["canonicalBody"]
            hashes[name] = [ids[name], expected_body_hash]
        for name, (_, source) in predicates.items():
            canonical = active_rows[ids[name]]
            assert canonical["canonicalTextVersion"] == 1
            predicate = next(line.strip() for line in source.splitlines() if line.strip().startswith("if value "))
            assert predicate in canonical["canonicalBody"]

        historical_ws = client.call("create_package", {
            "name": HISTORICAL, "language_version": "2.5.8.1.1",
        })
        historic_ids, historical = publish(client, historical_ws, HISTORICAL, historical_sources)
        for name, (_, implementation, _, _) in ROWS.items():
            assert historic_ids[name] == implementation
            assert historic_ids["plain"] == originals[name][0]["providedContractHash"]
        historical_builds = {
            level: client.call("build_package", {
                "snapshot_id": historical["snapshot_id"], "target": TARGET, "optimize": bool(level),
            }) for level in (0, 3)
        }

    cold_path = clean_git_package(work, active)
    with session(server, work / "cold", "sqlite") as client:
        imported = client.call("import_package", {"path": str(cold_path)})
        assert imported["version_hash"] == active["version_hash"]
        graph = client.call("inspect_spg", {"package_name": ACTIVE, "mode": "raw"})["tables"]
        assert all(graph["functions"][impl] == active_rows[impl] for impl, _ in hashes.values())
        assert all(graph["functions"][ids[name]] == active_rows[ids[name]] for name in predicates)

        for wrong in ("f" * 64, historical["snapshot_id"]):
            error = client.call("build_package", {
                "package_name": ACTIVE, "target": TARGET, "expected_version_hash": wrong,
            }, succeeds=False)
            assert error["code"] == "MissingDependency", error
        for level in (0, 3):
            new_build = client.call("build_package", {
                "package_name": ACTIVE, "expected_version_hash": active["version_hash"],
                "target": TARGET, "optimize": bool(level),
            })
            assert new_build["build_inputs"]["version_hash"] == active["version_hash"]
            observations = compare(work, new_build, historical_builds[level], level)
            assert run_oracle(work, predicate_oracle(new_build["exports"], "native::").encode(), level,
                              "--extern", f"native={new_build['artifact']}") == []
    receipt = {"identities": hashes, "version": active["version_hash"],
               "observations": 7252, "cases_per_build": 1813, "optimization_levels": [0, 3],
               "byte_vec_barriers": barriers}
    if stage0 is not None:
        command = [stage0, cold_path]
        source = subprocess.check_output(command, timeout=60)
        assert source and source == subprocess.check_output(command, timeout=60)
        runner = source + oracle(new_build["exports"], ACTIVE, checked=True, namespace="").encode()
        assert run_oracle(work, runner, 0) == observations
        assert run_oracle(work, source + predicate_oracle(new_build["exports"], "").encode(), 0) == []
        receipt["stage0_rust_sha256"] = hashlib.sha256(source).hexdigest()
        receipt["observations"] += len(observations)
    print(json.dumps(receipt, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--stage0", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-guarded-byte-") as root:
        exercise(args.server.resolve(strict=True), args.stage0 and args.stage0.resolve(strict=True), Path(root))
