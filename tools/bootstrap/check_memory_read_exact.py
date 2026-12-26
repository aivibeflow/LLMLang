"""Ordinary source proofs for a synchronous, exclusive, in-memory read loop."""
import argparse
from pathlib import Path
import shutil
import subprocess

from active_size_closure import frames, io, size
from mcp_e2e import local
from unified_cycle_e2e import create, verify, publish
from unified_first_block_e2e import archived, stock_body, package_tables

ERROR = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7"
OUTCOME = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47"
TRANSFER = "352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd"
PREFIX = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907"


def declarations(client):
    ws = create(client, "stdlib")
    enums = [dict(op="put_enum", id=row["name"].split(".")[-1], name=row["name"],
                  copy_policy="copyable", variants=[{"payload": [], **v}
                    for v in row["canonicalDeclaration"]["enumeration"]["variants"]])
             for row in archived("constants") if row["constantHash"] in (ERROR, OUTCOME)]
    ws = io.apply(client, ws, "enums", enums)
    assert set(ws["identities"].values()) == {ERROR, OUTCOME}
    records = {"MemoryReader": [("remaining", "U64"), ("interrupt_at", "U64"), ("fail_at", "U64"),
                                ("byte", "U8"), ("other", "U8")],
               "TransferError": [("cause", {"constant_hash": ERROR}), ("transferred", "U64")]}
    ws = io.apply(client, ws, "records", [
        dict(op="put_structure", id=name, name="stdlib."+name, copy_policy="copyable", parents=[],
             fields=[dict(name=field, type=kind) for field, kind in fields])
        for name, fields in records.items()])
    pins = ws["identities"]
    print("records", pins)
    assert pins["TransferError"] == TRANSFER
    for name, pin in pins.items():
        ws = io.apply(client, ws, name, [
            dict(op="put_structure_layout", id="layout", structure=pin,
                 target_abi_profile={"abi": "linux-x86_64-sysv", "version": 1}, fields=[]),
            dict(op="put_structure_type", id="record_type", layout=local("layout"))])
    return ws, pins["MemoryReader"]


def operations(memory, looping, member="byte"):
    if looping:
        sig, source, _ = stock_body("f6b04326d0dd27a4d97620f5e6db2e840b4063a1eea3e97f685f10afb3a10496")
        name = "read_exact"
        contract = io.PLAIN
    else:
        sig, _, _ = stock_body("b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc")
        name = "read"
        contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate="read_writes_prefix(dst)")])
        source = f"""{{
            if slice::len(dst) == 0 {{ return Ok(Constant_{OUTCOME}::EmptyRequest); }}
            if file.remaining == 0u64 {{ return Ok(Constant_{OUTCOME}::Eof); }}
            if file.remaining == file.interrupt_at {{
                file.interrupt_at = 0u64;
                return Err(Constant_{ERROR}::Interrupted);
            }}
            if file.remaining == file.fail_at {{ return Err(Constant_{ERROR}::InvalidAccess); }}
            dst[0] = file.{member};
            file.remaining -= 1u64;
            Ok(Constant_{OUTCOME}::Bytes(1u64))
        }}"""
    def adapt(value):
        return value.replace(io.LINUX_FILE, memory).replace(io.TRANSFER_ERROR, TRANSFER).replace("Usize", "USize")
    fn, api, binding = io.linux_function("stdlib", name, adapt(sig), adapt(source))
    api["name"] = "stdlib.io." + name
    return [contract, fn, api, binding]


def author(client, member):
    ws, memory = declarations(client)
    for looping, mutations in [
            (False, [("Bytes(1u64)", "Bytes(2u64)"), ("dst[0]", "dst[1]"),
                     ("file.remaining -= 1u64", "retain(dst)"), ("file.interrupt_at = 0u64", "cancel()")]),
            (True, [("transferred as USize", "0 as USize"), ("+= count", "+= 2"),
                    ("continue", "return Ok(())"), ("UnexpectedEof", "Interrupted"),
                    ("cause , transferred", "cause , transferred: 0"), ("continue", "cancel()")])]:
        ops = operations(memory, looping, member)
        name = ops[1]["id"]
        source = ops[1]["canonical_body"]
        for i, (old, new) in enumerate(mutations):
            assert old in source
            wrong = [ops[0], dict(ops[1], canonical_body=source.replace(old, new)), *ops[2:]]
            error = io.apply(client, ws, name + str(i), wrong, succeeds=False)
            print(error)
            assert error["code"] == "ValidationFailed", error
        ws = io.apply(client, ws, name, ops)
        print(name, ws["identities"])
    return ws, memory


def stale(client, ws, memory, first):
    operations2 = operations(memory, False, "other")
    operations2[-1]["expected_implementation"] = first["reader"]
    error = io.apply(client, ws, "replace", operations2, succeeds=False)
    assert error == dict(code="ValidationFailed", message="stale read_exact reader"), error
    wrong = operations(memory, True)
    wrong[1]["signature"] = wrong[1]["signature"].replace(TRANSFER, memory)
    error = io.apply(client, ws, "nominal", wrong, succeeds=False)
    assert error["code"] == "ValidationFailed", error
    assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]


def check(client, ws):
    result = verify(client, ws)
    report = result["report"]["report"]
    checks = report["sequence_checks"]
    print(report["status"], [(r["kind"], r["status"], r["solver_check"]) for r in checks], result["cache_stats"])
    assert report["status"] == "VERIFIED" and all(r["status"] == "VERIFIED" for r in checks)
    loop, = [r for r in checks if r["kind"] == "read_exact_induction"]
    reader, = [r for r in checks if r["kind"] == "body_conformance" and r["contract_hash"] == PREFIX]
    assert loop["read_providers"] == [dict(implementation_hash=reader["implementation_hash"], rule_hash=reader["rule_hash"])]
    certificate = loop["arithmetic_certificate"]
    assert len(certificate["certificates"]) == 6
    for _, terms, goal in certificate["certificates"]:
        rows = [certificate["premises"][i] for i in terms]
        assert [sum(r["coefficients"][i] for r in rows) for i in range(3)] == goal["coefficients"]
        assert sum(r["upper"] for r in rows) <= goal["upper"]
    assert len(checks) == 4 and {r["kind"] for r in checks} == {
        "body_conformance", "public_refinement", "call_refinement", "read_exact_induction"}
    assert all(len(c["query_digest"]) == 64 for c in checks)
    return dict(reader_query=reader["query_digest"], loop_query=loop["query_digest"], plan=loop["plan"],
                loop=loop["implementation_hash"], reader=reader["implementation_hash"], edge=loop["obligation_hash"],
                certificate=loop["arithmetic_certificate"], cache=result["cache_stats"])


def observe(client, folder, checked, member):
    """Run the two actual stored texts against a closed-form stream oracle."""
    tables = package_tables(client, "stdlib")
    source = tables["functions"]
    reader = source[checked["reader"]]["canonicalBody"]
    loop = source[checked["loop"]]["canonicalBody"]
    # Only the closed syntax common to this LLMLang profile and Rust.
    # The host harness supplies the names and checks both direct-call pins.
    harness = r"""
#![allow(non_camel_case_types)]
type USize = usize;
type U64 = u64;
mod slice {pub fn len(x: &[u8]) -> usize { x.len() }}
#[derive(Debug,PartialEq)] enum Outcome {Bytes(u64), Eof, EmptyRequest}
#[derive(Debug,PartialEq)] enum Cause {InvalidAccess, Interrupted, UnexpectedEof}
#[derive(Debug,PartialEq)] struct Failure {cause:Cause,transferred:u64}
struct Input {remaining:u64,interrupt_at:u64,fail_at:u64,byte:u8,other:u8}
fn read(file:&mut Input,dst:&mut [u8])->Result<Outcome,Cause> READER_BODY
fn call(pin:&str,contract:&str,file:&mut Input,dst:&mut [u8])->Result<Outcome,Cause>{
    assert_eq!((pin,contract),("READER_PIN","CONTRACT_PIN"));
    read(file,dst)
}
fn exact(file:&mut Input,dst:&mut [u8])->Result<(),Failure> LOOP_BODY
fn main(){
    for n in 0..=6u64 {for remaining in 0..=6u64 {
        for interrupt_at in 0..=7u64 {for fail_at in 0..=7u64 {
            let mut f=Input{remaining,interrupt_at,fail_at,byte:17,other:239};
            let mut buf=[0xa5;8];
            let expected=if fail_at>0 && fail_at<=remaining {remaining-fail_at} else {remaining};
            let count=expected.min(n);
            let result=exact(&mut f,&mut buf[1..1+n as usize]);
            let cause=if count==remaining {Cause::UnexpectedEof} else {Cause::InvalidAccess};
            assert_eq!(result,if count==n {Ok(())} else {Err(Failure{cause,transferred:count})});
            assert_eq!(f.remaining,remaining-count);
            let hit=interrupt_at>0 && interrupt_at<=remaining && remaining-interrupt_at<n && remaining-interrupt_at<=expected;
            assert_eq!(f.interrupt_at,if hit {0} else {interrupt_at});
            let mut oracle=[0xa5;8];
            oracle[1..1+count as usize].fill(f.MEMBER);
            assert_eq!(buf,oracle);
        }}
    }}
}
"""
    for old, new in [("READER_BODY", reader), ("LOOP_BODY", loop), ("READER_PIN", checked["reader"]),
                     ("CONTRACT_PIN", PREFIX), ("MEMBER", member), ("Constant_"+ERROR, "Cause"),
                     ("Constant_"+OUTCOME, "Outcome"), ("Record_"+TRANSFER, "Failure")]:
        assert old in harness
        harness = harness.replace(old, new)
    path = folder / "oracle.rs"
    path.write_text(harness)
    binary = folder / "oracle"
    subprocess.run(["rustc", "--edition=2021", path, "-o", binary], check=True, timeout=60)
    subprocess.run([binary], check=True, timeout=10)
    return {"cases": 7*7*8*8, "source": size.digest(path)}


def linux_control(server, root, catalog):
    """Reopen the prior 44-row publication and preserve its exact Linux selection."""
    import active_size_closure as active
    from check_linux_stdlib_closure import refuse_read_exact
    pubs = size.read(catalog / "replay.json")["publications"]
    graph = {name: dict(pubs[name], package_name=name, package_path=catalog / "packages" / name / "@unified")
             for name in ("builtin", "syscalls", "stdlib")}
    with frames.graph_session(server, root / "linux", "file") as client:
        active.linux.roster.restore(client, graph)
        ws = client.call("open_workspace", dict(package_name="stdlib"))
        refusal = refuse_read_exact(client, ws)
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
        item = graph["stdlib"]
        built = io.build(client, item, False)
        row = active.catalog.check_rows(client, item, built)
        before = size.read(Path(__file__).resolve().parents[2] / "draft/reports/implementation-080-stdlib.json")
        for key in ("selected", "implementations", "imports"):
            assert row[key] == before[key]
        assert row["version_hash"] == before["version"]
        assert active.catalog.fingerprint(row["build_inputs"]) == before["build_inputs"]
        return dict(version=row["version_hash"], selected=len(row["selected"]), refusal=refusal,
                    build_inputs=before["build_inputs"], status=built["verification_status"])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--linux-catalog", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    root = args.work.resolve()
    root.mkdir()
    server = args.server.resolve()
    with frames.graph_session(server, root / "author", "file") as client:
        ws, memory = author(client, "byte")
        initial = check(client, ws)
        stale(client, ws, memory, initial)
        warm = check(client, ws)
        pub = publish(client, ws)
        archive = io.clean_git_package(root / "snapshot", pub)
    assert initial["cache"]["direct_z3_checks_started"] == 2
    assert warm["cache"]["direct_z3_checks_started"] == 0
    assert warm["cache"]["verdicts"] == {"hits": 2, "misses": 0}
    result = dict(server=size.digest(server), memory=memory, version=pub["version_hash"],
                  initial=initial, warm=warm["cache"])
    for store in ("file", "sqlite"):
        with frames.graph_session(server, root / store, store) as client:
            imported = client.call("import_package", {"path": str(archive)})
            assert imported["version_hash"] == pub["version_hash"]
            ws = client.call("open_workspace", {"package_name": "stdlib"})
            cold = check(client, ws)
            assert cold["cache"]["direct_z3_checks_started"] == 2
            for key in ("reader", "loop", "edge", "certificate", "reader_query", "loop_query", "plan"):
                assert cold[key] == warm[key] == initial[key]
            result[store] = cold["cache"]
            error = client.call("build_package", dict(package_name="stdlib", target="linux-x86_64",
                optimize=False, expected_version_hash=pub["version_hash"], expected_imports={}), succeeds=False)
            assert error == dict(code="ValidationFailed", message="memory stream has only source verification, no native lowering"), error
            result["build"] = error
    # Reuse the actual cache in both an unchanged control and a second publication.
    for member in ("byte", "other"):
        directory = root / member
        shutil.copytree(root / "author/proof-cache", directory / "proof-cache")
        with frames.graph_session(server, directory, "file") as client:
            ws, _ = author(client, member)
            changed = check(client, ws)
            different = member == "other"
            for key in ("reader", "loop", "edge"):
                assert (initial[key] != changed[key]) == different
            assert changed["cache"]["direct_z3_checks_started"] == (2 if different else 0)
            pub2 = publish(client, ws)
            assert (pub2["version_hash"] != pub["version_hash"]) == different
            result[member] = dict(version=pub2["version_hash"], **changed)
            result[member]["observation"] = observe(client, directory, changed, member)
            if different:
                swapped = root / "swapped"
                shutil.copytree(archive, swapped)
                for suffix in ("dump", "index.pb"):
                    file = "verification_obligations." + suffix
                    shutil.copyfile(Path(pub2["package_path"]) / file, swapped / file)
    with frames.graph_session(server, root / "invalid", "sqlite") as client:
        error = client.call("import_package", {"path": str(swapped)}, succeeds=False)
        print("stale archive", error)
        assert error == dict(code="ValidationFailed", message="memory read_exact missing exact local reader or call"), error
        result["stale"] = error
    # Even a proof receipt with the right key must have an intact digest.
    directory = root / "corrupt"
    cache = directory / "proof-cache"
    shutil.copytree(root / "author/proof-cache", cache)
    for path in cache.iterdir():
        payload = path.read_bytes()
        assert b"VERIFIED" in payload
        path.write_bytes(payload.replace(b"VERIFIED", b"REJECTED"))
    with frames.graph_session(server, directory, "file") as client:
        ws, _ = author(client, "byte")
        result["corrupt"] = check(client, ws)["cache"]
        assert result["corrupt"]["direct_z3_checks_started"] == 2
    if args.linux_catalog:
        result["linux"] = linux_control(server, root, args.linux_catalog.resolve())
    size.save(root / "results.json", result)


if __name__ == "__main__":
    main()
