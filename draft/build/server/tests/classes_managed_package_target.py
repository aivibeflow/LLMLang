"""Author and run one package with ordered cleanup and both managed proof paths."""

from pathlib import Path
import shutil
import subprocess

from associated_operations_target import EDITION, PLAIN, borrow, function, package_bytes, publish_as, version
from c_import_target import binding, declaration, file_digest, make_archive
from mcp_e2e import apply_request, local, published_verification_runs, scope, server
from region_package_read_target import managed_argument
from state_mutation_target import binary
import run_timing


PACKAGE = "classes_managed_package"
ROLES = {"source": "left", "destination": "right", "journal": "journal"}


def record(key, name, fields, *, parents=(), cleanup=False):
    qualified = f"{PACKAGE}.{name}"
    declaration = {
        "op": "put_structure", "id": key, "name": qualified,
        "fields": [{"name": name, "type": kind} for name, kind in fields],
        "parents": [{"name": name, "struct_impl_hash": local(pin)} for name, pin in parents],
        "copy_policy": "forbidden" if cleanup else "copyable",
    }
    if cleanup:
        declaration["cleanup"] = "dispose"
    return [declaration, {"op": "bind_structure", "name": qualified,
                          "structure": local(key), "expected_structure": None}]


def domain(mode):
    def field(role, name):
        return {"op": "field", "role": role, "state": "current", "path": [name]}

    source, destination = (field(role, "balance") for role in ("source", "destination"))
    return {"op": "put_state_contract", "id": mode, "kind": "domain",
            "state_signature": {"compatibility": mode, "roles": [
                {"name": role, "shape": {"struct_impl_hash": local(
                    "journal" if role == "journal" else "account",
                )}} for role in ROLES
            ]}, "rules": [{
                "kind": "invariant", "check_boundary": "transaction_commit",
                "predicate": binary("and",
                    binary("eq", binary("add", source, destination), {"op": "int", "value": 13}),
                    binary("ge", field("journal", "entries"), {"op": "int", "value": 0})),
            }]}


def admit(ids, mode):
    return f"""region_admit("{ids[mode]}", "{ids['record']}", record::{PACKAGE}::Ledger {{
        left: record::{PACKAGE}::Account {{ balance: 9i64 }},
        right: record::{PACKAGE}::Account {{ balance: 4i64 }},
        journal: record::{PACKAGE}::Journal {{ entries: 0i64 }},
    }}, [("source", "left"), ("destination", "right"), ("journal", "journal")])"""


def static_transfer(ids, credit):
    return f"""{{
        match {admit(ids, 'static')} {{
            Some(mut region) => region_update(&mut region, 0i64, |draft, request| {{
                draft.left.balance = 6i64;
                draft.right.balance = {credit}i64;
                draft.journal.entries = 1i64;
                true
            }}),
            None => false,
        }}
    }}"""


def check_classes_managed_package(executable, root):
    archive = make_archive(root, "classes_lifecycle_trace", """
static int trace;

int remember(int event) {
    trace = trace >= 0 && trace < 100000000 ? trace * 10 + event : -1;
    return event;
}

int take_trace(int unused) {
    (void)unused;
    int events = trace;
    trace = 0;
    return events;
}
""")
    with server(executable, root / "classes-package-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        workspace_id = workspace["workspace_id"]

        def edit(base, label, operations):
            return client.call("apply_change_set", apply_request(workspace_id, base["revision"], label, operations))

        declared = edit(workspace, "declarations", [
            version("1"), PLAIN,
            *record("part", "Part", [("marker", "I32")], cleanup=True),
            *record("owner", "Owner", [("tail", "I32")],
                    parents=(("z_first", "part"), ("a_second", "part")), cleanup=True),
            *record("account", "Account", [("balance", "I64")]),
            *record("journal", "Journal", [("entries", "I64")]),
            *record("record", "Ledger", [(name, {"struct_impl_hash": local(pin)})
                     for name, pin in (("left", "account"), ("right", "account"), ("journal", "journal"))]),
            domain("static"), domain("runtime"),
            declaration("remember", "remember", archive), *binding("remember", target=True),
            declaration("take_trace", "take_trace", archive), *binding("take_trace", target=True),
            function("dispose_part", f"safe (self: {borrow(f'Structure<{PACKAGE}.Part>', 'exclusive')}) -> Unit",
                     f"{{ let ignored = {PACKAGE}::remember(self.marker + 4i32); }}"),
            *publish_as("dispose_part", f"{PACKAGE}.Part.dispose"),
            function("dispose_owner", f"safe (self: {borrow(f'Structure<{PACKAGE}.Owner>', 'exclusive')}) -> Unit",
                     f"{{ let ignored = {PACKAGE}::remember(self.tail + 4i32); }}"),
            *publish_as("dispose_owner", f"{PACKAGE}.Owner.dispose"),
        ])
        ids = declared["identities"]
        handle = managed_argument({**ids, "domain": ids["runtime"]}, "shared", ROLES)
        readers = edit(declared, "pinned-providers", [
            function("read_source", f"(handle: {handle}) -> I64",
                     "{ region_read(handle, |view| view.left.balance) }", ids["plain"]),
            *publish_as("read_source", contract=ids["plain"]),
            function("prove_transfer", "() -> Bool", static_transfer(ids, 7), ids["plain"]),
            *publish_as("prove_transfer", contract=ids["plain"]),
        ])
        ids = {**ids, **readers["identities"]}

        def call(name, args=""):
            suffix = f", {args}" if args else ""
            return f'call("{ids[name]}", "{ids["plain"]}"{suffix})'

        transfer = edit(readers, "runtime-transfer", [
            function("transfer", "() -> I32", f"""{{
                match {admit(ids, 'runtime')} {{
                    Some(mut region) => {{
                        if {call('read_source', '&region')} != 9i64 {{ return 1i32; }}
                        if !region_update(&mut region, 0i64, |draft, request| {{
                            draft.left.balance = 6i64;
                            draft.right.balance = 7i64;
                            draft.journal.entries = 1i64;
                            true
                        }}) {{ return 2i32; }}
                        if {call('read_source', '&region')} != 6i64 {{ return 3i32; }}
                        if region_update(&mut region, 0i64, |draft, request| {{
                            draft.left.balance = 5i64;
                            draft.right.balance = 9i64;
                            draft.journal.entries = 2i64;
                            true
                        }}) {{ return 4i32; }}
                        let values = region_read(&region, |view| (
                            view.left.balance, view.right.balance, view.journal.entries,
                        ));
                        if {call('read_source', '&region')} == 6i64
                            && values.0 == 6i64 && values.1 == 7i64 && values.2 == 1i64 {{
                            0i32
                        }} else {{ 5i32 }}
                    }}
                    None => 6i32,
                }}
            }}""", ids["plain"]),
            *publish_as("transfer", contract=ids["plain"]),
        ])
        ids.update(transfer["identities"])
        # Partial cleanup unwinds the initialized prefix. Complete legacy
        # cleanup runs the owner hook and then the parents in declaration order.
        authored = edit(transfer, "entry", [
            function("exercise", "(stop: I32) -> I32", f"""{{
                let owner = record::{PACKAGE}::Owner {{
                    tail: {{
                        if stop == 3i32 {{ return 12i32; }}
                        {PACKAGE}::remember(3i32)
                    }},
                    a_second: record::{PACKAGE}::Part {{ marker: {{
                        if stop == 2i32 {{ return 11i32; }}
                        {PACKAGE}::remember(2i32)
                    }} }},
                    z_first: record::{PACKAGE}::Part {{ marker: {PACKAGE}::remember(1i32) }},
                }};
                if owner.z_first.marker != 1i32 || owner.a_second.marker != 2i32 {{ return 7i32; }}
                {call('transfer')}
            }}""", ids["plain"]),
            *publish_as("exercise", contract=ids["plain"]),
            function("main", "() -> ExitStatus", f"""{{
                if {PACKAGE}::exercise(2i32) != 11i32 || {PACKAGE}::take_trace(0i32) != 15i32 {{ return 8; }}
                if {PACKAGE}::exercise(3i32) != 12i32 || {PACKAGE}::take_trace(0i32) != 1265i32 {{ return 9; }}
                let status = {PACKAGE}::exercise(0i32);
                if status != 0i32 {{ return 20i32 + status; }}
                if {PACKAGE}::take_trace(0i32) != 123756i32 {{ return 10; }}
                if {call('prove_transfer')} {{ 0 }} else {{ 11 }}
            }}""", ids["plain"]),
            *publish_as("main", contract=ids["plain"]),
        ])
        checked = client.call("verify_workspace", scope(authored))
        assert checked["report"]["ok"], checked
        proof = checked["report"]["report"]["managed_region_checks"]
        assert {row["phase"] for row in proof} == {"admission", "publication"}, proof
        assert all(row["status"] == "VERIFIED" and row["implementation_hash"] == ids["prove_transfer"]
                   and row["contract_hash"] == ids["static"] and row["struct_impl_hash"] == ids["record"]
                   and row["role_mapping"] == ROLES for row in proof), proof
        published = client.call("commit_workspace", scope(authored))
        receipts = [run for run, obligation in published_verification_runs(published["package_path"])
                    if obligation["kind"] == "structure_contract_check"
                    and obligation["callerImplHash"] == ids["prove_transfer"]]
        assert len({row["obligationHash"] for row in receipts}) == len(proof), receipts
        assert all(row["status"] == "VERIFIED" for row in receipts), receipts
        original = package_bytes(published)

        candidate = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
        failed = client.call("apply_change_set", apply_request(
            candidate["workspace_id"], candidate["revision"], "invalid-static-credit", [
                version("2", "1"),
                function("bad_credit", "() -> Bool", static_transfer(ids, 8), ids["plain"]),
                *publish_as("bad_credit", contract=ids["plain"]),
            ],
        ))
        rejected = client.call("verify_workspace", scope(failed))
        assert not rejected["report"]["ok"], rejected
        failure, = rejected["failures"]
        assert failure["kind"] == "managed-publication-rejected", failure
        evidence = failure["evidence"]
        assert evidence["phase"] == "publication" and evidence["contract_hash"] == ids["static"], evidence
        assert evidence["implementation_hash"] == failed["identities"]["bad_credit"], evidence
        assert evidence["before"] == {"left.balance": 9, "right.balance": 4, "journal.entries": 0}, evidence
        assert evidence["after"] == {"left.balance": 6, "right.balance": 8, "journal.entries": 1}, evidence
        view = {"workspace_id": candidate["workspace_id"]}
        before = client.call("inspect_workspace", view)
        refused = client.call("commit_workspace", scope(failed), succeeds=False)
        assert refused["code"] == "VerificationFailed" and refused["verification"]["failures"] == [failure], refused
        assert client.call("inspect_workspace", view) == before
        assert not (Path(published["package_path"]).parent / "2").exists()

    binary = root / "classes-package-dump"
    binary.mkdir()
    for source in Path(published["package_path"]).iterdir():
        if source.name in {"manifest.json", "package.json"} or source.name.endswith((".dump", ".index.json")):
            shutil.copyfile(source, binary / source.name)
    with server(executable, root / "classes-package-builder") as builder:
        imported = builder.call("import_package", {"path": str(binary)})
        assert imported["snapshot_id"] == published["snapshot_id"], imported
        workspace = builder.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        replay = builder.call("verify_workspace", scope(workspace))
        assert replay["report"]["ok"] and replay["report"]["report"]["managed_region_checks"] == proof, replay
        dump = {path.name: path.read_bytes() for path in binary.iterdir()}
        for level in (0, 3):
            with run_timing.step("scenario", f"classes managed package O{level}"):
                built = builder.call("build_package", {
                    "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
                    "native_archives": {file_digest(archive): str(archive)},
                })
                subprocess.run([built["artifact"]], check=True, timeout=10)
        assert {path.name: path.read_bytes() for path in binary.iterdir()} == dump
    assert package_bytes(published) == original
