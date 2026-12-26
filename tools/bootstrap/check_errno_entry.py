"""Reconcile maintained labeled C exports with all three independent unified libc selections."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

from check_errno_tls import BASE, GROUP, SONAME, TARGET, VERSIONS, frames, io, package_tables, preparation, verify
from check_linux_descriptors import workspace

ROOT = io.ROOT / "draft/packages"
PACKAGES = ("builtin", "syscalls", "darwin_io", "stdlib", "libc")
SNAPSHOT = "4c0d06fdcc0202f36fe117f26aef2ebdf42a855deb9e7809123eccb73203acab"
DIRECT = set("close dup dup3 ftruncate lseek openat read truncate write".split())
SET = set("fchmod fsync pipe2 pread pwrite".split())
ACCESS = {"errno_location", "errno_get", "errno_set"}
PLAIN = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"


def restore(c, work, sources):
    result = {}
    for name, src in sources.items():
        checkout = io.clean_git_package(work/name, dict(package_name=name, package_path=src))
        result[name] = c.call("import_package", dict(path=str(checkout)))
    return result


def inventory(t, labeled):
    selected = {}
    for b in t["bindings"].values():
        api = t["interfaces"][b["interfaceHash"]]
        role = api["name"].removeprefix("libc.")
        fn = t["functions"][b["implHash"]]
        assert role not in selected and (b["arch"], b["os"]) == ("x86_64", "linux")
        assert b["versionHash"] in t["versions"]
        assert api["publicContractHash"] == fn["providedContractHash"]
        selected[role] = dict(impl=b["implHash"], interface=b["interfaceHash"],
                              signature=fn["functionSignatureHash"], contract=api["publicContractHash"])
    if labeled:
        for e in t["exports"].values():
            role = t["interfaces"][e["interfaceHash"]]["name"]
            assert e["versionHash"] in t["versions"]
            assert e["declaration"]["symbol"] == "llmlang_c_"+role
            selected[role]["symbol"] = e["declaration"]["symbol"]
    return selected


def labeled(c, work):
    pubs = restore(c, work, {n:ROOT/n for n in PACKAGES})
    assert pubs["libc"]["version"] == "57" and pubs["libc"]["snapshot_id"] == SNAPSHOT
    pin = dict(snapshot_id=SNAPSHOT)
    t = c.call("inspect_spg", dict(pin, mode="raw"))["tables"]
    selected = inventory(t, True)
    assert len(t["functions"]) == 23 and len(t["exports"]) == 17
    assert set(selected) == DIRECT | SET | ACCESS | {"errno_message", "pthread_create", "pthread_join"}
    assert {k for k,v in selected.items() if "symbol" in v} == DIRECT | SET | {
        "errno_location", "pthread_create", "pthread_join"}
    ws = c.call("open_workspace", pin)
    report = verify(c, ws)["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED"
    checks = report["pointer_origin_checks"]
    assert Counter(x["kind"] for x in checks) == {
        "call_refinement":16, "body_conformance":3, "public_refinement":3}
    slots = {x["primitive"]:x for x in report["primitive_boundaries"] if x["primitive"].endswith("_errno_slot")}
    assert len(slots) == 2 and all(x["status"] == "ASSUMED" for x in slots.values())
    assumptions = [slots["builtin__libc_"+k+"_errno_slot"]["primitive_contract_hash"] for k in ("task","thread")]
    assert all(x["status"] == "VERIFIED" and x["primitive_assumptions"] == assumptions for x in checks)
    for role in ACCESS:
        assert {x["kind"] for x in checks if x["implementation_hash"] == selected[role]["impl"]
                and x["contract_hash"] == selected[role]["contract"]} >= {"body_conformance", "public_refinement"}
    for role, row in selected.items():
        if role in SET | DIRECT:
            assert row["contract"] == PLAIN
        edges = [e for e in t["verification_obligations"].values() if e.get("callerImplHash") == row["impl"]
                 and e.get("calleeImplHash") in {selected[n]["impl"] for n in ACCESS}]
        if role not in SET | DIRECT | {"errno_get", "errno_set"}:
            assert not edges
            continue
        target = "errno_set" if role in SET else "errno_location"
        edge, = edges
        assert edge["calleeImplHash"] == selected[target]["impl"]
        assert edge["callerRequiredContractHash"] == selected[target]["contract"]
        match, = [x for x in checks if x.get("caller_impl_hash") == row["impl"]]
        assert match["implementation_hash"] == edge["calleeImplHash"]
        assert match["contract_hash"] == edge["callerRequiredContractHash"]
        row.update(callee=target, context=edge["verificationContextHash"])
    # No valid operation authorizes attaching effects to a C declaration.
    for role, row in selected.items():
        if "symbol" not in row:
            continue
        declaration = dict(abi="linux-x86_64-sysv", symbol=row["symbol"])
        for idx, extra in enumerate([dict(allocation_free=True), dict(nonblocking=True),
                                     dict(signature=dict(parameters=[],result="int"))]):
            op = dict(op="put_export", interface=row["interface"], declaration=declaration | extra)
            err = io.apply(c, ws, f"{role}-bad-{idx}", [op], succeeds=False)
            assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
            if idx < 2:
                assert next(iter(extra)) in err["message"], err
    assert c.call("inspect_workspace",dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    for extra in [dict(snapshot_id="0"*64), dict(runtime_profile="independent"),
                  dict(expected_build_inputs={}), dict(nonblocking=True), dict(allocation_free=True)]:
        c.call("build_package", pin | TARGET | extra, succeeds=False)
    builds = []
    for opt in (False, True):
        b = c.call("build_package", dict(pin, **TARGET, optimize=opt))
        assert b["snapshot_id"] == SNAPSHOT and b["verification_status"] == "unchecked"
        assert b["exports"] == {"libc."+k:v["symbol"] for k,v in selected.items() if "symbol" in v}
        assert b["runtime_provider"]["soname"] == SONAME
        for file, tag in [(b["artifact"],"NEEDED"),(b["runtime_provider"]["artifact"],"SONAME")]:
            entries = subprocess.check_output(["readelf","-d",file],text=True).splitlines()
            entry, = [line for line in entries if "libllmlang_context_" in line]
            assert tag in entry and "["+SONAME+"]" in entry
        builds.append(b)
    header = Path(builds[0]["header"]).read_bytes()
    assert header == Path(builds[1]["header"]).read_bytes()
    assert b"#define LLMLANG_ERRNO (*llmlang_c_errno_location())" in header
    (work/"observer.h").write_bytes(header)
    for level,b in zip(("O0","O3"),builds):
        exe = work/level
        subprocess.run(["cc","-"+level,"-Wall","-Wextra","-Werror","-I",work,
                        Path(__file__).with_name("errno_labeled_witness.c"), b["artifact"],"-o",exe],check=True)
        subprocess.run([exe], check=True, timeout=15)
    preparation(work, builds)
    return dict(snapshots={k:p["snapshot_id"] for k,p in pubs.items()}, version=next(iter(t["versions"])),
                selected=selected, assumptions=assumptions, soname=SONAME, header=sha256(header).hexdigest())


def run(server, work, store):
    with frames.graph_session(server, work/"label", store) as c:
        result = {"57": labeled(c, work/"current")}
    for name, directory, pins, count in [
        ("core", BASE.parent/"linux-core", dict(builtin=BASE,syscalls=BASE), 5),
        ("descriptors", GROUP, dict(builtin=BASE,syscalls=GROUP), 10),
        ("examples", BASE.parent/"linux-syscall-examples", {}, 0),
    ]:
        with frames.graph_session(server, work/name, store) as c:
            pubs = restore(c, work/(name+"-git"), {n:d/n for n,d in (pins | {"libc":directory}).items()})
            pub = pubs["libc"]
            t = package_tables(c,"libc")
            rows = inventory(t,False)
            assert not t["exports"] and len(rows) == count+1 and "errno_message" in rows
            assert len(t["functions"]) == count+1+(3 if pins else 0)
            report = verify(c,workspace(c,"libc"))["report"]["report"]
            if count:
                assert report["status"] == "PARTIALLY_VERIFIED"
                for role in rows.keys()-{"errno_message"}:
                    for field,status in (("pointer_origin_checks","VERIFIED"),("syscall_checks","PROVED_UNDER_ASSUMPTION")):
                        pair = [x for x in report[field] if x["implementation_hash"] == rows[role]["impl"]]
                        assert sorted(x["kind"] for x in pair) == ["body_conformance","public_refinement"]
                        assert all(x["status"] == status and x["contract_hash"] == rows[role]["contract"] for x in pair)
            assert io.build(c,pub,False)["verification_status"] == "unchecked"
            err = c.call("build_package",dict(TARGET,package_name="libc"),succeeds=False)
            assert "no selected C exports" in err["message"], err
            result[name] = dict(version=pub["version_hash"],imports=pub["imports"],selected=rows)
            print(store, name, len(rows), flush=True)
    assert result["descriptors"]["version"] == VERSIONS["libc"]
    assert result["core"]["selected"].items() <= result["descriptors"]["selected"].items()
    assert result["examples"]["selected"]["errno_message"] == result["core"]["selected"]["errno_message"]
    (work/"entry.json").write_text(json.dumps(result, indent=2, sort_keys=True)+"\n")


if __name__ == "__main__":
    _, server, work, store = sys.argv
    if not __debug__ or Path(work).exists() or store not in ("file","sqlite"):
        raise SystemExit("requires assertions, fresh output and file or sqlite")
    run(Path(server).resolve(), Path(work).resolve(), store)
