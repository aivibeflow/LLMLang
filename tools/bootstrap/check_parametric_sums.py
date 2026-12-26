"""ADR-046 generic sum providers through HTTP MCP, named archives and native clients."""
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from unified_cycle_e2e import create, publish, session, verify
from unified_first_block_e2e import package_tables
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
import regenerate_linux_io as io


FORMS = [
    ("error_option", "<T, E>(value: Result<T,E>) -> Option<E>", "{ match value { Ok(item) => None, Err(reason) => Some(reason) } }"),
    ("error_or", "<T, E>(value: Result<T,E>, fallback: E) -> E", "{ match value { Ok(item) => fallback, Err(reason) => reason } }"),
    ("or_result", "<T, E>(value: Result<T,E>, fallback: Result<T,E>) -> Result<T,E>", "{ match value { Ok(item) => Ok(item), Err(_) => fallback } }"),
    ("or_else", "<T>(value: Option<T>, fallback: T) -> T", "{ match value { Some(item) => item, None => fallback, } }"),
    ("empty", "<T>() -> Option<T>", "{ None }"),
    ("present", "<T>(value: T) -> Option<T>", "{ Some(value) }"),
    ("unwrap_or", "<T, E>(value: Result<T,E>, fallback: T) -> T", "{ match value { Ok(item) => item, Err(_) => fallback } }"),
    ("ok_or", "<T, E>(value: Option<T>, error: E) -> Result<T,E>", "{ match value { Some(item) => Ok(item), None => Err(error) } }"),
    ("success", "<T, E>(value: T) -> Result<T,E>", "{ Ok(value) }"),
    ("failure", "<T, E>(error: E) -> Result<T,E>", "{ Err(error) }"),
    ("or_option", "<T>(value: Option<T>, fallback: Option<T>) -> Option<T>", "{ match value { Some(item) => Some(item), None => fallback } }"),
]


def vectors():
    """Independent semantic trees in binder order, before hashing."""
    def tagged(tag, arg):
        return dict(kind=tag, operand=binding(arg))

    def returned(value):
        return [dict(kind="return", value=value)]

    def match(hit, miss, result=False, capture=False):
        tag = "ok" if result else "some"
        fallback = dict(kind="none")
        if result:
            fallback = dict(kind="err", payload=binding(3) if capture else dict(kind="wildcard"))
        return [dict(kind="match", scrutinee=binding(0), arms=[
            dict(pattern=dict(kind=tag, payload=binding(2)), statements=returned(hit)),
            dict(pattern=fallback, statements=returned(miss)),
        ])]

    option, result = "Option<T>", "Result<T, U>"
    rows = {
        "or_else": ([option, "T"], "T", match(binding(2), binding(1))),
        "empty": ([], option, returned(dict(kind="none", payload="T"))),
        "present": (["T"], option, returned(tagged("some", 0))),
        "unwrap_or": ([result, "T"], "T", match(binding(2), binding(1), True)),
        "ok_or": ([option, "U"], result, match(tagged("ok", 2), tagged("err", 1))),
        "success": (["T"], result, returned(tagged("ok", 0))),
        "failure": (["U"], result, returned(tagged("err", 0))),
        "or_option": ([option, option], option, match(tagged("some", 2), binding(1))),
        "error_or": ([result, "U"], "U", match(binding(1), binding(3), True, True)),
        "or_result": ([result, result], result, match(tagged("ok", 2), binding(1), True)),
    }
    error = match(dict(kind="none", payload="U"), tagged("some", 2), True, True)
    # Only one parameter precedes the two different pattern bindings.
    for i, arm in enumerate(error[0]["arms"], 1):
        arm["pattern"]["payload"] = binding(i)
    rows["error_option"] = ([result], "Option<U>", error)
    return {name: dict(encoding_version=1, body=dict(parameters=p, result=r, statements=s))
            for name, (p, r, s) in rows.items()}


def witness(work, built, level):
    source = "".join(f"use restored::{built['exports']['options.' + key]} as {key};\n"
                     for key in vectors()) + """
use std::cell::Cell;
struct Token<'a>(u32, &'a Cell<u32>);
impl Drop for Token<'_> {
    fn drop(&mut self) {
        assert_eq!(self.1.get() & self.0, 0);
        self.1.set(self.1.get() | self.0);
    }
}
fn main() {
    for n in [i64::MIN, -1, 0, 1, i64::MAX] {
        for opt in [None, Some(n)] {
            assert_eq!(or_else::<i64>(opt, 5), opt.unwrap_or(5));
            assert_eq!(or_option::<i64>(opt, Some(3)), opt.or(Some(3)));
            assert_eq!(ok_or::<i64,u8>(opt, 7), opt.ok_or(7));
        }
        for res in [Ok(n), Err(7u8)] {
            assert_eq!(error_or::<i64,u8>(res, 6), res.err().unwrap_or(6));
            assert_eq!(error_option::<i64,u8>(res), res.err());
            assert_eq!(unwrap_or::<i64,u8>(res, 9), res.unwrap_or(9));
            assert_eq!(or_result::<i64,u8>(res, Ok(9)), res.or(Ok(9)));
        }
    }
    let drops = Cell::new(0);
    let token = |n| Token(n, &drops);
    let out = or_else::<Token>(present::<Token>(token(1)), token(2));
    assert_eq!((out.0,drops.get()), (1,2));
    drop(out);
    drop(or_else::<Token>(empty::<Token>(), token(4)));
    let error = failure::<Token,Token>(token(8));
    let out = error_option::<Token,Token>(error).unwrap();
    assert_eq!((out.0,drops.get()), (8,7));
    drop(out);
    let res = success::<Token,Token>(token(16));
    drop(unwrap_or::<Token,Token>(res, token(32)));
    assert_eq!(drops.get(), 63);
}
"""
    subprocess.run([io.compile_witness(work, built, level, "options", source)], check=True, timeout=30)


def operations(name, signature, body):
    author = io.linux_function if name == "error_or" else public_function
    return author("options", name, signature, body)


def controls(client, ws):
    cases = [
        ("or_else", "None => fallback", "None => item", "live slot"),
        ("or_else", "Some(item)", "Some(ref item)", "exhaustive"),
        ("or_else", "Some(item)", "Some(item) if true", "exhaustive"),
        ("or_option", "None => fallback", "None => value", "live slot"),
        ("ok_or", "Err(error)", "Ok(error)", "exact payload"),
        ("error_or", "=> fallback", "=> reason", "live slot"),
        ("error_or", "Err(reason)", "Err(mut reason)", "exhaustive"),
        ("success", "Ok(value)", "Ok(&value)", "by-value"),
        ("success", "Ok(value)", "Err(value)", "exact payload"),
        ("present", "Some(value)", "unsafe { Some(value) }", "by-value"),
        ("present", "Some(value)", "Some(value + value)", "by-value"),
        ("empty", "None", "options::empty()", "exact generic sum constructor"),
        ("empty", "None", "options::empty::<_>()", "exact generic sum constructor"),
        ("or_else", "item", "None", "shadowed"),
    ]
    for i, (key, old, new, message) in enumerate(cases):
        _, sig, text = next(row for row in FORMS if row[0] == key)
        assert old in text
        ops = operations(key, sig, text.replace(old, new))
        rejection = apply(client, ws, f"bad{i}", [io.PLAIN, *ops], succeeds=False)
        assert rejection["code"] == "ValidationFailed" and message in rejection["message"], (i, rejection)
    bad_signatures = [
        ("<T>(value: T) -> Option<T> effects(suspends)", "stackful suspension"),
        ("<T>(value: Shared<T>) -> Option<T>", "does not admit the Option<T> type"),
        ("<T>(value: T) -> Option<U>", "does not admit the Option<U> type"),
        ("<USize>(value: USize) -> Option<USize>", "cannot shadow USize"),
    ]
    for i, (sig, message) in enumerate(bad_signatures):
        ops = operations("present", sig, "{ Some(value) }")
        rejection = apply(client, ws, f"signature{i}", [io.PLAIN, *ops], succeeds=False)
        assert rejection["code"] == "InvalidArguments" and message in rejection["message"], rejection
    wrong = operations(*next(row for row in FORMS if row[0] == "error_or"))
    wrong[-1]["arch"] = "aarch64"
    rejection = apply(client, ws, "scope", [io.PLAIN, *wrong], succeeds=False)
    assert rejection["code"] == "ValidationFailed" and "must preserve function" in rejection["message"]
    strict = dict(io.PLAIN, rules=[dict(kind="ensures", predicate="result == 0")])
    rejected = apply(client, ws, "post", [strict, *operations(*next(row for row in FORMS if row[0] == "or_else"))], succeeds=False)
    assert "empty provided contract" in rejected["message"], rejected


def run(server, work, store, rename):
    work.mkdir()
    with session(server, work / "author", store) as client:
        ws = create(client, "options")
        controls(client, ws)
        ops = [dict(op="set_version", version="1", expected_version=None), io.PLAIN]
        for key, sig, text in FORMS:
            if rename:
                text = text.replace("item", "payload").replace("reason", "problem")
                if key == "present":
                    sig = sig.replace("T", "Element")
            ops.extend(operations(key, sig, text))
        change = apply(client, ws, "providers", ops)
        ids = change["identities"]
        verified = verify(client, change)
        assert verified["cache_stats"]["certificates"] == {"generated": 0, "replayed": 0}
        publication = publish(client, change)
        path = clean_git_package(work, publication)
        tables = package_tables(client, "options")
        reopened = client.call("open_workspace", {"package_name": "options"})
        _, sig, text = next(row for row in FORMS if row[0] == "or_else")
        other = text if rename else text.replace("item", "payload")
        alias = apply(client, reopened, "rename", [io.PLAIN, operations("or_else", sig, other)[0]])
        assert alias["identities"]["or_else"] == ids["or_else"]
        assert alias["diagnostics"][0]["candidates"][0]["exact_identity"]
        assert package_tables(client, "options") == tables
    with session(server, work / "cold", store) as client:
        restored = client.call("import_package", {"path": str(path)})
        assert restored["version_hash"] == publication["version_hash"]
        assert tables == package_tables(client, "options")
        graph = client.call("inspect_spg", dict(package_name="options", include_record_graph=True))
        inline = client.call("inspect_spg", dict(package_name="options", mode="inline", table="functions"))
        assert graph["record_graph"]["edges"] and graph["call_graph"] == inline["call_graph"]
        built = io.build(client, publication, rename)
        stale = client.call("build_package", dict(package_name="options", target="linux-x86_64",
                            optimize=rename, expected_version_hash="0"*64, expected_imports={}), succeeds=False)
        assert stale["code"] == "MissingDependency" and "recorded build inputs no longer match" in stale["message"], stale
        assert built["verification_status"] == "unchecked"
        inputs = built["build_inputs"]
        check_source_identities(tables, inputs, archived_function_rows(path))
        assert {row["impl_hash"] for row in inputs["bindings"]} == {ids[key] for key in vectors()}
        rows = {}
        for key, expected in vectors().items():
            row = tables["functions"][ids[key]]
            typed = inline["tables"]["functions"][ids[key]]
            assert typed["canonical_body"] == expected
            assert typed["named_text"]["text"] == row["canonicalBody"]
            assert typed["named_text"]["scalar_signature"] == typed["function_signature"]["text"]
            assert row["semanticBody"] == expected, (key, row["semanticBody"])
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected)
            rows[key] = row
        witness(work, built, "O3" if rename else "O0")
        print(store, publication["version_hash"], len(rows))
        return rows


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as root:
        server = Path(sys.argv[1]).resolve()
        first = run(server, Path(root) / "original", "file", False)
        second = run(server, Path(root) / "renamed", "sqlite", True)
        for key, row in first.items():
            other = second[key]
            assert row["bodyHash"] == other["bodyHash"]
            assert (row["implHash"] == other["implHash"]) == (key != "present")
            assert row["canonicalBody"].replace("item", "payload").replace("reason", "problem") == other["canonicalBody"]
