"""Add the four portable validator providers to the restored first-block compiler.

Pass the archive directory written by unified_first_block_e2e.py --output.
Optional --output retains only the component packages, exact build inputs and
the refused portable validator probe for an independent replay.
"""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import shutil
from tempfile import TemporaryDirectory

from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_first_block_e2e import open_workspace, package_tables
from unified_framing_vector_e2e import source
from unified_launch_arguments_e2e import EMPTY_CONTRACT, VALIDATOR, VALIDATOR_BODY_HASH
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness


OWNER = "bootstrap_rust_compiller"
TARGET = {"arch": "x86_64", "os": "linux"}
BASE_OWNER = "cdaa867f8a40c6f2deb3a5694cc699e6be7b764bcadfe4f89fc6af04816eb306"
STDLIB = "036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28"
COMPONENT = "2abdc811632d220f4dd66473a6b6aa1803eba10c751bd6c18ee709eba6d59286"
COMPONENT_RUST = "b5c269ea27fa384b8c28e2d0d6ce2ca15073a73764823548a7c3697efd35a1c4"
VALIDATOR_SOURCE = "3f8707d893a96998f71015f5bdaa24d8ee1cd23bc4ded77df2966abc4dafd17f"
DEPENDENCIES = ("builtin", "syscalls", "stdlib")
PROVIDERS = {
    "capacity": ("5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90",
                 "1e7222ad99ceb96ed99a992df63c941a42c8d6f14cd0718c5ee3d677ba17ada7"),
    "stride": ("40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139",
               "37de9364406ac9ae8346eb35557242d30784be671f5a2d6ece265a380c28f0a3"),
    "signed_read": ("c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c",
                    "7e78603ed7132d8b439a73660e497eab5f9fbee3197ef57f8c4bdbfd9ff812cd"),
    "layout": ("5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274",
               "e73407dc02d4c2c0644b34e186a58d2eac39d07c5179fe86afee709efbc6546c"),
}
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}


def archive_files(path):
    return {item.relative_to(path).as_posix(): sha256(item.read_bytes()).hexdigest()
            for item in path.rglob("*") if item.is_file()}


def restore(client, catalog, receipt, owner=None):
    names = DEPENDENCIES if owner else (*DEPENDENCIES, OWNER)
    for name in names:
        package = catalog / "packages" / name / "@unified"
        expected = receipt["publications"][name]
        assert archive_files(package) == expected["archive_files"], name
        actual = client.call("import_package", {"path": str(package)})
        assert all(actual[key] == expected[key] for key in ("version_hash", "imports")), actual
    if owner:
        archive, expected = owner
        actual = client.call("import_package", {"path": str(archive)})
        assert all(actual[key] == expected[key] for key in ("version_hash", "imports")), actual


def archived_body(pin):
    row, prototype, body = source(OWNER, pin)
    assert row["providedContractHash"] == EMPTY_CONTRACT and not row["arch"] and not row["os"], row
    return prototype, re.sub(r"\bUsize\b", "USize", body)


def expect_validator_refusal(client, staged, component=COMPONENT):
    prototype, body = archived_body(VALIDATOR)
    for old, active in PROVIDERS.values():
        assert old in body
        body = body.replace(old, active)
    digest = sha256(body.encode("utf-8")).hexdigest()
    assert digest == VALIDATOR_SOURCE, digest
    operation = {
        "op": "put_function", "id": "validator", "signature": prototype,
        "canonical_body": body, "provided_contract": EMPTY_CONTRACT,
    }

    address = {"workspace_id": staged["workspace_id"]}
    query = {**address, "mode": "raw"}
    before = client.call("inspect_workspace", address)
    tables = client.call("inspect_spg", query)["tables"]
    refusal = apply(client, staged, "portable-validator-remains-unpublished", [operation], succeeds=False)
    assert (refusal["code"], refusal["message"]) == (
        "InvalidArguments", "frame validator whole-body verification is required",
    ), refusal
    assert client.call("inspect_workspace", address) == before
    assert client.call("inspect_spg", query)["tables"] == tables

    report = refusal["verification"]["frame_validator"]
    target = {"arch": "", "os": ""}
    assert report["target"] == target
    assert report["status"] == "REQUIRES_WHOLE_BODY_VERIFICATION"
    assert report["signature"] == prototype and report["body_hash"] == VALIDATOR_BODY_HASH
    expected = [
        {"role": role, "implementation_hash": PROVIDERS[provider][1], "required_contract_hash": EMPTY_CONTRACT}
        for role, provider in (("capacity_minimum", "capacity"), ("capacity_maximum", "capacity"),
                               ("layout", "layout"), ("stride", "stride"), ("read", "signed_read"))
    ]
    assert report["call_sites"] == expected, report
    return {
        "schema": "llmlang-frame-validator-authoring-probe/v1",
        "owner": OWNER, "owner_version": component, "archive_implementation": VALIDATOR,
        "shape": "archived guarded checked-match validator with USize and the four active portable providers",
        "comparison_body_hash": VALIDATOR_BODY_HASH, "source_sha256": digest, "target": target,
        "operation": operation, "observed_status": report["status"], "call_sites": expected,
    }


def author(client, original, *, stdlib=STDLIB, component=COMPONENT):
    workspace = open_workspace(client, OWNER)
    staged_changes = [PLAIN]
    for role in ("capacity", "stride", "signed_read"):
        prototype, body = archived_body(PROVIDERS[role][0])
        staged_changes.extend(public_function(OWNER, role, prototype, body))
    staged = apply(client, workspace, "frame-validator-leaves", staged_changes)
    for role in ("capacity", "stride", "signed_read"):
        assert staged["identities"][role] == PROVIDERS[role][1], staged

    prototype, layout = archived_body(PROVIDERS["layout"][0])
    for role in ("stride", "signed_read"):
        layout = layout.replace(*PROVIDERS[role])
    old_reader = layout.replace(*reversed(PROVIDERS["signed_read"]))
    assert old_reader != layout
    query = {"workspace_id": staged["workspace_id"], "mode": "raw"}
    before = client.call("inspect_spg", query)["tables"]
    refused = apply(client, staged, "reject-archived-reader", [
        PLAIN, *public_function(OWNER, "layout", prototype, old_reader),
    ], succeeds=False)
    assert "signed byte call requires its exact pin" in refused["message"], refused
    assert client.call("inspect_spg", query)["tables"] == before

    staged = apply(client, staged, "frame-validator-layout", [
        PLAIN, *public_function(OWNER, "layout", prototype, layout),
    ])
    assert staged["identities"]["layout"] == PROVIDERS["layout"][1]
    report = verify(client, staged)["report"]["report"]
    proof, = (row for row in report["sequence_checks"] if row["kind"] == "checked_frame_layout")
    leaves = {PROVIDERS["stride"][1], PROVIDERS["signed_read"][1]}
    assert proof["status"] == "VERIFIED" and proof["implementation_hash"] == PROVIDERS["layout"][1]
    assert {row["callee_impl_hash"] for row in proof["providers"]} == leaves, proof
    probe = expect_validator_refusal(client, staged, component)

    publication = publish(client, staged)
    assert publication["version_hash"] == component, publication["version_hash"]
    assert publication["imports"] == {"stdlib:native_package": stdlib}
    current = package_tables(client, OWNER)
    assert len(original["functions"]) == 22 and len(current["functions"]) == 26
    assert current["functions"].keys() - original["functions"].keys() == {pin for _, pin in PROVIDERS.values()}
    assert all(current["functions"][pin] == row for pin, row in original["functions"].items())
    for _, pin in PROVIDERS.values():
        row = current["functions"][pin]
        assert row["canonicalTextVersion"] == 1 and row["providedContractHash"] == EMPTY_CONTRACT
        assert not row["arch"] and not row["os"], row

    edges = [row for row in current["verification_obligations"].values()
             if row["kind"] == "call_compatibility" and row["callerImplHash"] == PROVIDERS["layout"][1]]
    assert len(edges) == 2 and {row["calleeImplHash"] for row in edges} == leaves, edges
    return publication, current["functions"], proof, edges, probe


def build(client, level, expected=None):
    arguments = {
        "package_name": OWNER, "target": "linux-x86_64", "optimize": level == 3,
        "expected_version_hash": COMPONENT, "expected_imports": {"stdlib:native_package": STDLIB},
    }
    if expected is not None:
        arguments["expected_build_inputs"] = expected
    compiled = client.call("build_package", arguments)
    inputs = compiled["build_inputs"]
    assert inputs["generated_source_sha256"] == COMPONENT_RUST, inputs
    assert len(inputs["bindings"]) == 29
    assert {pin for _, pin in PROVIDERS.values()} <= {row["impl_hash"] for row in inputs["bindings"]}
    for name, (_, pin) in PROVIDERS.items():
        assert compiled["exports"][f"{OWNER}.{name}"] == f"llmlang_source_{pin}", compiled
    if expected is not None:
        assert inputs == expected, inputs
    return compiled


def observe(work, compiled, level):
    exports = compiled["exports"]
    names = ", ".join(f"{exports[f'{OWNER}.{name}']} as {name}" for name in PROVIDERS)
    run_native_witness(work, compiled, level, "validator-providers", f"""
use llmlang_native::{{{names}}};

fn main() {{
    for length in [i32::MIN, -1, 0, 1, 1285, i32::MAX] {{
        for cap in [i32::MIN, -1, 0, 1, 1285, i32::MAX] {{
            assert_eq!(capacity(length, cap).unwrap(), i32::from(length <= cap));
        }}
    }}
    for index in -1..=256 {{
        let expected = if (0..=255).contains(&index) {{ 4 + 5 * index }} else {{ -1 }};
        assert_eq!(stride(index).unwrap(), expected);
    }}
    for index in [i32::MIN, i32::MAX] {{
        assert_eq!(stride(index).unwrap(), -1);
    }}
    for value in 0..=255u8 {{
        assert_eq!(signed_read(&[value], 0).unwrap(), i32::from(value));
        for offset in [i32::MIN, -1, 1, i32::MAX] {{
            assert_eq!(signed_read(&[value], offset).unwrap(), -1);
        }}
    }}
    for count in 1..=256 {{
        let length = (4 + 5 * count) as usize;
        for observed in [length - 1, length, length + 1] {{
            let input = vec![0xff; observed];
            assert_eq!(layout(&input, count).unwrap(), i32::from(length == observed));
        }}
    }}
    for count in [i32::MIN, -1, 0, 257, i32::MAX] {{
        assert_eq!(layout(&[0; 1284], count).unwrap(), 0);
    }}
}}
""")
    return {"capacity_cases": 36, "stride_cases": 260, "signed_reader_cases": 1280, "layout_cases": 773}


def retain(output, catalog, receipt, archive, report, probe):
    output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix=".validator-leaves-", dir=output.parent) as temporary:
        staged = Path(temporary) / "verified"
        for name in DEPENDENCIES:
            original = catalog / "packages" / name / "@unified"
            assert archive_files(original) == receipt["publications"][name]["archive_files"]
            shutil.copytree(original, staged / "packages" / name / "@unified")
        shutil.copytree(archive, staged / "packages" / OWNER / "@unified")
        (staged / "validator-authoring-probe.ll").write_text(probe["operation"]["canonical_body"], encoding="utf-8")
        (staged / "validator-authoring-probe.json").write_text(json.dumps(probe, sort_keys=True, indent=2) + "\n",
                                                               encoding="utf-8")
        (staged / "replay.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        staged.rename(output)


def exercise(daemon, catalog, output):
    assert output is None or not output.exists(), output
    base = json.loads((catalog / "replay.json").read_bytes())
    assert base["schema"] == "llmlang-first-block-regeneration/v1" and base["target"] == TARGET
    assert base["publications"][OWNER]["version_hash"] == BASE_OWNER
    assert base["publications"]["stdlib"]["version_hash"] == STDLIB

    with TemporaryDirectory(prefix="llmlang-first-block-validator-leaves-") as temporary:
        work = Path(temporary)
        with session(daemon, work / "author", "file", shutdown_timeout=60) as client:
            restore(client, catalog, base)
            publication, functions, proof, edges, probe = author(client, package_tables(client, OWNER))
            inputs = {f"O{level}": build(client, level)["build_inputs"] for level in (0, 3)}
            archive = clean_git_package(work / "git", publication)
            print(f"Published {COMPONENT} with four validator providers and the original 22 functions", flush=True)

        observations = {}
        for store in ("file", "sqlite"):
            observations[store] = {}
            with session(daemon, work / f"cold-{store}", store, shutdown_timeout=60) as client:
                assert not client.call("inspect_spg", {})["packages"]
                restore(client, catalog, base, owner=(archive, publication))
                assert package_tables(client, OWNER)["functions"] == functions
                for level in (0, 3):
                    label = f"O{level}"
                    compiled = build(client, level, inputs[label])
                    witness = work / f"{store}-{label}"
                    witness.mkdir()
                    observations[store][label] = observe(witness, compiled, level)
                    shutil.rmtree(witness)
                    print(f"Cold {store} {label}: all four portable providers passed", flush=True)
        assert observations["file"] == observations["sqlite"]
        with daemon.open("rb") as stream:
            daemon_hash = file_digest(stream, "sha256").hexdigest()
        report = {
            "schema": "llmlang-first-block-validator-leaves/v1",
            "target": TARGET, "daemon_sha256": daemon_hash, "base": BASE_OWNER,
            "publication": {"name": OWNER, "version_hash": publication["version_hash"],
                            "imports": publication["imports"], "build_inputs": inputs, "archive_files": archive_files(archive)},
            "provider_pins": {role: pin for role, (_, pin) in PROVIDERS.items()},
            "layout_proof": proof, "layout_edges": edges, "observed": observations,
            "validator_refusal": {"status": probe["observed_status"], "body_hash": probe["comparison_body_hash"],
                                  "call_sites": probe["call_sites"]},
            "validator_authoring_probe": {"source": "validator-authoring-probe.ll",
                                          "metadata": "validator-authoring-probe.json",
                                          "source_sha256": probe["source_sha256"], "target": probe["target"],
                                          "signature": probe["operation"]["signature"],
                                          "comparison_body_hash": probe["comparison_body_hash"]},
        }
        if output is not None:
            retain(output, catalog, base, archive, report, probe)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("daemon", type=Path, help="unified-conformance daemon")
    parser.add_argument("catalog", type=Path, help="retained output of unified_first_block_e2e.py")
    parser.add_argument("--output", type=Path, help="retain exact packages, build inputs and probe")
    exercise(**vars(parser.parse_args()))
