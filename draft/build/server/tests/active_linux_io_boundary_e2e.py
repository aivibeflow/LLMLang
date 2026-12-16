"""Run the shipped stdlib hello-world and locate its unified admission limits."""

import argparse
import errno
import fcntl
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_u149_repin_e2e import run_bound_queries
from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_named_syscall_e2e import BODY, SIGNATURE
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


TARGET = "linux-x86_64"
PINS = {
    "builtin": ("0.4.32", "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f"),
    "syscalls": ("39", "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661"),
    "darwin_io": ("0.3.0", "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7"),
    "stdlib": ("0.9.42", "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f"),
}
# The application is selected from its checked-in entry point below.
HELLO = DRAFT / "examples" / "0001-hello-world"
HELLO_SNAPSHOT = "f4bc8826897d71c6dd6c8a14d2278a97eb1158052af500e57162b76c381deaa7"
ENTRY = "d410c6577582f3ae3d005fe518b1a0a328fb5c84887350d0f61c04b7b06026e3"
WRITE = "964206d68d5b014cbed8f8e84a1e256e89f3202e777b22cabbf7836c662edc88"
READ = "3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e"

LINUX_IO = {
    "stdin": "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1",
    "read": "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc",
    "stdout": "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
    "write_all": "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504",
}
LINUX_FILE = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae"
TRANSFER_ERROR = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f"


def stage_launcher_io(client, historical):
    """Restamp the real Linux interface requirements without admitting their bodies."""
    workspace = create(client, "stdlib")
    enums = [row for row in historical["constants"].values()
             if row["name"] in {"stdlib.FileAccess", "stdlib.IoError", "stdlib.ReadOutcome"}]
    assert len(enums) == 3
    workspace = apply(client, workspace, "io-enums", [
        {"op": "put_enum", "id": row["name"].split(".")[-1], "name": row["name"],
         "copy_policy": "copyable", "variants": [
             {"payload": [], **variant} for variant in row["canonicalDeclaration"]["enumeration"]["variants"]
         ]} for row in enums
    ])
    assert set(workspace["identities"].values()) == {row["constantHash"] for row in enums}

    structures = [historical["structures"][pin]["canonicalDeclaration"]
                  for pin in (LINUX_FILE, TRANSFER_ERROR)]
    operations = []
    for declaration in structures:
        fields = []
        for field in declaration["fields"]:
            kind = field["kind"]
            shape = {"constant_hash": kind["constantHash"]} if "constantHash" in kind else kind["scalar"]
            fields.append({"name": field["name"], "type": shape})
        operations.append({
            "op": "put_structure", "id": declaration["name"].split(".")[-1], "name": declaration["name"],
            "fields": fields, "parents": [], "copy_policy": declaration["copyPolicy"],
            **{key: declaration[key] for key in ("cleanup", "resource") if key in declaration},
        })
    workspace = apply(client, workspace, "io-resources", operations)
    pins = {LINUX_FILE: workspace["identities"]["File"], TRANSFER_ERROR: workspace["identities"]["TransferError"]}
    assert all(prior != active for prior, active in pins.items())
    abi = {"abi": "linux-x86_64-sysv", "version": 1}
    file_offsets = {"field_offsets": [0, 4], "size": 8, "alignment": 4, "internal_padding": [],
                    "trailing_padding": 0, "array_stride": 8}
    transfer_offsets = {"field_offsets": [0, 8], "size": 16, "alignment": 8,
                        "internal_padding": [{"offset": 4, "size": 4}],
                        "trailing_padding": 0, "array_stride": 16}

    def layout_identity(domain, material):
        payload = json.dumps(material, sort_keys=True, separators=(",", ":")).encode()
        return sha256(domain.encode() + b"\0" + payload).hexdigest()

    layouts = {}
    for name, pin, geometry in (("File", pins[LINUX_FILE], file_offsets),
                                ("TransferError", pins[TRANSFER_ERROR], transfer_offsets)):
        layout = layout_identity("llmlang-structure-layout/v2", [pin, abi, geometry])
        record_type = layout_identity("llmlang-structure-type/v3", [layout])
        workspace = apply(client, workspace, f"exact-{name}-layout", [
            {"op": "put_structure_layout", "id": "layout", "structure": pin,
             "target_abi_profile": abi, "fields": []},
            {"op": "put_structure_type", "id": "record_type", "layout": local("layout")},
        ])
        assert workspace["identities"] == {"layout": layout, "record_type": record_type}, workspace
        layouts[pin] = record_type
        enum_field = "access" if name == "File" else "cause"
        refused = apply(client, workspace, f"enum-member-order-{name}", [{
            "op": "put_structure_layout", "id": "layout", "structure": pin, "target_abi_profile": abi,
            "fields": [{"name": enum_field, "options": [{"byte_order": "be"}]}],
        }], succeeds=False)
        assert "does not support a byte order" in refused["message"], refused
    read_outcome = next(row["constantHash"] for row in enums if row["name"] == "stdlib.ReadOutcome")
    workspace = apply(client, workspace, "payload-enum-record", [{
        "op": "put_structure", "id": "record", "name": "stdlib.PayloadControl",
        "fields": [{"name": "outcome", "type": {"constant_hash": read_outcome}}],
        "parents": [], "copy_policy": "copyable",
    }])
    refused = apply(client, workspace, "payload-enum-geometry", [{
        "op": "put_structure_layout", "id": "layout", "structure": workspace["identities"]["record"],
        "target_abi_profile": abi, "fields": [],
    }], succeeds=False)
    assert "unit-only enum" in refused["message"], refused
    print(f"Exact Linux File / TransferError types from independent ADR-066 geometry: {layouts}")

    protos = {}
    for name, pin in LINUX_IO.items():
        row = historical["functions"][pin]
        interface, = (historical["interfaces"][binding["interfaceHash"]]
                      for binding in historical["bindings"].values()
                      if binding["implHash"] == pin and historical["interfaces"][binding["interfaceHash"]]["name"] == f"stdlib.io.{name}")
        contract = interface["publicContractHash"]
        assert contract == row["providedContractHash"] and (row["arch"], row["os"]) == ("x86_64", "linux")
        rules = [{"kind": rule["kind"], "predicate": rule["predicate"]["expression"]}
                 for rule in historical["contract_rules"].values() if rule["contractHash"] == contract]
        assert rules == ([{"kind": "ensures", "predicate": "read_writes_prefix(dst)"}] if name == "read" else [])
        signature = historical["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
        body = row["canonicalBody"].replace("Usize", "USize")
        for prior, active in pins.items():
            signature = signature.replace(prior, active)
            body = body.replace(prior, active)
        workspace = apply(client, workspace, f"retain-{name}", [
            {"op": "put_contract", "id": "exact", "rules": rules},
            {"op": "put_interface", "id": name, "name": f"stdlib.io.{name}",
             "signature": signature, "public_contract": local("exact")},
        ])
        assert workspace["identities"]["exact"] == contract
        staged_pin = workspace["identities"][name]
        assert staged_pin != interface["interfaceHash"]
        graph = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "mode": "raw"})["tables"]
        proto = graph["interfaces"][staged_pin]
        signature_pin = proto["functionSignatureHash"]
        assert graph["function_signatures"][signature_pin]["functionSignatureContent"] == signature
        assert signature_pin != row["functionSignatureHash"]
        refusal = apply(client, workspace, f"body-{name}", [{
            "op": "put_function", "id": name, "signature": signature, "canonical_body": body,
            "provided_contract": contract, "arch": "x86_64", "os": "linux",
        }], succeeds=False)
        if name == "read":
            assert refusal["code"] == "InvalidArguments" and "exact syscalls version pin" in refusal["message"], refusal
            wrong = body.replace("as U32 , dst , count", "as U32 , dst , 0")
            assert wrong != body
            bad = apply(client, workspace, "read-swapped-count", [{
                "op": "put_function", "id": name, "signature": signature, "canonical_body": wrong,
                "provided_contract": contract, "arch": "x86_64", "os": "linux",
            }], succeeds=False)
            assert "exact resource and outcome branches" in bad["message"], bad
            tail = body.rindex("Ok (")
            suffix = body[:tail] + "if result < count as I64 { dst[result as USize] = 7u8; } " + body[tail:]
            bad = apply(client, workspace, "read-falsified-prefix", [{
                "op": "put_function", "id": name, "signature": signature, "canonical_body": suffix,
                "provided_contract": contract, "arch": "x86_64", "os": "linux",
            }], succeeds=False)
            assert "writes outside the successfully transferred prefix" in bad["message"], bad
        elif name in ("stdin", "stdout"):
            assert "exact syscalls version pin" in refusal["message"], refusal
            for label, wrong, reason in (
                ("duplicate-command", body.replace("1030u32", "0u32"), "resource acquisition requires"),
                ("wrong-record", body.replace(pins[LINUX_FILE], pins[TRANSFER_ERROR]), "different record pin"),
                ("flags-command", body.replace("stream) as U32 , 3u32", "stream) as U32 , 4u32"), "requires F_GETFL"),
                ("mode-mask", body.replace("0x200000i64", "0x400000i64"), "reject incompatible access"),
            ):
                assert wrong != body, label
                error = apply(client, workspace, f"{name}-{label}", [{
                    "op": "put_function", "id": name, "signature": signature, "canonical_body": wrong,
                    "provided_contract": contract, "arch": "x86_64", "os": "linux",
                }], succeeds=False)
                assert reason in error["message"], (name, label, error)
        else:
            assert refusal["code"] == "ValidationFailed" and "unsupported structural Result body" in refusal["message"], refusal
        protos[name] = {"interface": staged_pin, "signature": signature_pin, "contract": contract}

    dispose = historical["functions"]["c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac"]
    dispose_source = dispose["canonicalBody"]
    dispose_signature = historical["function_signatures"][dispose["functionSignatureHash"]]["functionSignatureContent"]
    dispose_signature = dispose_signature.replace(LINUX_FILE, pins[LINUX_FILE])
    for label, source, reason in (
        ("exact", dispose_source, "exact syscalls version pin"),
        ("wrong-close", dispose_source.replace("syscalls::close", "syscalls::fcntl"), "single exact syscalls.close"),
        ("twice", dispose_source.replace("let _ =", "let _ = resource::release(self, |fd| unsafe { syscalls::close(fd) }); let _ ="),
         "release its receiver unconditionally"),
    ):
        assert label == "exact" or source != dispose_source, label
        error = apply(client, workspace, f"file-cleanup-{label}", [{
            "op": "put_function", "id": "dispose", "signature": dispose_signature, "canonical_body": source,
            "provided_contract": dispose["providedContractHash"], "arch": "x86_64", "os": "linux",
        }], succeeds=False)
        assert reason in error["message"], (label, error)

    current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    graph = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "mode": "raw"})["tables"]
    assert current["revision"] == workspace["revision"] and not current["exports"]
    assert not graph["functions"] and not graph["bindings"]
    signature, body = record_choice(pins[LINUX_FILE], pins[TRANSFER_ERROR],
                                             (layouts[pins[LINUX_FILE]], layouts[pins[TRANSFER_ERROR]]))
    refused = apply(client, workspace, "owned-file-missing-cleanup", [{
        "op": "put_function", "id": "choose_file", "signature": signature, "canonical_body": body,
        "provided_contract": protos["stdin"]["contract"], "arch": "x86_64", "os": "linux",
    }], succeeds=False)
    assert "verified unified resource cleanup path" in refused["message"], refused
    print(f"Four staged launcher I/O prototypes: {protos}; structures: {pins}; structural result body refused")


def check_launcher_io_proofs(client, historical):
    """Keep historical proof subjects separate from the new prototypes."""
    read = historical["functions"][LINUX_IO["read"]]
    workspace = client.call("open_workspace", {"snapshot_id": PINS["stdlib"][1]})
    verified = client.call("verify_workspace", scope(workspace))["report"]
    assert verified["ok"], verified
    report = verified["report"]
    boundaries = [boundary for boundary in report["syscall_boundaries"]
                  if boundary["syscall_contract"]["entry"]["syscall"] == "read"
                  and boundary["status"] == "ASSUMED"]
    boundary, = boundaries
    checks = [check for check in report["syscall_checks"]
              if check["implementation_hash"] == read["implHash"] and check["predicate"] == "read_writes_prefix(dst)"]
    assert {check["kind"] for check in checks} >= {"body_conformance", "public_refinement"}
    assert all(check["status"] == "PROVED_UNDER_ASSUMPTION"
               and check["syscall_contract_hash"] == boundary["syscall_contract_hash"] for check in checks)

    write = "".join(historical["functions"][LINUX_IO["write_all"]]["canonicalBody"].split())
    for exact in ("whiletransferred<length", "&src[transferredasUsize..]", "Ok(count)=>transferred+=count",
                  "::Interrupted)=>continue", "{cause,transferred}"):
        assert exact in write, exact
    # The success count comes from the provider's transfer bound. Retry
    # and other errors keep the previous count because their arms never
    # assign to `transferred`. No kernel fact is added by these queries.
    prelude = """
(set-logic QF_LIA)
(declare-const length Int)
(declare-const transferred Int)
(declare-const count Int)
(assert (<= 0 transferred))
(assert (< transferred length))
(define-fun suffix () Int (- length transferred))
(define-fun success () Bool (<= 1 count suffix))
"""
    queries = [
        ("shared-suffix", "true", "(<= 0 transferred length)", "unsat"),
        ("positive-write-progress", "success", "(< transferred (+ transferred count) (+ length 1))", "unsat"),
        ("remaining-suffix-after-write", "success", "(= (- length (+ transferred count)) (- suffix count))", "unsat"),
        ("interrupted-keeps-suffix", "(= count 0)", "(= (- length (+ transferred count)) suffix)", "unsat"),
        ("oversized-success-escapes-suffix", "(> count suffix)", "(<= (+ transferred count) length)", "sat"),
    ]
    outcomes = run_bound_queries([
        (name, f"{prelude}\n(assert {premise})\n(assert (not {goal}))", result)
        for name, premise, goal, result in queries
    ])
    print(f"Historical read prefix on {boundary['syscall_contract_hash']}; conditional write obligations: {outcomes}")


def record_choice(owner, failure, types=None):
    ok = f'{{"struct_impl_hash":"{owner}"}}'
    err = f'{{"struct_impl_hash":"{failure}"}}'
    signature = f'(keep: Bool, file: {ok}, failure: {err}) -> {{"result":[{ok},{err}]}}'
    owner_type, failure_type = types or (owner, failure)
    body = f"""{{ let kept: Record_{owner_type} = file;
        let rejected: Record_{failure_type} = failure;
        if keep {{ return Ok(kept); }} Err(rejected) }}"""
    return signature, body


def check_structural_result(server, work):
    name = "record_outcome"
    with session(server, work / "author") as client:
        workspace = create(client, name)
        workspace = apply(client, workspace, "failure-kind", [{
            "op": "put_enum", "id": "cause", "name": f"{name}.Cause", "copy_policy": "copyable",
            "variants": [{"name": "Interrupted", "payload": []}, {"name": "WriteZero", "payload": []}],
        }])
        cause = workspace["identities"]["cause"]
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
        staged = apply(client, workspace, "move-result", operations(body))
        verify(client, staged)
        package = publish(client, staged)
        pin = staged["identities"]["choose"]
        entry = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"][pin]
        assert entry["canonicalTextVersion"] == 1
        assert "Ok(kept)" in entry["canonicalBody"] and "Err(rejected)" in entry["canonicalBody"]
        assert entry["semanticBody"]["body"]["result"] == f"Result<Record_{types[0]}, Record_{types[1]}>"
        build_args = {"target": TARGET, "package_name": name}
        receipts = {level: client.call("build_package", {**build_args, "optimize": bool(level)})["build_inputs"]
                    for level in (0, 3)}

    for backend in ("file", "sqlite"):
        restored = clean_git_package(work / backend, package)
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(restored)})["version_hash"] == package["version_hash"]
            assert client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"][pin] == entry
            for level, receipt in receipts.items():
                built = client.call("build_package", {**build_args, "optimize": bool(level),
                                    "expected_build_inputs": receipt})
                symbol = built["exports"][f"{name}.choose"]
                test = work / f"{backend}-{level}.rs"
                test.write_text(f"""
use library::{{Record_{owner} as Owner, Record_{failure} as Failure, Constant_{cause} as Cause}};
fn main() {{
    let result = library::{symbol}(true, Owner {{ token: 17 }}, Failure {{ cause: Cause::Interrupted, transferred: 9 }});
    assert_eq!(result.ok().unwrap().token, 17);
    let result = library::{symbol}(false, Owner {{ token: 21 }}, Failure {{ cause: Cause::WriteZero, transferred: 19 }});
    let failure = result.err().unwrap();
    assert_eq!(failure.transferred, 19);
    assert_eq!(failure.cause, Cause::WriteZero);
}}
""")
                executable = test.with_suffix("")
                subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", str(test),
                                "--extern", f"library={built['artifact']}", "-o", str(executable)],
                               check=True, timeout=60)
                subprocess.run([executable], check=True, timeout=10)
    print(f"Owned structural Result {pin}, BodyHash {entry['bodyHash']}, verified both branches through File and SQLite O0/O3")


def restore(client):
    assert client.call("inspect_spg", {})["packages"] == []
    for name, (label, identifier) in PINS.items():
        imported = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
        assert (imported["version"], imported["snapshot_id"]) == (label, identifier), imported
    imported = client.call("import_package", {"path": str(HELLO)})
    assert imported["snapshot_id"] == HELLO_SNAPSHOT, imported


def inspect(client, snapshot):
    return client.call("inspect_spg", {"snapshot_id": snapshot, "mode": "raw"})


def expect_authoring_boundary(client, archive, implementation, dependency, diagnostic):
    graph = inspect(client, archive)
    row = graph["tables"]["functions"][implementation]
    signature = graph["tables"]["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
    provider = inspect(client, PINS[dependency][1])
    binding_version, = provider["tables"]["versions"]
    workspace = create(client, f"linux-io-boundary-{dependency}")
    refused = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "source-and-actual-dependency",
        "operations": [
            {"op": "put_import", "library": dependency, "type": "native_package", "version": binding_version},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "original", "signature": signature,
             "canonical_body": row["canonicalBody"], "provided_contract": local("plain"),
             "arch": row["arch"], "os": row["os"]},
        ],
    }, succeeds=False)
    assert refused["code"] == "InvalidArguments" and diagnostic in refused["message"], refused
    still = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    assert still["revision"] == workspace["revision"], still
    print(f"{archive[:8]} via {dependency}: {refused['message']}")


def check_current_buffer_prototypes(client):
    syscalls = inspect(client, PINS["syscalls"][1])["tables"]
    builtin = inspect(client, PINS["builtin"][1])["tables"]
    version, = builtin["versions"]
    workspace = create(client, "syscalls")
    missing = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "historical-builtin-pin",
        "operations": [{"op": "put_import", "library": "builtin", "type": "native_package", "version": version}],
    }, succeeds=False)
    assert missing["code"] == "MissingDependency" and version in missing["message"], missing
    staged = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "retained-contract",
        "operations": [{"op": "put_contract", "id": "plain", "rules": []}],
    })
    plain = staged["identities"]["plain"]
    for name, implementation, kind in (("read", READ, "WriteBuffer"), ("write", WRITE, "ReadBuffer")):
        exact, = (item for item in syscalls["interfaces"].values() if item["name"] == f"syscalls.{name}")
        selected, = (item for item in syscalls["bindings"].values()
                     if item["interfaceHash"] == exact["interfaceHash"])
        row = syscalls["functions"][implementation]
        assert selected["implHash"] == implementation and (row["arch"], row["os"]) == ("x86_64", "linux")
        assert exact["publicContractHash"] == row["providedContractHash"] == plain
        historical = syscalls["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
        assert historical == f"(fd: U32, buf: {kind}<count>, count: Usize) -> AbiResult"
        signature = f"(fd: U32, buf: {kind}<count>, count: USize) -> I64"
        staged = client.call("apply_change_set", {
            **scope(staged), "idempotency_key": f"{name}-prototype",
            "operations": [{"op": "put_interface", "id": name, "name": f"syscalls.{name}",
                            "signature": signature, "public_contract": plain}],
        })
        draft = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "mode": "raw"})["tables"]
        interface = draft["interfaces"][staged["identities"][name]]
        stored = draft["function_signatures"][interface["functionSignatureHash"]]
        assert stored["functionSignatureContent"] == signature
        assert stored["functionSignatureHash"] != row["functionSignatureHash"]
        refusals = (
            ("historical-result", historical.replace("Usize", "USize"), "exact ordered dependent signature"),
            ("exact-count", signature, "exact builtin version pin"),
            ("wrong-count", signature.replace("<count>", "<fd>"), "exact ordered dependent signature"),
        )
        for label, candidate, diagnostic in refusals:
            error = client.call("apply_change_set", {
                **scope(staged), "idempotency_key": f"{name}-{label}",
                "operations": [{"op": "put_function", "id": name, "signature": candidate,
                                "canonical_body": row["canonicalBody"], "provided_contract": plain,
                                "arch": row["arch"], "os": row["os"]}],
            }, succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed") and diagnostic in error["message"], error
        current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert current["revision"] == staged["revision"] and not current["exports"], current
        print(f"syscalls.{name}: retained {stored['functionSignatureHash']}, adapter refused without an active builtin pin")


def check_file_syscall_prototypes(client):
    table = inspect(client, PINS["syscalls"][1])["tables"]
    workspace = create(client, "syscalls")
    entries = {}
    for name, impl in (
        ("fcntl", "c930fee5b24eff685fac413254799c9a87339c1d349b5158a92ec136194830ed"),
        ("close", "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd"),
    ):
        row = table["functions"][impl]
        interface, = (item for item in table["interfaces"].values() if item["name"] == f"syscalls.{name}")
        signature_hash = row["functionSignatureHash"]
        signature = table["function_signatures"][signature_hash]["functionSignatureContent"]
        contract = row["providedContractHash"]
        assert signature.endswith(" -> AbiResult") and contract == interface["publicContractHash"]
        active = signature.removesuffix("AbiResult") + "I64"
        workspace = apply(client, workspace, f"{name}-file-prototype", [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_interface", "id": name, "name": f"syscalls.{name}",
             "signature": active, "public_contract": local("plain")},
        ])
        assert workspace["identities"]["plain"] == contract
        graph = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "mode": "raw"})["tables"]
        pinned = graph["interfaces"][workspace["identities"][name]]
        assert graph["function_signatures"][pinned["functionSignatureHash"]]["functionSignatureContent"] == active
        assert pinned["functionSignatureHash"] != signature_hash and not graph["functions"]
        error = apply(client, workspace, f"{name}-file-body", [{
            "op": "put_function", "id": name, "signature": active,
            "canonical_body": row["canonicalBody"], "provided_contract": contract,
            "arch": "x86_64", "os": "linux",
        }], succeeds=False)
        entries[name] = {
            "historical_impl": impl, "historical_signature": signature_hash,
            "historical_interface": interface["interfaceHash"],
            "active_signature": pinned["functionSignatureHash"],
            "active_interface": pinned["interfaceHash"],
            "provided_contract": contract, "first_refusal": error["message"],
        }
    print(f"File adapter prototype identities (no active implementation): {entries}")


def observe_descriptor_evidence():
    read, write = os.pipe()
    try:
        for original, expected_access in ((read, os.O_RDONLY), (write, os.O_WRONLY)):
            duplicate = fcntl.fcntl(original, fcntl.F_DUPFD_CLOEXEC, 3)
            assert duplicate >= 3 and duplicate != original
            try:
                assert fcntl.fcntl(duplicate, fcntl.F_GETFD) & fcntl.FD_CLOEXEC
                flags = fcntl.fcntl(duplicate, fcntl.F_GETFL, 0)
                assert flags & os.O_ACCMODE == expected_access and not flags & os.O_PATH
            finally:
                os.close(duplicate)

            # Observe the released slot before opening any other descriptor.
            try:
                fcntl.fcntl(duplicate, fcntl.F_GETFL, 0)
            except OSError as error:
                assert error.errno == errno.EBADF
            else:
                raise AssertionError("released duplicate remains live")
            assert fcntl.fcntl(original, fcntl.F_GETFL, 0) & os.O_ACCMODE == expected_access
        os.write(write, b"X")
        assert os.read(read, 1) == b"X"
    finally:
        os.close(read)
        os.close(write)


def check_active_adapter_gate(client, *, provider_body, expected_boundary):
    workspace = create(client, "builtin")
    setup = public_function("builtin", "syscall", SIGNATURE, provider_body)
    target = {"arch": "x86_64", "os": "linux"}
    setup[0].update(target)
    setup[2].update(target)
    staged = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "exact-raw-provider",
        "operations": [{"op": "put_contract", "id": "plain", "rules": []}, *setup],
    })
    provider = publish(client, staged)
    workspace = create(client, "syscalls")
    version = provider["version_hash"]

    def apply(key, operations, *, succeeds=False, revision=workspace):
        return client.call("apply_change_set", {
            **scope(revision), "idempotency_key": key, "operations": operations,
        }, succeeds=succeeds)

    dependency = {"op": "put_import", "library": "builtin", "type": "native_package", "version": version}
    wrong = apply("wrong-provider-pin", [{**dependency, "version": "f" * 64}])
    assert wrong["code"] == "MissingDependency", wrong
    staged = apply("exact-provider", [
        dependency, {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_interface", "id": "syscall", "name": "builtin.syscall",
         "signature": SIGNATURE, "public_contract": local("plain")},
    ], succeeds=True)
    for name, number, buffer in (("read", 0, "WriteBuffer"), ("write", 1, "ReadBuffer")):
        signature = f"(handle: U32, data: {buffer}<size>, size: USize) -> I64"
        body = f"{{ builtin::syscall({number}, handle, data, size) }}"
        function = {
            "op": "put_function", "id": name, "signature": signature,
            "canonical_body": body, "provided_contract": staged["identities"]["plain"], **target,
        }
        for label, changes, diagnostic in (
            ("exact", {}, expected_boundary),
            ("wrong-count", {"signature": signature.replace("<size>", "<handle>")}, "exact ordered dependent signature"),
            ("swapped", {"canonical_body": body.replace("data, size", "size, data")}, "exact ordered dependent signature"),
            ("other-number", {"canonical_body": body.replace(str(number), "3")}, "single returning Linux read/write"),
            ("wrong-mode", {"canonical_body": body.replace(str(number), str(1 - number))}, "exact ordered dependent signature"),
            ("wrong-target", {"arch": "aarch64", "os": "macos"}, "requires Linux x86-64"),
        ):
            error = apply(f"{name}-{label}", [{**function, **changes}], revision=staged)
            assert error["code"] in ("InvalidArguments", "ValidationFailed") and diagnostic in error["message"], error
    current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    assert current["revision"] == staged["revision"] and not current["exports"], current
    print(f"Both named read/write bodies refused at: {expected_boundary}")


def observe(artifact):
    compiled = subprocess.run([artifact], capture_output=True, timeout=10)
    assert (compiled.returncode, compiled.stdout, compiled.stderr) == (0, b"Hello, world!\n", b""), compiled
    with open("/dev/full", "wb", buffering=0) as sink:
        try:
            os.write(sink.fileno(), b"x")
        except OSError as error:
            assert error.errno == errno.ENOSPC, error
        else:
            raise AssertionError("/dev/full accepted a byte")
        failed = subprocess.run([artifact], stdout=sink, stderr=subprocess.PIPE, timeout=10)
        assert (failed.returncode, failed.stderr) == (1, b""), failed


def exercise(binary):
    observe_descriptor_evidence()
    with TemporaryDirectory(prefix="llmlang-active-linux-io-") as temp:
        root = Path(temp)
        with session(binary, root / "unprovided") as client:
            refused = client.call("import_package", {"path": str(HELLO)}, succeeds=False)
            assert refused["code"] == "MissingDependency", refused
        with session(binary, root / "restored") as client:
            restore(client)
            graph = inspect(client, HELLO_SNAPSHOT)
            assert graph["manifest"]["dependencies"] == {"builtin": "0.4.32", "stdlib": "0.9.42"}, graph["manifest"]
            assert inspect(client, PINS["stdlib"][1])["manifest"]["dependencies"] == {
                "builtin": "0.4.32", "syscalls": "39", "darwin_io": "0.3.0",
            }
            built = client.call("build_package", {"snapshot_id": HELLO_SNAPSHOT, "target": TARGET})
            observe(built["artifact"])
            expect_authoring_boundary(client, HELLO_SNAPSHOT, ENTRY, "stdlib", "retained package requirements")
            expect_authoring_boundary(client, PINS["syscalls"][1], WRITE, "builtin",
                                      "unified scalar signatures require USize")
            historical = inspect(client, PINS["stdlib"][1])["tables"]
            stage_launcher_io(client, historical)
            check_launcher_io_proofs(client, historical)
            check_current_buffer_prototypes(client)
            check_file_syscall_prototypes(client)
        with session(binary, root / "active") as client:
            check_active_adapter_gate(client, provider_body=BODY,
                                      expected_boundary="syscall adapter requires an approved unified ADR-059 catalog")
        with session(binary, root / "substituted") as client:
            check_active_adapter_gate(client, provider_body="{ return 9; }",
                                      expected_boundary="not the exact registered builtin implementation")
        check_structural_result(binary, root / "structural-result")
    print("Shipped Linux hello-world wrote exact bytes and returned 1 on full stdout")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="unified-conformance server")
    args = parser.parse_args()
    exercise(args.server.resolve(strict=True))
