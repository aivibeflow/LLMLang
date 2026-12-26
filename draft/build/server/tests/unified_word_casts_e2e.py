"""Grouped cast identity and portable public boundaries through ordinary MCP."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import scope
from unified_duplicates_e2e import create, session
from unified_selected_repin_e2e import RULE, stage_caller
from unified_size_spelling_e2e import apply, digest, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

PLAIN = dict(op="put_contract", id="plain", rules=[])
CASES = {
    "machine": ("U32", "UWord", "v as UWord"),
    "signed": ("IWord", "I64", "v as I64"),
    "length": ("UWord", "USize", "v as USize"),
    "small": ("U8", "USize", "v as USize"),
    "chain": ("U8", "USize", "(v as U32) as USize"),
    "twice": ("U8", "USize", "(v as USize) as USize"),
    "viaword": ("U32", "USize", "(v as UWord) as USize"),
}


def author(c, count, printed=None):
    package = "casts" + str(count)
    ops = [PLAIN]
    for key, (source, target, cast) in CASES.items():
        expr = "(" * count + cast + ")" * count
        body = printed[key]["canonicalBody"] if printed else f"{{ let x: {target} = {expr}; return x; }}"
        ops.extend(public_function(package, key, f"(v: {source}) -> {target}", body))
    staged = apply(c, create(c, package), "casts", ops)
    rows = c.call("inspect_spg", dict(workspace_id=staged["workspace_id"], mode="raw"))["tables"]["functions"]
    data = {k: rows[staged["identities"][k]] for k in CASES}
    for key, row in data.items():
        assert row["canonicalTextVersion"] == 1 and "let x" in row["canonicalBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert row["implHash"] == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"],
        })
        value = row["semanticBody"]["body"]["statements"][0]["initializer"]
        for _ in range(CASES[key][2].count(" as ")):
            assert value["kind"] == "integer_conversion"
            value = value["operand"]
        assert value == {"kind": "binding", "id": 0}
    assert len({data[k]["bodyHash"] for k in ("small", "chain", "twice")}) == 3
    return staged, data


def refusals(c):
    workspace = create(c, "invalid")
    for index, (target, expr) in enumerate([
        ("U64", "v as UWord"), ("U64", "(v as UWord)"), ("USize", "((v as UWord))"),
        ("UWord", "(v as USize)"), ("UWord", "(v as uword)"), ("USize", "(v as Usize)"),
        ("USize", "v as ISize"), ("UWord", "v as UWord::<U32>"), ("UWord", "(v)"),
        ("USize", "((v as U64))"),
    ]):
        body = f"{{ let x: {target} = {expr}; return x; }}"
        failed = apply(c, workspace, str(index), [PLAIN, function("bad", f"(v: U32) -> {target}", body)],
                       succeeds=False)
        assert failed["message"], expr
    assert c.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == 0


def boundary(c):
    ops = public_function("supply", "value", "() -> I32",
                          "{ let n: UWord = ((7u32 as UWord)); return n as I32; }")
    w = apply(c, create(c, "supply"), "provide", [dict(PLAIN, rules=RULE["rules"]), *ops])
    report = c.call("verify_workspace", scope(w))["report"]
    assert report["ok"] and len(report["report"]["word_checks"]) == 2
    pub = c.call("commit_workspace", scope(w))
    for name, minimum in (("reader", 0), ("stronger", 2)):
        # The body returns seven. Only the public lower bound of one is available.
        caller = stage_caller(c, name, [(pub, {})], minimum)
        result = c.call("verify_workspace", scope(caller))
        accepted = minimum == 0
        assert result["report"]["ok"] == accepted
        checks = result["dependency_upgrade"]["checks" if accepted else "failures"]
        assert checks
        functions = c.call("inspect_spg", dict(workspace_id=caller["workspace_id"], mode="raw"))["tables"]["functions"]
        required = functions[caller["identities"]["body0"]]["providedContractHash"]
        assert required != w["identities"]["plain"]
        for check in checks:
            assert check["candidate_version"] == pub["version_hash"]
            assert check["candidate_contract_hash"] == w["identities"]["plain"]
            assert check["required_contract_hash"] == required
            if accepted:
                assert check["impl_hash"] == w["identities"]["value"]
                assert check["implementation_proof"]["query_hash"] and not check["assumptions"]
        committed = c.call("commit_workspace", scope(caller), succeeds=accepted)
        if not accepted:
            assert committed["code"] == "VerificationFailed", committed
            continue
        args = dict(package_name=name, target="linux-x86_64", optimize=False)
        inputs = c.call("build_package", args)["build_inputs"]
        assert inputs["refinement_contexts"] and inputs["resolved_dependencies"], inputs.keys()
        for field in ("refinement_contexts", "resolved_dependencies", "bindings"):
            stale = deepcopy(inputs)
            stale[field] = []
            refused = c.call("build_package", dict(args, expected_build_inputs=stale), succeeds=False)
            assert refused["code"] == "MissingDependency" and "recorded build inputs" in refused["message"]


def run(binary, work, store):
    with session(binary, work / "author", store) as c:
        refusals(c)
        _, expected = author(c, 0)
        for count in (1, 3):
            staged, rows = author(c, count)
            assert expected == rows
        assert expected == author(c, 4, expected)[1]
        report = c.call("verify_workspace", scope(staged))["report"]
        assert report["ok"], report
        pub = c.call("commit_workspace", scope(staged))
        checkout = clean_git_package(work / "git", pub)
        boundary(c)
    with session(binary, work / "restored", store) as c:
        assert c.call("import_package", {"path": str(checkout)})["version_hash"] == pub["version_hash"]
        raw = c.call("inspect_spg", dict(package_name="casts3", mode="raw"))
        assert raw["tables"]["functions"] == {row["implHash"]: row for row in expected.values()}
    print(store, "grouped casts, exact identities, public refinement and Git passed")


if __name__ == "__main__":
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as directory:
            run(Path(sys.argv[1]).resolve(), Path(directory), backend)
