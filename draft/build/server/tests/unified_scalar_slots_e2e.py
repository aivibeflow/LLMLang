"""Ordinary scalar declaration and slot checks on both durable stores."""
from pathlib import Path
import sys

from mcp_e2e import local, scope
from unified_cycle_e2e import verify, publish
from unified_duplicates_e2e import create, session
from unified_scalar_predicates_e2e import counterexample
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

PAIR = "(x: I32, y: I32) -> I32"
MIXED = "(x: U32, tag: I32, y: U32) -> U32"
TARGET = dict(arch="x86_64", os="linux")
RULES = [dict(op="put_contract", id=slot, rules=[dict(kind="ensures", predicate="result == " + slot)])
         for slot in ("x", "y")]


def export(owner, name, body, post, sig=PAIR):
    fn, api, bind = public_function(owner, name, sig, "{ return " + body + "; }")
    if owner == "pairs" or body.startswith("pairs::"):
        fn.update(TARGET)
        bind.update(TARGET)
    return [dict(fn, provided_contract=local(post)), dict(api, public_contract=local(post)), bind]


def tables(c, name):
    return c.call("inspect_spg", dict(package_name=name, mode="raw"))["tables"]


def author(binary, root, store):
    with session(binary, root / ("author-" + store), store) as c:
        pick = export("pairs", "pick", "x", "x")
        wide = export("pairs", "wide", "x", "x", MIXED)
        provider = apply(c, create(c, "pairs"), "provider", [*RULES, *pick, *wide])
        verify(c, provider)
        pub = publish(c, provider)
        link = dict(op="put_import", type="native_package", library="pairs", version=pub["version_hash"])
        setup = [*RULES, link, pick[1], wide[1], *export("client", "second", "y", "y")]
        ws = apply(c, create(c, "client"), "setup", setup)
        ids = ws["identities"]
        direct = f'call("{ids["second"]}", "{ids["y"]}", y, x)'
        ws = apply(c, ws, "calls", [*RULES, *export("client", "direct", direct, "x"),
                                   *export("client", "reverse", "pairs::pick(y, x)", "y"),
                                   *export("client", "repeat", "pairs::pick(y, y)", "y"),
                                   *export("client", "mixed", "pairs::wide(y, tag, x)", "y", MIXED)])
        verify(c, ws)
        client = publish(c, ws)
        rows = tables(c, "client")
        for role, slots in {"direct": [1, 0], "reverse": [1, 0], "repeat": [1, 1], "mixed": [2, 1, 0]}.items():
            row = rows["functions"][ws["identities"][role]]
            call = row["semanticBody"]["body"]["statements"][0]["value"]
            assert call["arguments"] == [dict(kind="binding", id=i) for i in slots]
        result = [(p, clean_git_package(root / store / p["package_name"], p), tables(c, p["package_name"]))
                  for p in (pub, client)]
        bad = apply(c, create(c, "wrong"), "setup", [*RULES, link, pick[1]])
        bad = apply(c, bad, "false", [*RULES, *export("wrong", "false_result", "pairs::pick(y, x)", "x")])
        rejected = c.call("verify_workspace", scope(bad))["report"]
        assert not rejected["ok"] and rejected["code"] == "VerificationFailed", rejected
        example, = rejected["report"]["checks"][0]["body_counterexamples"]
        assert example["arguments"]["x"] != example["arguments"]["y"]
        assert rejected["report"]["status"] == "REJECTED" and example["status"] == "confirmed-contract"
        assert example["public_call"]["arguments"] == dict(x=example["arguments"]["y"], y=example["arguments"]["x"])
        assert example["contract_outcome"] == dict(value=example["arguments"]["y"], error=None)
        assert "observed_outcome" not in example
        failed = c.call("commit_workspace", scope(bad), succeeds=False)
        assert failed["code"] == "VerificationFailed"
        print(store, "imported false result", rejected["report"]["status"], example["status"], flush=True)
        bad = apply(c, create(c, "localwrong"), "provider",
                    [*RULES, *export("localwrong", "second", "y", "y")])
        assert bad["identities"]["second"] == ids["second"]
        bad = apply(c, bad, "caller", [*RULES, *export("localwrong", "wrong_result", direct, "y")])
        witness = counterexample(c, bad, "body-postcondition")
        assert witness["arguments"]["x"] != witness["arguments"]["y"]
        print(store, "direct false result", witness["status"], witness["arguments"], flush=True)
        return result


def replay(binary, root, store, publications):
    work = root / ("replay-" + store)
    with session(binary, work, store) as c:
        for pub, path, _ in publications:
            imported = c.call("import_package", dict(path=str(path)))
            assert imported["verification_status"] == "unchecked"
            assert all(imported[key] == pub[key] for key in ("version_hash", "imports"))
    with session(binary, work, store) as c:
        for pub, _, rows in publications:
            name = pub["package_name"]
            assert tables(c, name) == rows
            ws = c.call("open_workspace", dict(package_name=name))
            for _ in range(2):
                assert verify(c, ws)["report"]["report"]["status"] == "VERIFIED"
        request = dict(package_name=name, target="linux-x86_64", expected_version_hash=pub["version_hash"],
                       expected_imports=pub["imports"], optimize=False)
        built = c.call("build_package", request)
        exports = built["exports"]
        code = """extern crate llmlang_native as n;
fn main() {
    for (x,y) in [(i32::MIN,i32::MAX),(-1,0),(17,-23)] {
        assert_eq!(n::DIRECT(x,y).unwrap(), x);
        assert_eq!(n::REVERSE(x,y).unwrap(), y);
        assert_eq!(n::REPEAT(x,y).unwrap(), y);
        assert_eq!(n::MIXED(x as u32,-7,y as u32).unwrap(), y as u32);
    }
}"""
        for role in ("direct", "reverse", "repeat", "mixed"):
            code = code.replace(role.upper(), exports["client." + role])
        run_native_witness(work, built, 0, "slots", code)
        stale = dict(built["build_inputs"])
        stale["bindings"] = [dict(b, impl_hash="f" * 64) for b in stale["bindings"]]
        assert stale != built["build_inputs"]
        failure = c.call("build_package", dict(request, expected_build_inputs=stale), succeeds=False)
        assert failure["code"] == "MissingDependency"
        print(store, "stale provider", failure["code"], "source", built["build_inputs"]["generated_source_sha256"])
        return built["build_inputs"]


def records(publications):
    return [sorted((r["obligationHash"], r["status"], r["toolchainDigest"])
                   for r in t["verification_runs"].values()) for _, _, t in publications]


if __name__ == "__main__":
    binary, root = (Path(a).resolve() for a in sys.argv[1:])
    if not __debug__ or root.exists():
        raise SystemExit("requires assertions and fresh state")
    root.mkdir(parents=True)
    file = author(binary, root, "file")
    sqlite = author(binary, root, "sqlite")
    assert records(file) == records(sqlite)
    assert replay(binary, root, "file", sqlite) == replay(binary, root, "sqlite", file)
    for rows in records(file):
        assert rows and all(status == "VERIFIED" for _, status, _ in rows)
        print("fresh records", len(rows), "IDs", len({k for k, _, _ in rows}),
              "toolchains", sorted({t for _, _, t in rows}))
