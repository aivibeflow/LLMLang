"""Ordinary portable nonescaping literal conversion, separate from File acquisition."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys

import current_linux_examples as group
from check_linux_loans import check_digest
from active_linux_open_acquisition_e2e import compile_rust
from unified_cycle_e2e import verify, publish
from unified_scalar_predicates_e2e import counterexample
from unified_size_spelling_e2e import body

io = group.io
NAME = "pathview"
CASES = {
    "pilot": (r"input\0", b"input\0", True),
    "other": (r"other\0", b"other\0", True),
    "nul": (r"\0", b"\0", True),
    "binary": (r"\xff\0", b"\xff\0", True),
    "empty": ("", b"", False),
    "short": ("input", b"input", False),
    "inner": (r"in\0ut\0", b"in\0ut\0", False),
    "extra": (r"input\0\0", b"input\0\0", False),
    "trailing": (r"input\0x", b"input\0x", False),
}


def source(token):
    return '{ match slice::as_c_str(b"' + token + '") { Some(_) => true, None => false, } }'


def operations():
    ops = [dict(io.PLAIN, id=str(expected).lower() + "_case",
                rules=[dict(kind="ensures", predicate=f"result == {expected}")]) for expected in (True, False)]
    for role, (token, _, expected) in CASES.items():
        fn, api, binding = io.public_function(NAME, role, "() -> Bool", source(token))
        fn["provided_contract"] = api["public_contract"] = io.local(str(expected).lower() + "_case")
        ops.extend((fn, api, binding))
    return ops


def controls(c):
    ws = io.create(c, "denied")
    literal = source(CASES["pilot"][0])
    changes = io.public_function("denied", "accept", "() -> Bool", literal)
    faults = {
        "abi": ('b"input\\0"', '&[0u16]'),
        "suffix": ('b"input\\0"', 'b"input\\0"u8'),
        "dynamic": ('b"input\\0"', 'opaque()'),
        "bounds": ('b"input\\0"', '&b"input\\0"[..7]'),
        "escape": ("Some(_) => true", "Some(s) => retain(s)"),
        "alias": ("match", "alias(&mut owner); match"),
        "cleanup": ("match", "syscalls::close(0u32); match"),
        "descriptor": ("true", "syscalls::read(0u32, dst, 1)"),
        "callback": ("true", "callback()"),
        "wrong_intrinsic": ("slice::", "other::"),
        "swapped": ("true", "false"),
    }
    for key, (before, after) in faults.items():
        assert before in literal
        fn = dict(changes[0], canonical_body=literal.replace(before, after))
        refused = io.apply(c, ws, key, [io.PLAIN, fn], succeeds=False)
        assert refused["code"] in ("InvalidArguments", "ValidationFailed"), refused
    changes[0]["canonical_body"] = source(CASES["inner"][0])
    invalid = io.apply(c, ws, "invalid-promise", [dict(io.PLAIN, rules=[dict(kind="ensures", predicate="result")]),
                                                  *changes])
    witness = counterexample(c, invalid, "body-postcondition")
    return dict(refused=sorted(faults), counterexample=witness["status"])


def proof(c, ws, pins):
    report = verify(c, ws)["report"]["report"]
    assert report["status"] == "VERIFIED" and not report["calls"]
    assert len(report["checks"]) == len(CASES)
    checked = {}
    for check in report["checks"]:
        identity = report["identities"][check["function"]]
        assert all(check["domains"][k]["status"] == "inhabited" for k in ("provided", "public"))
        assert check["body"] == check["refinement"] == "verified"
        assert identity["provided_contract_hash"] == identity["required_or_public_contract_hash"]
        checked[identity["implementation_hash"]] = identity["provided_contract_hash"]
    assert set(checked) == set(pins.values())
    return dict(source=report["boogie_source_sha256"], status=report["status"], checked=checked)


def obligations(tables, checked):
    # Reconcile with the fresh proof. The stored statuses alone give no credit.
    records = tables["verification_obligations"]
    expected = {(pin, kind) for pin in checked for kind in ("body_conformance", "public_refinement")}
    assert len(records) == len(expected)
    for key, row in records.items():
        caller, kind = row["callerImplHash"], row["kind"]
        expected.remove((caller, kind))
        fields = dict(caller_impl_hash=caller, kind=kind, verification_context_hash=row["verificationContextHash"])
        if kind == "public_refinement":
            assert row["publicContractHash"] == checked[caller]
            fields["public_contract_hash"] = checked[caller]
        assert row["obligationHash"] == key
        check_digest("llmlang-verification-obligation/v1", dict(fields, query_hash=key))
    runs = tables["verification_runs"]
    assert {r["obligationHash"] for r in runs.values()} == set(records)
    assert all(r["runId"] == key and r["status"] == "VERIFIED" for key, r in runs.items())
    return dict(obligations=records, run_count=len(runs))


def observe(c, pub, tables, work, pins, level):
    built = io.build(c, pub, bool(level))
    assert built["verification_status"] == "unchecked"
    inputs = built["build_inputs"]
    group.check_source_identities(tables, inputs, group.archived_function_rows(pub["package_path"]))
    if not level:
        stale = deepcopy(inputs)
        target, = [b for b in stale["bindings"] if b["impl_hash"] == pins["pilot"]]
        target["impl_hash"] = pins["other"]
        group.search.active.catalog.refuse(c, pub, expected_build_inputs=stale)
    calls = []
    for role, (_, _, expected) in CASES.items():
        symbol = built["exports"][NAME + "." + role]
        assert symbol == "llmlang_source_" + pins[role]
        calls.append(f"assert_eq!(llmlang_native::{symbol}().unwrap(), {str(expected).lower()});")
    driver = work / f"driver{level}.rs"
    driver.write_text("""
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
static EVENTS: AtomicUsize = AtomicUsize::new(0);
struct Observer;
#[global_allocator]
static ALLOCATOR: Observer = Observer;
unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        EVENTS.fetch_add(1, SeqCst);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        EVENTS.fetch_add(1, SeqCst);
        System.dealloc(ptr, layout)
    }
}
fn main() {
    let before = EVENTS.load(SeqCst);
""" + "\n".join(calls) + """
    assert_eq!(before, EVENTS.load(SeqCst));
}
""")
    exe = work / f"driver{level}"
    compile_rust(work, level, driver, exe, "--extern", "llmlang_native=" + built["artifact"])
    subprocess.run([exe], check=True, timeout=10)
    return dict(status="unchecked", cases=len(calls), allocator_events=0)


def run(server, base, store):
    work = base / store
    with group.session(server, work, store, request_timeout=300) as c:
        negative = controls(c)
        edited = io.apply(c, io.create(c, NAME), "literal", operations())
        pins = {name: edited["identities"][name] for name in CASES}
        assert len(set(pins.values())) == len(CASES)
        checked = proof(c, edited, pins)
        pub = publish(c, edited)
        assert not pub["imports"]
        published = group.package_tables(c, NAME)
        receipts = obligations(published, checked["checked"])
        clean = io.clean_git_package(work / "clean", pub)
    with group.session(server, base / (store + "-clean"), store, request_timeout=300) as c:
        restored = c.call("import_package", {"path": str(clean)})
        assert restored["version_hash"] == pub["version_hash"]
        reopened = c.call("open_workspace", {"package_name": NAME})
        assert proof(c, reopened, pins) == checked
        tables = group.package_tables(c, NAME)
        for table in ("verification_runs", "verification_obligations", "functions", "bindings"):
            assert tables[table] == published[table], table
        for name, (_, raw, _) in CASES.items():
            row = tables["functions"][pins[name]]
            assert row["arch"] == row["os"] == ""
            assert row["semanticBody"] == body([], "bool", dict(kind="literal_c_str_match",
                                                               bytes=list(raw), length=len(raw)))
        fn = operations()[2]
        fn["provided_contract"] = checked["checked"][pins["pilot"]]
        fn["canonical_body"] = source(r"in\x70ut\0").replace("match ", "match   ")
        again = io.apply(c, reopened, "equivalent", [fn])
        assert again["identities"]["pilot"] == pins["pilot"]
        native = {str(level): observe(c, dict(pub, package_path=clean), tables, work, pins, level)
                  for level in (0, 3)}
        print(store, pub["version_hash"], checked["status"], flush=True)
        return dict(version=pub["version_hash"], rows=tables["functions"], pins=pins,
                    proof=checked, receipts=receipts, controls=negative, native=native)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    server, base = Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve()
    base.mkdir(parents=True)
    with ThreadPoolExecutor(2) as pool:
        file, sqlite = pool.map(lambda store: run(server, base, store), ("file", "sqlite"))
    assert file == sqlite
    (base / "literal.json").write_text(json.dumps(file, sort_keys=True, indent=2) + "\n")
