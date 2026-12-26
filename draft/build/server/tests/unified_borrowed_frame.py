"""Ordinary host-order record borrows and a local signed pair. No kernel call."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_signed_record_values_e2e import (
    ABI, TARGET, apply, clean_git_package, create, digest, field, local, public_function,
    publish, run_native_witness, scope, session,
)

PACKAGE = "pollframe"
FIELDS = dict(fd="I32", events="I16", revents="I16")


def definitions():
    shape = dict(fields=[dict(path=[k], type=t) for k, t in FIELDS.items()])
    # This pure local fixture models just the caller's POLLIN request.
    rule = dict(kind="invariant", check_boundary="operation_exit",
                predicate=dict(op="binary", operator="eq", left=field("events"), right=dict(op="int", value=1)))
    return [
        dict(op="put_contract", id="plain", rules=[]),
        dict(op="put_state_contract", id="state", kind="structure",
             state_signature=dict(roles=[dict(name="self", shape=shape)]), rules=[rule]),
        dict(op="put_structure", id="frame", name=PACKAGE + ".PollFd", parents=[], copy_policy="copyable",
             fields=[dict(name=k, type=t) for k, t in FIELDS.items()], contract_hash=local("state")),
        dict(op="put_structure_layout", id="layout", structure=local("frame"), target_abi_profile=ABI, fields=[]),
        dict(op="put_structure_type", id="type", layout=local("layout")),
    ]


def forms(ids):
    record = '{"struct_impl_hash":"' + ids["frame"] + '"}'
    shared = '{"borrow":"shared","type":' + record + '}'
    exclusive = shared.replace("shared", "exclusive")
    return {
        "make": ("(fd: I32) -> " + record,
                 "{ return Record_" + ids["frame"] + " { fd:fd, events:1i16, revents:0i16 }; }"),
        "descriptor": ("(p: " + shared + ") -> I32", "{ return p.fd; }"),
        "request": ("(p: " + shared + ") -> I16", "{ p.events }"),
        "inspect": ("(p: " + shared + ") -> I16", "{ return p.revents; }"),
        "observe": ("(p: " + exclusive + ") -> I16", "{ return p.revents; }"),
        "clear": ("(p: " + exclusive + ") -> I16", "{ p.revents = 0i16; return p.revents; }"),
        "pair": ("(a: I32, b: I32, second: Bool) -> I32",
                 "{ let mut fds = [-1i32; 2]; fds[0] = a; fds[1] = b; if second { return fds[1]; } return fds[0]; }"),
    }


def operations(ids, name, signature, body):
    ops = public_function(PACKAGE, name, signature, body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    for i in (0, 2):
        ops[i].update(TARGET)
    return ops


def verify(c, ws):
    report = c.call("verify_workspace", scope(ws))["report"]
    assert report["ok"], str(report)[:1500]
    return report["report"]


def check_observations(report, ids):
    expected = {ids[key]: [[member]] for key, member in (
        ("descriptor", "fd"), ("request", "events"), ("inspect", "revents"), ("observe", "revents"))}
    checks = report["state_mutation_checks"]
    assert all(row["status"] == "VERIFIED" for row in checks)
    seen = {}
    for row in checks:
        if row["check_boundary"] == "observation":
            assert row["root_type_hash"] == ids["type"] and row["layout_hash"] == ids["layout"]
            assert row["root_struct_impl_hash"] == ids["frame"] and row["contract_hash"] == ids["state"]
            assert row["component_path"] == []
            seen[row["implementation_hash"]] = row["reads"]
    assert seen == expected, seen
    assert any(row["implementation_hash"] == ids["clear"] for row in checks)
    return checks


def author(c):
    defs = definitions()
    partial = apply(c, create(c, PACKAGE), "unregistered", defs[:-1])
    ids = partial["identities"].copy()
    read = operations(ids, "inspect", *forms(ids)["inspect"])
    error = apply(c, partial, "missing-type", read, succeeds=False)
    assert "missing exact record read layout" in error["message"], error
    ws = apply(c, partial, "register", [dict(defs[-1], layout=ids["layout"])])
    ids.update(ws["identities"])
    cases = forms(ids)
    for name, (signature, source) in cases.items():
        ws = apply(c, ws, name, operations(ids, name, signature, source))
        ids.update(ws["identities"])
    report = verify(c, ws)
    checks = check_observations(report, ids)
    assert checks == check_observations(verify(c, ws), ids)
    pub = publish(c, ws)
    tables = c.call("inspect_spg", dict(package_name=PACKAGE, mode="raw"))["tables"]
    rows = tables["functions"]
    layout = tables["structure_layouts"][ids["layout"]]
    assert layout["structImplHash"] == ids["frame"] and layout["targetAbiProfile"] == dict(ABI, version=str(ABI["version"]))
    assert layout["layoutDescriptor"] == dict(size="8", arrayStride="8", alignment="4",
                                              fieldOffsets=["0", "4", "6"], trailingPadding="0")
    ws = c.call("open_workspace", dict(package_name=PACKAGE))
    for name, (signature, _) in cases.items():
        pin = ids[name]
        row = rows[pin]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert pin == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
                             body_hash=row["bodyHash"], provided_contract_hash=ids["plain"], **TARGET))
        ws = apply(c, ws, "print-" + name, operations(ids, name, signature, row["canonicalBody"])[:1])
        assert ws["identities"][name] == pin
    assert len({rows[ids[name]]["bodyHash"] for name in ("inspect", "observe", "request")}) == 3
    return pub, tables, ids


def controls(c, ws, ids):
    cases = forms(ids)
    ex, _ = cases["observe"]
    shared, _ = cases["inspect"]
    for key, signature, body in [
        ("shared-write", shared, cases["clear"][1]),
        ("wrong-width", ex, "{ return p.fd; }"),
        ("wrong-field", shared, "{ return p.unknown; }"),
        ("wrong-role", ex.replace("exclusive", "unique"), "{ return p.revents; }"),
        ("stale", ex.replace(ids["frame"], "0" * 64), "{ return p.revents; }"),
        ("partial", ex, "{ return p.revents[0]; }"),
        ("alias", ex, "{ let a = &mut p; return a.revents; }"),
        ("poll", ex, "{ return unsafe { poll(p, 1, 10) }; }"),
        ("pointer", "(p: MutPtr<pollfd>) -> I64", "{ builtin::syscall(7, p, 1, 10) }"),
        ("raw", "(p: MutPtr<I32>) -> I64", "{ builtin::syscall(293, p, 524288) }"),
        ("fixed", "(p: WriteBlock<I32,2>) -> I32", "{ return p[0]; }"),
        ("array", "(p: &mut [I32; 2]) -> I32", "{ return p[0]; }"),
        ("slice", "(p: MutSequence<I32>) -> I32", "{ return p[0]; }"),
        ("short", "() -> I64", "{ let mut fds = [-1i32; 1]; return unsafe { pipe2(&mut fds, 524288) }; }"),
        ("prefix", "() -> I64", "{ let mut fds = [-1i32; 2]; return unsafe { pipe2(&mut fds[0], 524288) }; }"),
    ]:
        bad = operations(ids, "wrong", signature, body)
        response = apply(c, ws, key, bad, succeeds=False)
        print(key, response["code"], response["message"][:125], flush=True)
        assert response["code"] in ("InvalidArguments", "ValidationFailed"), response
        assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    bad = operations(ids, "clear", ex, "{ p.events = 0i16; return p.revents; }")
    bad[2]["expected_implementation"] = ids["clear"]
    altered = apply(c, ws, "alter", bad)
    assert altered["identities"]["clear"] != ids["clear"]
    assert c.call("verify_workspace", scope(ws), succeeds=False)["code"] == "StaleRevision"
    rejected = c.call("verify_workspace", scope(altered))["report"]
    assert not rejected["ok"]
    assert any(row["status"] == "REJECTED" and row["implementation_hash"] == altered["identities"]["clear"]
               for row in rejected["report"]["state_mutation_checks"])
    assert c.call("commit_workspace", scope(altered), succeeds=False)["code"] == "VerificationFailed"


def native(c, work, ids):
    for level in (0, 3):
        built = c.call("build_package", dict(package_name=PACKAGE, target="linux-x86_64", optimize=bool(level)))
        imports = "\n".join("use llmlang_native::" + built["exports"][PACKAGE + "." + key] + " as " + key + ";"
                            for key in forms(ids))
        run_native_witness(work, built, level, "frame", imports + """
fn main() {
    for fd in [i32::MIN, -1, 0, 3, i32::MAX] {
        let mut p = make(fd);
        let base = core::ptr::from_mut(&mut p) as usize;
        assert_eq!(core::mem::size_of_val(&p),8);
        assert_eq!(core::mem::align_of_val(&p),4);
        assert_eq!(core::ptr::addr_of!(p.fd) as usize,base);
        assert_eq!(core::ptr::addr_of!(p.events) as usize,base+4);
        assert_eq!(core::ptr::addr_of!(p.revents) as usize,base+6);
        for value in [i16::MIN, -1, 0, 1, i16::MAX] {
            p.revents=value;
            assert_eq!(inspect(&p),value);
            assert_eq!(observe(&mut p),value);
            assert_eq!(clear(&mut p),0);
            assert_eq!((descriptor(&p),request(&p),inspect(&p)),(fd,1,0));
        }
        assert_eq!(pair(fd,!fd,false).unwrap(),fd);
        assert_eq!(pair(fd,!fd,true).unwrap(),!fd);
    }
}
""")
        for name, code, diagnostic in [
            ("alias", "let a=&p; clear(&mut p); inspect(a);", "cannot borrow"),
            ("partial", "clear(&mut p.revents);", "mismatched types"),
            ("shared", "observe(&p);", "mismatched types"),
        ]:
            run_native_witness(work, built, level, name, imports + "\nfn main(){let mut p=make(1);" + code + "}",
                               expected_error=diagnostic)


def exercise(binary, work):
    pubs = {}
    for store in ("file", "sqlite"):
        with session(binary, work / ("author-" + store), store) as c:
            pub, tables, ids = author(c)
            controls(c, c.call("open_workspace", dict(package_name=PACKAGE)), ids)
            pubs[store] = pub["version_hash"], tables, ids, clean_git_package(work / ("git-" + store), pub)
    version, tables, ids, _ = pubs["file"]
    assert pubs["sqlite"][0] == version and pubs["sqlite"][2] == ids
    assert tables["functions"] == pubs["sqlite"][1]["functions"]
    for store, other in (("file", "sqlite"), ("sqlite", "file")):
        state = work / store
        with session(binary, state, store) as c:
            restored = c.call("import_package", dict(path=str(pubs[other][3])))
            assert restored["version_hash"] == version and restored["verification_status"] == "unchecked"
        with session(binary, state, store) as c:
            raw = c.call("inspect_spg", dict(package_name=PACKAGE, mode="raw"))
            assert raw["tables"] == pubs[other][1]
            report = verify(c, c.call("open_workspace", dict(package_name=PACKAGE)))
            check_observations(report, ids)
            print("frame", ids["frame"], "layout", ids["layout"], "type", ids["type"], flush=True)
            native(c, work, ids)
            print(store, version, "recovered, verified and exercised O0/O3", flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(strict=True), Path(directory))
