"""HTTP MCP, independent positional trees and non-Copy exit observations."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_cycle_e2e import create, publish, session, verify
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness


PLAIN = dict(op="put_contract", id="plain", rules=[])
RESULT = "<T, E>(first: Result<T,E>, second: Result<T,E>) -> Result<T,E>"
OPTION = "<T>(first: Option<T>, second: Option<T>) -> Option<T>"
FORMS = {
    "ordered": ("<T, E>(first: Result<T,E>, second: Result<T,E>, third: Result<T,E>) -> Result<T,E>",
                "{ let kept = first?; let next = second?; third?; Ok(kept) }"),
    "retain": (RESULT, "{ let kept = first?; second?; Ok(kept) }"),
    "replace": (RESULT, "{ first?; return Ok(second?); }"),
    "both": (OPTION, "{ let kept = first?; second?; Some(kept) }"),
    "choose": (RESULT, """{ match first {
        Ok(item) => { second?; Ok(item) },
        Err(reason) => Err(reason),
    } }"""),
    "recover": (RESULT, "{ match first { Ok(item) => Ok(item), Err(_) => Ok(second?) } }"),
    "plain_result": ('(first: "Result<Bool, I32>", second: "Result<Bool, I32>") -> "Result<Bool, I32>"',
                     "{ first?; Ok(second?) }"),
    "plain_option": ("(first: Option<Bool>, second: Option<Bool>) -> Option<Bool>",
                     "{ first?; Some(second?) }"),
}


def vectors():
    def wrap(kind, operand):
        return dict(kind=kind, operand=operand)

    def attempt(i):
        return wrap("try", binding(i))

    def discard(i):
        return dict(kind="discard", value=attempt(i))

    def output(kind, operand):
        return dict(kind="return", value=wrap(kind, operand))

    def chain(t, ok):
        return [dict(kind="let", id=2, ty=t, initializer=attempt(0)),
                discard(1), output(ok, binding(2))]

    def arms(recover):
        success = [output("ok", binding(2))]
        if not recover:
            success.insert(0, discard(1))
        failure = output("ok", attempt(1)) if recover else output("err", binding(3))
        return [dict(kind="match", scrutinee=binding(0), arms=[
            dict(pattern=dict(kind="ok", payload=binding(2)), statements=success),
            dict(pattern=dict(kind="err", payload=dict(kind="wildcard") if recover else binding(3)),
                 statements=[failure])])]

    result = "Result<T, U>"
    rows = {
        "retain": (result, chain("T", "ok")),
        "replace": (result, [discard(0), output("ok", attempt(1))]),
        "both": ("Option<T>", chain("T", "some")),
        "choose": (result, arms(False)),
        "recover": (result, arms(True)),
        "plain_result": ("Result<Bool, I32>", [discard(0), output("ok", attempt(1))]),
        "plain_option": ("Option<Bool>", [discard(0), output("some", attempt(1))]),
    }
    vectors = {k: dict(encoding_version=1, body=dict(parameters=[ty, ty], result=ty, statements=stmts))
               for k, (ty, stmts) in rows.items()}
    vectors["ordered"] = dict(encoding_version=1, body=dict(parameters=[result]*3, result=result,
        statements=[dict(kind="let", id=3, ty="T", initializer=attempt(0)),
                    dict(kind="let", id=4, ty="T", initializer=attempt(1)),
                    discard(2), output("ok", binding(3))]))
    return vectors


def controls(client, ws):
    bad = [
        (RESULT, "{ first?; Ok(first?) }"),
        (RESULT, "{ first?; first }"),
        (RESULT, "{ let x = first?; Err(x) }"),
        (RESULT, "{ let x = first?; Ok(absent) }"),
        (RESULT, "{ let mut x = first?; Ok(x) }"),
        (RESULT, "{ let x = first?; unsafe { Ok(x) } }"),
        (RESULT, "{ let x = first?; core::mem::forget(x); Ok(second?) }"),
        (RESULT, "{ match first { Ok(x) => Ok(second?), Err(e) => Ok(x) } }"),
        (RESULT, "{ match first { Ok(x) => Ok(first?), Err(e) => Err(e) } }"),
        (RESULT, "{ match first { Ok(x) => { second?; second }, Err(e) => Err(e) } }"),
        (RESULT, "{ first?; return builtin__fail(\"InvalidInput\"); }"),
        ("<T, E>(first: Option<T>) -> Result<T,E>", "{ Ok(first?) }"),
        ("<T, E>(first: Option<T>) -> Option<E>", "{ first?; None }"),
        ("<T, E>(first: T) -> Result<T,E>", "{ Ok(first?) }"),
        (OPTION, "{ first?; Some(second??) }"),
    ]
    for i, (signature, body) in enumerate(bad):
        error = apply(client, ws, f"bad{i}", [PLAIN, *public_function("flow", "bad", signature, body)],
                      succeeds=False)
        assert error["code"] == "ValidationFailed", (i, error)
    strict = dict(PLAIN, rules=[dict(kind="ensures", predicate="result == 0")])
    error = apply(client, ws, "contract", [strict, *public_function("flow", "bad", *FORMS["retain"])],
                  succeeds=False)
    assert "empty provided contract" in error["message"], error
    assert client.call("inspect_workspace", {"workspace_id":ws["workspace_id"]})["revision"] == 0


def native(work, built, level, backend):
    aliases = "".join(f"use llmlang_native::{built['exports']['flow.'+key]} as {key};\n"
                      for key in FORMS)
    run_native_witness(work, built, level, backend, aliases + r"""
use std::cell::RefCell;
#[derive(Debug)]
struct Token<'a>(u8, &'a RefCell<Vec<u8>>);
impl Drop for Token<'_> {
    fn drop(&mut self) {
        let mut seen = self.1.borrow_mut();
        assert!(!seen.contains(&self.0));
        seen.push(self.0);
    }
}
fn main() {
    for a in [Ok(false), Ok(true), Err(i32::MIN), Err(0), Err(i32::MAX)] {
        for b in [Ok(false), Ok(true), Err(i32::MIN), Err(0), Err(i32::MAX)] {
            assert_eq!(plain_result(a,b), a.and(b));
            assert_eq!(replace::<bool,i32>(a,b), a.and(b));
            assert_eq!(retain::<bool,i32>(a,b), a.and_then(|x| b.map(|_| x)));
            assert_eq!(choose::<bool,i32>(a,b), a.and_then(|x| b.map(|_| x)));
            assert_eq!(recover::<bool,i32>(a,b), a.or(b));
        }
    }
    for a in [None, Some(false), Some(true)] {
        for b in [None, Some(false), Some(true)] {
            assert_eq!(plain_option(a,b), a.and(b));
            assert_eq!(both::<bool>(a,b), b.and(a));
        }
    }
    let log = RefCell::new(Vec::new());
    let t = |n| Token(n, &log);
    for i in 0..4 {
        for first_ok in [false,true] {
            for second_ok in [false,true] {
                log.borrow_mut().clear();
                let a = if first_ok { Ok(t(1)) } else { Err(t(1)) };
                let b = if second_ok { Ok(t(2)) } else { Err(t(2)) };
                let out = match i {
                    0 => retain::<Token,Token>(a,b),
                    1 => choose::<Token,Token>(a,b),
                    2 => replace::<Token,Token>(a,b),
                    _ => recover::<Token,Token>(a,b),
                };
                let keep_first = match i {
                    2 => !first_ok, 3 => first_ok, _ => !first_ok || second_ok,
                };
                let id = if keep_first {1} else {2};
                assert_eq!(out.is_ok(), if keep_first {first_ok} else {second_ok});
                assert_eq!(out.as_ref().unwrap_or_else(|e| e).0, id);
                assert_eq!(*log.borrow(), [3-id]);
                drop(out);
                assert_eq!(*log.borrow(), [3-id,id]);
            }
        }
    }
    log.borrow_mut().clear();
    assert!(both::<Token>(Some(t(3)),None).is_none());
    assert!(both::<Token>(None,Some(t(4))).is_none());
    assert_eq!(*log.borrow(), [3,4]);
    // Distinguish a discarded success from the reverse-scope drops on
    // each early exit. The transferred payload drops only in the caller.
    for (failed, before, transferred) in [
        (1,[3,2],1), (2,[1,3],2), (3,[2,1],3), (0,[3,2],1)
    ] {
        log.borrow_mut().clear();
        let input = |i| if i == failed { Err(t(i)) } else { Ok(t(i)) };
        let out = ordered::<Token,Token>(input(1),input(2),input(3));
        assert_eq!(out.is_ok(), failed==0);
        assert_eq!(*log.borrow(), before);
        drop(out);
        assert_eq!(*log.borrow(), [before[0], before[1], transferred]);
    }
}
""")


def exercise(server, root):
    with session(server, root/"author") as client:
        ws = create(client, "flow")
        controls(client, ws)
        ops = [PLAIN]
        for key, (sig, source) in FORMS.items():
            ops.extend(public_function("flow", key, sig, source))
        staged = apply(client, ws, "sums", ops)
        verify(client, staged)
        pub = publish(client, staged)
        rows = client.call("inspect_spg", {"package_name":"flow", "mode":"raw"})["tables"]["functions"]
        for key, expected in vectors().items():
            pin = staged["identities"][key]
            row = rows[pin]
            assert row["semanticBody"] == expected, (key,row["semanticBody"])
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected)
            assert pin == digest("llmlang-implementation/v2", dict(
                function_signature_hash=row["functionSignatureHash"], body_hash=row["bodyHash"],
                provided_contract_hash=row["providedContractHash"]))
        assert rows[staged["identities"]["retain"]]["canonicalBody"] == (
            "{\n    let kept = first?;\n    second?;\n    Ok(kept)\n}")
        reapply = client.call("open_workspace", {"package_name":"flow"})
        replay = apply(client, reapply, "trivia", [PLAIN, *[
            public_function("flow", k, sig, body.replace("?", " /* try */ ?"))[0]
            for k, (sig, body) in FORMS.items()]])
        assert all(replay["identities"][key] == staged["identities"][key] for key in FORMS)
        assert publish(client,replay)["version_hash"] == pub["version_hash"]
        path = clean_git_package(root/"archive", pub)
    for backend in ("file","sqlite"):
        with session(server,root/backend,backend) as client:
            cold = client.call("import_package", {"path":str(path)})
            assert cold["version_hash"] == pub["version_hash"]
            assert client.call("inspect_spg", {"package_name":"flow","mode":"raw"})["tables"]["functions"] == rows
            for level in (0,3):
                build = client.call("build_package", {"package_name":"flow","target":"linux-x86_64",
                                    "expected_version_hash":pub["version_hash"],"optimize":bool(level)})
                native(root, build, level, backend)
            print(backend, pub["version_hash"], len(rows), "providers O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(), Path(tmp))
