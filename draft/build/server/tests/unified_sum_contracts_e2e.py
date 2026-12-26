"""Ordinary scalar obligations over named, concrete sum control flow."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_cycle_e2e import create, publish, scope, session, verify
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

FLAG = '(choice: Option<Bool>, fallback: Bool) -> Bool'
FILTER = """{ match choice {
    Some(on) if on => return on,
    Some(off) => fallback,
    None => fallback,
} }"""
ROUTE = '(gate: Option<Bool>, outcome: "Result<Bool, I32>", fallback: Bool) -> Bool'
NESTED = """{ match gate {
    Some(enabled) => match outcome {
        Ok(value) if value => return value,
        Ok(other) => fallback,
        Err(reason) => fallback,
    },
    None => fallback,
} }"""
CODE = '(outcome: "Result<Bool, I32>", fallback: I32, alternate: I32) -> I32'
SELECT = '{ match outcome { Ok(value) => fallback, Err(reason) => alternate } }'
CHAIN = '(a: "Result<Bool, I32>", b: "Result<Bool, I32>", minimum: I32) -> "Result<Bool, I32>"'
PROPAGATE = '{ let kept = a?; b?; Ok(kept) }'
OPTION = "(gate: Option<Bool>, candidate: Option<Bool>, enabled: Bool) -> Option<Bool>"
OPTIONAL = """{ match gate {
    Some(keep) if keep => Some(candidate?),
    Some(other) => { candidate?; Some(enabled) },
    None => None,
} }"""
FORMS = {
    "optional": (OPTION, OPTIONAL, "enabled", "enabled"),
    "flag": (FLAG, FILTER, "fallback", "result"),
    "route": (ROUTE, NESTED, "fallback", "result"),
    "code": (CODE, SELECT, "fallback == alternate", "result == fallback"),
    "chain": (CHAIN, PROPAGATE, "minimum > 0", "minimum >= 1"),
}


def contract(key, pre, post):
    return dict(op="put_contract", id=key, rules=[dict(kind="requires", predicate=pre),
                                                   dict(kind="ensures", predicate=post)])


def form(package, key, sig, body, pre, post, public=None):
    f, api, link = public_function(package, key, sig, body)
    rules = [contract(key+"_rules", pre, post)]
    f["provided_contract"] = {"local":rules[0]["id"]}
    if public:
        rules.append(contract(key+"_public", *public))
    api["public_contract"] = {"local":rules[-1]["id"]}
    return [*rules, f, api, link]


def author(c, package):
    ws = create(c, package)
    ops = []
    for key, data in FORMS.items():
        ops.extend(form(package, key, *data))
    staged = apply(c, ws, "providers", ops)
    cold = verify(c, staged)
    assert cold["cache_stats"]["verdicts"]["misses"] > 0
    report = cold["report"]["report"]
    assert report["status"] == "VERIFIED" and not report["calls"]
    assert len(report["checks"]) == len(FORMS)
    assert all(check["body"] == check["refinement"] == "verified" for check in report["checks"])
    assert {v["implementation_hash"] for v in report["identities"].values()} == {
        staged["identities"][key] for key in FORMS}
    warm = verify(c, staged)
    assert warm["cache_stats"]["verdicts"]["hits"] > 0 and warm["cache_stats"]["verdicts"]["misses"] == 0
    pub = publish(c, staged)
    assert pub["cache_stats"]["verdicts"]["misses"] == 0
    print("verified", len(report["checks"]), "body/refinement pairs", report["boogie_source_sha256"])
    return staged["identities"], pub


def controls(c, original):
    rejected = [
        (FLAG, FILTER, "choice", "result"),
        (FLAG, FILTER, "fallback", "on"),
        (FLAG, FILTER, "fallback", "sum_0_tag"),
        (FLAG, FILTER, "result", "fallback"),
        (FLAG, FILTER, "fallback", "result", ("fallback", "sum_0_success")),
        (CHAIN, PROPAGATE, "minimum > 0", "result"),
        (CHAIN, PROPAGATE, "minimum > 0", "is_ok(result)"),
        (CHAIN, PROPAGATE.replace("b?;", "a?;"), "minimum > 0", "minimum >= 1"),
        (CODE, SELECT, "fallback", "result == 0"),
    ]
    ws = create(c, "refuse")
    for i, data in enumerate(rejected):
        fail = apply(c, ws, f"invalid{i}", form("refuse", "reject", *data), succeeds=False)
        assert fail["code"] == "ValidationFailed", fail
    assert c.call("inspect_workspace", {"workspace_id":ws["workspace_id"]})["revision"] == 0
    wrong = [
        (FLAG, FILTER.replace("Some(off) => fallback", "Some(off) => off"), "fallback", "result"),
        (ROUTE, NESTED.replace("Ok(other) => fallback", "Ok(other) => other"), "fallback", "result"),
        (CODE, SELECT.replace("=> alternate", "=> reason"), "fallback == alternate", "result == fallback"),
        (FLAG, FILTER, "True", "result"),
        (CHAIN, PROPAGATE, "minimum >= 0", "minimum >= 1"),
        (FLAG, FILTER, "fallback", "result", ("True", "result")),
        (OPTION, OPTIONAL, "True", "enabled"),
    ]
    for i, data in enumerate(wrong):
        # Warm provider verdicts must not authorize a changed body, required
        # domain or public contract. Check both preview and publication.
        key = ["flag", "route", "code", "flag", "chain", "flag", "optional"][i]
        edit = apply(c, create(c, "negative"), f"wrong{i}", form("negative", key, *data))
        ids = edit["identities"]
        assert (ids[key] == original[key]) == (i == 5)
        assert (ids[key+"_rules"] == original[key+"_rules"]) == (i not in (3, 4, 6))
        preview = c.call("verify_workspace", scope(edit))
        report = preview["report"]["report"]
        assert not preview["report"]["ok"] and report["status"] == "REJECTED", (i,report["status"])
        assert preview["cache_stats"]["verdicts"]["misses"] > 0
        if len(data) == 5:
            assert any(check["refinement"] == "error" for check in report["checks"])
        else:
            example = report["checks"][0]["body_counterexamples"][0]
            assert example["status"] == "confirmed-source", example
            if i == 0:
                assert example["arguments"] == {"fallback":True, "sum_0_tag":True, "sum_0_success":False}
            if i == 2:
                assert example["arguments"]["sum_0_error"] != example["arguments"]["fallback"]
        refused = c.call("commit_workspace", scope(edit), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused["code"]
    print("refused", len(rejected), "at apply,", len(wrong), "at verify and commit")


def native(work, built, level, backend):
    aliases = "".join(f"use llmlang_native::{built['exports']['claims.'+key]} as {key};\n"
                      for key in FORMS)
    run_native_witness(work, built, level, backend, aliases + r"""
fn main() {
    let outcomes = [Ok(false),Ok(true),Err(i32::MIN),Err(0),Err(i32::MAX)];
    for gate in [None,Some(false),Some(true)] {
        assert!(flag(gate,true));
        for candidate in [None,Some(false),Some(true)] {
            let expected = match gate {
                Some(true) => candidate,
                Some(false) => candidate.map(|_| true),
                None => None,
            };
            assert_eq!(optional(gate,candidate,true),expected);
        }
        for a in outcomes {
            assert!(route(gate,a,true));
        }
    }
    for a in outcomes {
        for n in [i32::MIN,0,i32::MAX] {
            assert_eq!(code(a,n,n), n);
        }
        for b in outcomes {
            assert_eq!(chain(a,b,1), a.and_then(|x| b.map(|_|x)));
        }
    }
}
""")


def exercise(binary, root):
    with session(binary, root/"author") as c:
        ids, pub = author(c,"claims")
        controls(c, ids)
        rows = c.call("inspect_spg", {"package_name":"claims","mode":"raw"})["tables"]["functions"]
        for key in FORMS:
            row = rows[ids[key]]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert row["providedContractHash"] == ids[key+"_rules"]
            assert ids[key] == digest("llmlang-implementation/v2", dict(
                function_signature_hash=row["functionSignatureHash"], body_hash=row["bodyHash"],
                provided_contract_hash=row["providedContractHash"]))
        reopened = c.call("open_workspace", {"package_name":"claims"})
        ops = []
        for key, (sig, _, pre, post) in FORMS.items():
            ops.extend(form("claims",key,sig,rows[ids[key]]["canonicalBody"],pre,post)[:2])
        replay = apply(c, reopened, "replay", ops)
        assert all(replay["identities"][key] == ids[key] for key in FORMS)
        assert publish(c, replay)["version_hash"] == pub["version_hash"]
        checkout = clean_git_package(root/"git",pub)
    for backend in ("file","sqlite"):
        with session(binary,root/backend,backend) as c:
            restored = c.call("import_package", {"path":str(checkout)})
            assert restored["version_hash"] == pub["version_hash"]
            assert c.call("inspect_spg", {"package_name":"claims","mode":"raw"})["tables"]["functions"] == rows
            ws = c.call("open_workspace", {"package_name":"claims"})
            report = verify(c, ws)["report"]["report"]
            assert report["status"] == "VERIFIED" and len(report["checks"]) == len(FORMS)
            assert all(item["body"] == item["refinement"] == "verified" for item in report["checks"])
            target = dict(package_name="claims", target="linux-x86_64", expected_version_hash=pub["version_hash"])
            for level in (0,3):
                built = c.call("build_package", dict(target, optimize=bool(level)))
                if level == 0:
                    stale = deepcopy(built["build_inputs"])
                    next(b for b in stale["bindings"] if b["impl_hash"] == ids["flag"])["impl_hash"] = ids["route"]
                    for change in [dict(expected_build_inputs=stale),dict(expected_version_hash="0"*64),
                                   dict(expected_imports={"missing:native_package":"a"*64})]:
                        err = c.call("build_package", {**target, **change}, succeeds=False)
                        assert err["code"] == "MissingDependency", err
                native(root, built, level, backend)
            print(backend,pub["version_hash"],len(rows),"O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(),Path(tmp))
