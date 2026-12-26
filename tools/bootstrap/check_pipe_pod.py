"""Whole nominal Linux storage and refused ordinary selected syscall tails."""
from pathlib import Path
import sys
import os
import subprocess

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


def mock(work, ids, reviews):
    # Compile the two returned tails verbatim. The stand-in primitive observes
    # register words and writes only inside the independently supplied frames.
    code = """
#[repr(C)] struct Record_PAIR { reader:i32, writer:i32 }
#[repr(C)] struct Record_POLL { fd:i32, events:i16, revents:i16 }
static mut EXPECTED: [usize;7] = [0;7];
static mut CALLS: usize = 0;
static mut RESULT: i64 = 0;
unsafe fn llmlang_source_PIN(n:usize,a:usize,b:usize,c:usize,d:usize,e:usize,f:usize) -> i64 {
    CALLS += 1;
    let expected = EXPECTED;
    assert_eq!([n,a,b,c,d,e,f], expected);
    if n == 293 {
        *(a as *mut i32) = 0;
        if RESULT == 0 { *(a as *mut i32).add(1) = 4; }
    } else {
        *(a as *mut i16).add(3) = if RESULT == 0 { 0 } else { 16 };
    }
    RESULT
}
fn main() { unsafe {
    for r in [-4095, -1, 0] {
        let mut p=Record_PAIR{reader:-1,writer:-1};
        EXPECTED=[293,core::ptr::from_mut(&mut p) as usize,524288,0,0,0,0];
        RESULT=r;
        assert_eq!(pipe2(&mut p,524288),r);
        assert_eq!((p.reader,p.writer),(0,if r==0 {4} else {-1}));
    }
    for t in [10,1000] {
        for r in [-4095,-1,0,1] {
            let mut p=Record_POLL{fd:0,events:1,revents:0};
            EXPECTED=[7,core::ptr::from_mut(&mut p) as usize,1,t,0,0,0];
            RESULT=r;
            assert_eq!(poll(&mut p,1,t as i32),r);
            assert_eq!((p.fd,p.events,p.revents),(0,1,if r==0 {0} else {16}));
        }
    }
    let before = CALLS;
    assert_eq!(before,11);
    let mut a=Record_PAIR{reader:-1,writer:-1};
    let mut p=Record_POLL{fd:0,events:1,revents:0};
    std::panic::set_hook(Box::new(|_|{}));
    for invalid in 0..5 {
        use std::panic::{catch_unwind,AssertUnwindSafe};
        EXPECTED=[0;7];
        assert!(catch_unwind(AssertUnwindSafe(||match invalid {
            0=>pipe2(&mut a,0), 1=>poll(&mut p,2,10), 2=>poll(&mut p,1,11),
            3=>{p.events=0;poll(&mut p,1,10)},
            _=>{p.events=1;p.revents=1;poll(&mut p,1,10)}
        })).is_err());
    }
    let after = CALLS;
    assert_eq!(before,after);
} }
""".replace("PAIR", ids["pair_type"]).replace("POLL", ids["type"]).replace("PIN", abi.PIN)
    source = work / "tails.rs"
    source.write_text(code + "\n".join(x["private_source"] for x in reviews))
    binary = work / "tails"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-O", source, "-o", binary],
                   check=True, timeout=60)
    subprocess.run([binary], check=True, timeout=15)


def candidates(c, work):
    reviews, replay = [], []
    provider = abi.primitive(ex.package_tables(c, "builtin"))
    ws = c.call("open_workspace", dict(package_name="syscalls"))
    poll = record.definitions()
    poll[2]["name"] = "syscalls.PollFd"
    slots = pair("syscalls")
    partial = io.apply(c, ws, "storage", poll[:-1] + slots[:-1])
    ids = partial["identities"].copy()
    for role, pin, params, body in (
        ("pipe2", ids["pair_frame"], "flags: I32", "{ builtin::syscall(293, place, flags) }"),
        ("poll", ids["frame"], "count: U32, timeout: I32", "{ builtin::syscall(7, place, count, timeout) }"),
    ):
        sig = "(place: " + exclusive(pin) + ", " + params + ") -> I64"
        fn = io.linux_function("syscalls", role, sig, body)[0]
        denied = ex.refusal(c, partial, role + "-unregistered", [io.PLAIN, fn])
        assert "scoped_record_abi" not in denied.get("verification", {})
    ws = io.apply(c, partial, "register", [dict(poll[-1], layout=ids["layout"]),
                                           dict(slots[-1], layout=ids["pair_layout"])])
    ids.update(ws["identities"])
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
            ("cast", sig, body.replace("place", "place as USize")),
            ("alias", sig, body.replace(args, "place")), ("swapped", sig, f"{{ builtin::syscall({number}, {args}, place) }}"),
        ):
            ops = io.linux_function("syscalls", role, signature, text)
            private = ex.refusal(c, ws, role + "-private-" + label, [io.PLAIN, ops[0]])
            review = private.get("verification", {}).get("scoped_record_abi")
            if label == "whole":
                assert review, private
                q = review["query"]
                assert review["query_hash"] == abi.digest(["llmlang-scoped-record-abi/v1", q])
                assert q["primitive"] == provider["edge"] and q["target"] == ["x86_64", "linux"]
                assert q["registers"] == ["rax", "rdi", "rsi", "rdx", "r10", "r8", "r9"]
                pair_role = role == "pipe2"
                # Check what the compiler reports, without treating a mock
                # return as evidence of kernel behavior or descriptor ownership.
                assert q["result"] == "unchanged_rax_i64" and q["errno_output"] == "discard"
                assert q["requires"] == (dict(flags=524288) if pair_role else
                                         dict(count=1, timeouts_ms=[10, 1000], events=1,
                                              revents=0, requires_live_reader=True))
                assert q["conditional_assumptions"] == dict(
                    status="ASSUMED", errno=[-4095, -1], otherwise="invalid_premise",
                    success=([[0, "distinct_fresh_blocking_cloexec_reader_then_writer"]] if pair_role
                             else [[0, "zero_revents"], [1, "nonzero_revents"]]),
                    effects=(["allocate_descriptor", "create_pipe", "modify_user_buffer"] if pair_role
                             else ["modify_user_buffer", "suspend_calling_thread"]))
                prefix = "pair_" if pair_role else ""
                slot = dict(parameter=0, declaration=pin, layout=ids[prefix+"layout"],
                            registered_type=ids[prefix+"type"], role="pipe_slots" if pair_role else "poll_fd",
                            read=None if pair_role else [0, 8], write=[0, 8] if pair_role else [6, 8])
                assert q["words"] == ([293, slot, ["sign_extend_i32", 1], 0, 0, 0, 0] if pair_role else
                                      [7, slot, ["zero_extend_u32", 1], ["sign_extend_i32", 2], 0, 0, 0])
                assert not any(review[k] for k in ("native_checked", "wrapper_admitted", "caller_loan_checked",
                                                   "owners_issued", "process_restart_exclusion_checked"))
                again = ex.refusal(c, ws, role + "-replay", [io.PLAIN, ops[0]])
                assert again["verification"]["scoped_record_abi"] == review
                print(role, review["query_hash"], flush=True)
                reviews.append(review)
                replay.append((role, ops[0], review))
            else:
                assert review is None, private
            err = ex.refusal(c, ws, role + "-" + label, [io.PLAIN, *ops])
            if label == "whole":
                assert "process-wide restart exclusion" in err["message"], err
            assert "pipe_lowering" not in err.get("verification", {})
    mock(work, ids, reviews)
    return (ids, reviews), ws, replay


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
            result, ws, replay = candidates(c, work / store)
            results.append((pub["version_hash"], ids, result))
        with ex.session(binary, work / store, store, request_timeout=600) as c:
            for role, fn, review in replay:
                response = ex.refusal(c, ws, role + "-restart", [io.PLAIN, fn])
                assert response["verification"]["scoped_record_abi"] == review
                for label, change in (("target", dict(arch="aarch64")),
                                      ("role", dict(id="socket")),
                                      ("restart-call", dict(canonical_body="{ builtin::syscall(219, place) }"))):
                    refused = ex.refusal(c, ws, role + "-" + label, [io.PLAIN, dict(fn, **change)])
                    assert "scoped_record_abi" not in refused.get("verification", {})
    assert results[0] == results[1]


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
