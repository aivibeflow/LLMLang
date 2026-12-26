"""Whole nominal Linux storage and refused ordinary selected syscall tails."""
from pathlib import Path
import sys

import check_application_abi as abi
from check_application_abi import ex, io
import unified_borrowed_frame as record


def pair(owner):
    fields = dict(reader="I32", writer="I32")
    ops = record.definitions()[1:]
    ops[0].update(id="pair_state", state_signature=dict(roles=[dict(
        name="self", shape=dict(fields=[dict(path=[k], type=v) for k, v in fields.items()]))]))
    ops[0]["rules"][0]["predicate"] = dict(op="binary", operator="eq", left=record.field("reader"), right=record.field("reader"))
    ops[1].update(id="pair_frame", name=owner + ".PipeSlots", contract_hash=record.local("pair_state"),
                  fields=[dict(name=k, type=v) for k, v in fields.items()])
    ops[2].update(id="pair_layout", structure=record.local("pair_frame"))
    ops[3].update(id="pair_type", layout=record.local("pair_layout"))
    return ops


def nominal(pin):
    return '{"struct_impl_hash":"' + pin + '"}'


def exclusive(pin):
    return '{"borrow":"exclusive","type":' + nominal(pin) + '}'


def control(c):
    ops = record.definitions() + pair(record.PACKAGE)
    ws = io.apply(c, record.create(c, record.PACKAGE), "frames", ops)
    ids = ws["identities"].copy()
    pin = ids["pair_frame"]
    cases = {k: v for k, v in record.forms(ids).items() if k in ("make", "clear")}
    cases["slots"] = ("(initial: I32) -> " + nominal(pin),
                      "{ return Record_" + pin + " { reader: initial, writer: initial }; }")
    for name in ("reader", "writer"):
        cases[name] = ("(p: " + exclusive(pin) + ") -> I32", "{ return p." + name + "; }")
    for name, form in cases.items():
        ws = io.apply(c, ws, name, record.operations(ids, name, *form))
        ids.update(ws["identities"])
    proof = record.verify(c, ws)
    for name in ("reader", "writer"):
        check, = [x for x in proof["state_mutation_checks"] if x["implementation_hash"] == ids[name]]
        assert check["status"] == "VERIFIED" and check["reads"] == [[name]]
        assert check["root_type_hash"] == ids["pair_type"] and check["layout_hash"] == ids["pair_layout"]
    pub = record.publish(c, ws)
    tables = c.call("inspect_spg", dict(package_name=record.PACKAGE, mode="raw"))["tables"]
    for prefix, offsets in (("pair_", ["0", "4"]), ("", ["0", "4", "6"])):
        row = tables["structure_layouts"][ids[prefix + "layout"]]
        assert row["targetAbiProfile"] == dict(record.ABI, version=str(record.ABI["version"]))
        assert row["structImplHash"] == ids[prefix + "frame"]
        assert row["layoutDescriptor"] == dict(size="8", alignment="4", arrayStride="8",
                                               fieldOffsets=offsets, trailingPadding="0")
    return pub, ids


def native(c, work):
    # Check actual emitted POD storage. No syscall, installed slot or owner.
    built = c.call("build_package", dict(package_name=record.PACKAGE, target="linux-x86_64", optimize=False))
    imports = "\n".join("use llmlang_native::" + built["exports"][record.PACKAGE + "." + name]
                        + " as " + name + ";" for name in ("slots", "reader", "writer", "make", "clear"))
    record.run_native_witness(work, built, 0, "pod", imports + """
fn main() {
    let mut s = slots(-1);
    let mut p = make(0);
    assert_eq!((reader(&mut s), writer(&mut s)), (-1, -1));
    for (size, align) in [(size_of_val(&s), align_of_val(&s)), (size_of_val(&p), align_of_val(&p))] {
        assert_eq!((size, align), (8, 4));
    }
    let a = core::ptr::from_mut(&mut s) as usize;
    let b = core::ptr::from_mut(&mut p) as usize;
    assert_eq!((a % 4, b % 4), (0, 0));
    assert!(a.abs_diff(b) >= 8);
    assert_eq!([&s.reader as *const _ as usize, &s.writer as *const _ as usize], [a, a+4]);
    assert_eq!([&p.fd as *const _ as usize, &p.events as *const _ as usize,
                &p.revents as *const _ as usize], [b, b+4, b+6]);
    for value in [i16::MIN, -1, 0, 1, i16::MAX] {
        p.revents = value;
        assert_eq!(clear(&mut p), 0);
        assert_eq!((p.fd, p.events, p.revents), (0, 1, 0));
    }
}
use std::mem::{size_of_val, align_of_val};
""")
    for name, code, error in [
        ("partial", "reader(&mut s.reader);", "mismatched types"),
        ("same_size", "reader(&mut p);", "mismatched types"),
        ("alias", "let a = &mut s; reader(&mut s); writer(a);", "cannot borrow"),
    ]:
        record.run_native_witness(work, built, 0, name, imports +
                                  "\nfn main(){let mut s=slots(-1); let mut p=make(0);" + code + "}",
                                  expected_error=error)


def candidates(c):
    abi.primitive(ex.package_tables(c, "builtin"))
    ws = c.call("open_workspace", dict(package_name="syscalls"))
    poll = record.definitions()
    poll[2]["name"] = "syscalls.PollFd"
    ws = io.apply(c, ws, "storage", poll + pair("syscalls"))
    ids = ws["identities"]
    bad = io.apply(c, ws, "pin", [dict(op="put_import", library="builtin",
                                      type="native_package", version="0"*64)], succeeds=False)
    assert bad["code"] == "MissingDependency"
    for role, pin, number, params, args in (
        ("pipe2", ids["pair_frame"], 293, "flags: I32", "flags"),
        ("poll", ids["frame"], 7, "count: U32, timeout: I32", "count, timeout"),
    ):
        sig = "(place: " + exclusive(pin) + ", " + params + ") -> I64"
        body = f"{{ builtin::syscall({number}, place, {args}) }}"
        other = ids["frame"] if number == 293 else ids["pair_frame"]
        for label, signature, text in (
            ("whole", sig, body), ("shared", sig.replace("exclusive", "shared"), body),
            ("other", sig.replace(pin, other), body), ("wrong_number", sig, body.replace(str(number), "219")),
            ("field", sig, body.replace("place", "place.reader" if number == 293 else "place.fd")),
            ("alias", sig, body.replace(args, "place")), ("swapped", sig, f"{{ builtin::syscall({number}, {args}, place) }}"),
        ):
            ops = io.linux_function("syscalls", role, signature, text)
            err = ex.refusal(c, ws, role + "-" + label, [io.PLAIN, *ops])
            if label == "whole":
                assert err["message"] == "unified parameters must be scalar types", err
            assert "pipe_lowering" not in err.get("verification", {})
    return ids


def main(binary, work):
    work.mkdir(parents=True)
    graph = abi.graph_at(work)
    results = []
    for store in ("file", "sqlite"):
        with ex.session(binary, work / store, store, request_timeout=600) as c:
            ex.group.restore(c, graph)
            pub, ids = control(c)
            print(store, pub["version_hash"], ids["pair_frame"], ids["pair_layout"], flush=True)
            native(c, work / store)
            results.append((pub["version_hash"], ids, candidates(c)))
    assert results[0] == results[1]


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
