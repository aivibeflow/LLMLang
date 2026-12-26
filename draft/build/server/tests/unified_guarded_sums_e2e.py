"""Named sum guards, branch-local returns and nested destruction through HTTP MCP."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import scope
from unified_cycle_e2e import create, publish, session, verify
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

PLAIN = dict(op="put_contract", id="plain", rules=[])
ROUTE = ('(gate: Option<Bool>, primary: "Result<Bool, I32>", backup: "Result<Bool, I32>")'
         ' -> "Result<Bool, I32>"')
BODY = """{ match gate {
    Some(enabled) if enabled => return Ok(primary?),
    Some(disabled) => match primary {
        Ok(value) => { backup?; Ok(value) },
        Err(code) => return Err(code),
    },
    None => backup,
} }"""
PICK = '(primary: "Result<Bool, I32>", backup: Option<Bool>) -> Option<Bool>'
SELECT = """{ match primary {
    Ok(flag) if flag => Some(flag),
    Ok(other) => Some(backup?),
    Err(_) => None,
} }"""
NEST = '<T, E>(first: Result<T,E>, second: Result<T,E>, third: Result<T,E>) -> Result<T,E>'
MOVE = """{ match first {
    Ok(saved) => match second {
        Ok(middle) => { third?; return Ok(saved); },
        Err(reason) => Err(reason),
    },
    Err(first_error) => return Err(first_error),
} }"""
FORMS = {
    "route": (ROUTE, BODY),
    "swapped": (ROUTE, BODY.replace("return Ok(primary?)", "return Ok(backup?)")),
    "pick": (PICK, SELECT),
    "bound": (PICK, SELECT.replace("Err(_)", "Err(reason)")),
    "filter": (PICK, """{ match primary {
        Ok(value) => match backup {
            Some(flag) if flag => return Some(value),
            Some(other) => None,
            None => Some(value),
        },
        Err(_) => None,
    } }"""),
    "nested": (NEST, MOVE),
}


def route_vector():
    def returned(kind, expr):
        return dict(kind="return", value=dict(kind=kind, operand=expr))

    def arm(kind, i, stmt):
        return dict(pattern=dict(kind=kind, payload=binding(i)), statements=[stmt])

    def attempt(i):
        return dict(kind="try", operand=binding(i))

    hit = arm("ok", 5, returned("ok", binding(5)))
    hit["statements"].insert(0, dict(kind="discard", value=attempt(2)))
    miss = arm("err", 6, returned("err", binding(6)))
    nested = dict(kind="match", scrutinee=binding(1), arms=[hit, miss])
    rest = [arm("some", 4, nested),
            dict(pattern=dict(kind="none"), statements=[dict(kind="return", value=binding(2))])]
    temp = 1 << 31
    test = dict(kind="if", condition=binding(3), then_branch=[returned("ok", attempt(1))],
                else_branch=[dict(kind="match", scrutinee=binding(temp), arms=rest)])
    outer = dict(kind="match", scrutinee=binding(0), temporary=temp, arms=[arm("some", 3, test), *rest])
    ty = "Result<Bool, I32>"
    return dict(encoding_version=1, body=dict(parameters=["Option<Bool>", ty, ty], result=ty,
                                              statements=[outer]))


def controls(c, ws):
    bad = [
        (ROUTE, BODY.replace("if enabled", "if gate")),
        (ROUTE, BODY.replace("if enabled", "if disabled")),
        (ROUTE, BODY.replace("if enabled", "if enabled?")),
        (ROUTE, BODY.replace("Some(disabled)", "Some(mut disabled)")),
        (ROUTE, BODY.replace("None => backup,", "")),
        (ROUTE, BODY.replace("Err(code) => return Err(code),", "")),
        (ROUTE, BODY.replace("Err(code)", "Err(value)", 1)),
        (ROUTE, BODY.replace("Ok(value) }", "Ok(enabled) }")),
        (ROUTE, BODY.replace("backup?;", "backup?; backup?;")),
        (ROUTE, BODY.replace("backup?;", "primary?;")),
        (ROUTE, BODY.replace("Ok(primary?)", "Ok(gate?)")),
        (ROUTE, BODY.replace("Ok(primary?)", "unsafe { Ok(primary?) }")),
        (PICK, SELECT.replace("Ok(other) => Some(backup?),", "")),
        (PICK, SELECT.replace("Ok(other)", "Ok(other) if other")),
        (PICK, SELECT.replace("if flag", "if true")),
        (NEST, MOVE.replace("third?;", "core::mem::forget(middle); third?;")),
        (NEST, MOVE.replace("Ok(saved) =>", "Ok(v) if v => Ok(v), Ok(saved) =>")),
    ]
    for i, (sig, body) in enumerate(bad):
        refused = apply(c, ws, f"bad{i}", [PLAIN, *public_function("decision","bad",sig,body)], succeeds=False)
        assert refused["code"] == "ValidationFailed", (i, refused)
    nonempty = dict(PLAIN, rules=[dict(kind="ensures", predicate="result == 0")])
    refused = apply(c, ws, "strict", [nonempty, *public_function("decision","bad",ROUTE,BODY)], succeeds=False)
    assert "empty provided contract" in refused["message"], refused
    assert c.call("inspect_workspace", {"workspace_id":ws["workspace_id"]})["revision"] == 0


def exercise(server, root):
    with session(server, root/"author") as c:
        ws = create(c, "decision")
        controls(c, ws)
        # Distinct source for the same immutable function cannot replace
        # its stored names. Compare pins in independent workspaces.
        alpha = BODY.replace("enabled","on").replace("value","payload").replace("code","reason")
        other = apply(c, create(c, "alpha"), "rename", [PLAIN,
            *public_function("alpha", "renamed", ROUTE, alpha)])
        verify(c, other)
        ops = [PLAIN]
        for key, (sig, body) in FORMS.items():
            ops.extend(public_function("decision", key, sig, body))
        edited = apply(c, ws, "forms", ops)
        verified = verify(c, edited)
        assert verified["cache_stats"]["certificates"] == {"generated":0, "replayed":0}
        pub = publish(c, edited)
        rows = c.call("inspect_spg", {"package_name":"decision","mode":"raw"})["tables"]["functions"]
        pins = edited["identities"]
        expected = route_vector()
        route = rows[pins["route"]]
        assert route["semanticBody"] == expected, route["semanticBody"]
        assert pins["route"] == other["identities"]["renamed"] != pins["swapped"]
        assert rows[pins["bound"]]["bodyHash"] != rows[pins["pick"]]["bodyHash"]
        for pin, row in rows.items():
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert pin == digest("llmlang-implementation/v2", dict(
                function_signature_hash=row["functionSignatureHash"], body_hash=row["bodyHash"],
                provided_contract_hash=row["providedContractHash"]))
        # The competing workspace staged its spelling before publication.
        conflict = c.call("commit_workspace", scope(other), succeeds=False)
        assert conflict["code"] == "ValidationFailed", conflict
        assert conflict["message"] == "conflicting immutable implementation", conflict
        refused = apply(c, create(c, "peer"), "conflict", [PLAIN,
            public_function("peer", "route", ROUTE, alpha)[0]], succeeds=False)
        assert "conflicting immutable implementation" in refused["message"]
        # Reusing a local identity must preserve the full retained row.
        reopened = c.call("open_workspace", {"package_name":"decision"})
        reused = apply(c, reopened, "reuse", [PLAIN,
            public_function("decision", "route", ROUTE, alpha)[0]])
        assert reused["identities"]["route"] == pins["route"]
        address = {"workspace_id": reopened["workspace_id"], "mode": "raw"}
        assert c.call("inspect_spg", address)["tables"]["functions"] == rows
        verify(c, reused)
        again = apply(c, reused, "roundtrip", [PLAIN, *[
            public_function("decision", key, sig, rows[pins[key]]["canonicalBody"])[0]
            for key, (sig, _) in FORMS.items()]])
        assert all(again["identities"][key] == pins[key] for key in FORMS)
        assert publish(c, again)["version_hash"] == pub["version_hash"]
        checkout = clean_git_package(root/"archive",pub)
    for backend in ("file","sqlite"):
        with session(server, root/backend, backend) as c:
            restored = c.call("import_package", {"path":str(checkout)})
            assert restored["version_hash"] == pub["version_hash"]
            assert c.call("inspect_spg", {"package_name":"decision","mode":"raw"})["tables"]["functions"] == rows
            target = dict(package_name="decision", target="linux-x86_64", expected_version_hash=pub["version_hash"])
            for level in (0,3):
                built = c.call("build_package", dict(target, optimize=bool(level)))
                assert built["verification_status"] == "unchecked"
                if level == 0:
                    stale(c, target, built["build_inputs"], pins)
                native(root, built, level, backend)
            print(backend, pub["version_hash"], len(rows), "implementations O0/O3")


def stale(c, target, inputs, pins):
    assert inputs["imports"] == {} and not inputs.get("refinement_contexts")
    swapped = deepcopy(inputs)
    next(row for row in swapped["bindings"] if row["impl_hash"] == pins["route"])["impl_hash"] = pins["swapped"]
    for changes in [dict(expected_version_hash="0"*64), dict(expected_build_inputs=swapped),
                    dict(expected_build_inputs=dict(inputs, capability_graph_digest="c"*64)),
                    dict(expected_build_inputs=dict(inputs, refinement_contexts=["a"*64])),
                    dict(expected_imports={"missing:native_package":"b"*64})]:
        failure = c.call("build_package", {**target, **changes}, succeeds=False)
        assert failure["code"] == "MissingDependency", failure


def native(work, built, level, backend):
    aliases = "".join(f"use llmlang_native::{built['exports']['decision.'+key]} as {key};\n"
                      for key in FORMS)
    run_native_witness(work, built, level, backend, aliases + r"""
use std::cell::RefCell;
struct Token<'a>(u8, &'a RefCell<Vec<u8>>);
impl Drop for Token<'_> {
    fn drop(&mut self) { self.1.borrow_mut().push(self.0); }
}
fn main() {
    let outcomes = [Ok(true), Ok(false), Err(i32::MIN), Err(0), Err(i32::MAX)];
    for gate in [None, Some(false), Some(true)] {
        for a in outcomes {
            let expect = match a { Ok(true) => Some(true), Ok(false) => gate, Err(_) => None };
            assert_eq!(pick(a,gate), expect);
            assert_eq!(bound(a,gate), expect);
            assert_eq!(filter(a,gate), if gate == Some(false) { None } else { a.ok() });
            for b in outcomes {
                let base = a.and_then(|v| b.map(|_| v));
                let wanted = match gate { Some(true) => a, Some(false) => base, None => b };
                assert_eq!(route(gate,a,b), wanted);
                assert_eq!(swapped(gate,a,b), if gate == Some(false) { base } else { b });
            }
        }
    }
    let log = RefCell::new(Vec::new());
    for (failure, before, returned) in [
        (1, [3,2], 1), (2, [1,3], 2), (3, [2,1], 3), (0, [3,2], 1)
    ] {
        log.borrow_mut().clear();
        let input = |id| if id == failure { Err(Token(id, &log)) } else { Ok(Token(id, &log)) };
        let out = nested::<Token,Token>(input(1),input(2),input(3));
        assert_eq!(out.is_ok(), failure == 0);
        assert_eq!(*log.borrow(), before);
        drop(out);
        assert_eq!(*log.borrow(), [before[0],before[1],returned]);
    }
}
""")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(), Path(tmp))
