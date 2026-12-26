"""Check exact finite guards under existing necessary length conditions."""
from concurrent.futures import ThreadPoolExecutor
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys

from check_literal_c_str import group, io, verify, publish, check_digest, compile_rust

NAME = "bounded"
SIG = "(bytes: ByteSlice) -> Bool"
BODY = "{ if slice::len(bytes) != 64 { return false; } match slice::as_c_str(bytes) { Some(_) => true, None => false, } }"
RULE = "reject_unless(n0 == 64)"
RANGE = "reject_unless(1 <= n0 <= 64)"


def ops(sig=SIG, text=BODY, predicate=RULE):
    contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)])
    return [contract, *io.public_function(NAME, "test", sig, text)]


def controls(c, ws, width):
    errors = {}
    for key, args in {
        "wrong_type": dict(sig="(bytes: U64) -> Bool"),
        "wrong_result": dict(sig="(bytes: ByteSlice) -> U64"),
        "short": dict(text=BODY.replace("64", "63")),
        "long": dict(text=BODY.replace("64", "65")),
        "empty": dict(text=BODY.replace("64", "0")),
        "guard": dict(text=BODY.replace("!=", "==")),
        "early_success": dict(text=BODY.replace("return false", "return true")),
        "slice": dict(text=BODY.replace("as_c_str(bytes)", "as_c_str(&bytes[..63])")),
        "other": dict(text=BODY.replace("as_c_str(bytes)", "as_c_str(other)")),
        "escape": dict(text=BODY.replace("Some(_) => true", "Some(view) => retain(view)")),
        "alias": dict(text=BODY.replace("match", "mutate(&mut bytes); match")),
        "ownership": dict(text=BODY.replace("slice::as_c_str", "stdlib::cstring_from_bytes")),
        "false": dict(text=BODY.replace("None => false", "None => true")),
        "opaque": dict(text=BODY.replace("match", "callback(); match")),
        "changed_rule": dict(predicate="reject_unless(n0 == 40)"),
        "stronger": dict(predicate="result"),
        "utf8": dict(predicate="utf8_bytes()"),
    }.items():
        error = io.apply(c, ws, key, ops(**args), succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments", "InvalidRequest"), error
        errors[key] = error["code"]
    if width != 64:
        text = BODY.replace("64", str(width))
        for key, bad, predicate in (
            ("stronger_length", text, RULE),
            ("unsupported_guard", BODY.replace("64", "7"), RANGE),
            ("wrong_operand", text.replace("as_c_str(bytes)", "as_c_str(other)"), RANGE),
            ("escape_finite", text.replace("Some(_) => true", "Some(s) => save(s)"), RANGE),
            ("false_nul", text.replace("None => false", "None => true"), RANGE),
        ):
            error = io.apply(c, ws, key, ops(text=bad, predicate=predicate), succeeds=False)
            assert error["code"] == "ValidationFailed", error
            errors[key] = error["code"]
    assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == 0
    return errors


def proof(c, ws, pin, contract, rule):
    result = verify(c, ws)
    report = result["report"]["report"]
    assert report["status"] == "VERIFIED" and not report.get("calls", [])
    checks = report["sequence_checks"]
    assert len(checks) == 2 and {q["kind"] for q in checks} == {"body_conformance", "public_refinement"}
    assert all(q["contract_hash"] == contract for q in checks)
    assert all(q["implementation_hash"] == pin and q["predicate"] == rule
               and q["status"] == "VERIFIED" for q in checks)
    query, = {q["history_query_digest"] for q in checks if "history_query_digest" in q}
    return dict(query=query, solver_checks=sum(q["solver_check"] for q in checks), cache=result["cache_stats"])


def history(tables, pin, contract):
    rows = tables["verification_obligations"]
    assert Counter(r["kind"] for r in rows.values()) == {"body_conformance": 2, "public_refinement": 1}
    for key, row in rows.items():
        assert pin == row["callerImplHash"] and key == row["obligationHash"]
        fields = dict(caller_impl_hash=pin, kind=row["kind"], verification_context_hash=row["verificationContextHash"])
        if row["kind"] == "public_refinement":
            assert contract == row["publicContractHash"]
            fields["public_contract_hash"] = contract
        check_digest("llmlang-verification-obligation/v1", dict(fields, query_hash=key))
    runs = tables["verification_runs"]
    assert all(key == r["runId"] and r["status"] == "VERIFIED" for key, r in runs.items())
    counts = Counter(r["obligationHash"] for r in runs.values())
    assert set(counts) == set(rows)
    return dict(obligations=rows, run_counts=counts)


def native(c, pub, tables, work, pin, level, width):
    built = io.build(c, pub, bool(level))
    assert built["verification_status"] == "unchecked"
    inputs = built["build_inputs"]
    group.check_source_identities(tables, inputs, group.archived_function_rows(pub["package_path"]))
    if not level:
        stale = deepcopy(inputs)
        binding, = [b for b in stale["bindings"] if b["impl_hash"] == pin]
        binding["impl_hash"] = "0" * 64
        group.search.active.catalog.refuse(c, pub, expected_build_inputs=stale)
    symbol = built["exports"][NAME + ".test"]
    assert symbol == "llmlang_source_" + pin
    driver = work / f"driver{level}.rs"
    driver.write_text(f"const WIDTH: usize = {width};\nuse llmlang_native::{symbol} as test;\n"
                      + Path(__file__).with_name("bounded_c_str.rs").read_text())
    exe = work / f"driver{level}"
    compile_rust(work, level, driver, exe, "--extern", "llmlang_native=" + built["artifact"])
    count = subprocess.check_output([exe], timeout=10)
    return dict(status="unchecked", cases=int(count), allocator_events=0)


def run(server, base, store, width=64):
    rule = RULE if width == 64 else RANGE
    source = BODY.replace("64", str(width))
    work = base / store
    with group.session(server, work, store, request_timeout=300) as c:
        ws = io.create(c, NAME)
        errors = controls(c, ws, width)
        edit = io.apply(c, ws, "valid", ops(text=source, predicate=rule))
        pin = edit["identities"]["test"]
        contract = edit["identities"]["plain"]
        cold = proof(c, edit, pin, contract, rule)
        warm = proof(c, edit, pin, contract, rule)
        pub = publish(c, edit)
        assert not pub["imports"]
        published = group.package_tables(c, NAME)
        receipts = history(published, pin, contract)
        clean = io.clean_git_package(work / "clean", pub)
    with group.session(server, base / (store + "-clean"), store, request_timeout=300) as c:
        restored = c.call("import_package", {"path": str(clean)})
        assert restored["version_hash"] == pub["version_hash"]
        reopened = c.call("open_workspace", {"package_name": NAME})
        fresh = proof(c, reopened, pin, contract, rule)
        assert cold["query"] == warm["query"] == fresh["query"]
        for result, expected in ((cold, 1), (warm, 0), (fresh, 1)):
            assert result["cache"]["direct_z3_checks_started"] == result["solver_checks"] == expected
        assert warm["cache"]["verification_runs"]["solver_checks_avoided"] == 1
        assert fresh["cache"]["verification_runs"]["package_solver_checks_avoided"] == 0
        tables = group.package_tables(c, NAME)
        for table in ("verification_runs", "verification_obligations", "functions", "bindings"):
            assert tables[table] == published[table]
        row = tables["functions"][pin]
        assert row["canonicalBody"] == source and row["arch"] == row["os"] == ""
        assert row["providedContractHash"] == contract
        guard, tail = row["semanticBody"]["body"]["statements"]
        assert guard["condition"]["left"]["operand"] == dict(kind="binding", id=0)
        assert guard["condition"]["right"] == dict(kind="integer", ty="usize", value=str(width))
        assert tail == dict(kind="return", value=dict(kind="shared_c_str_match", binding=0))
        again = ops(text=source.replace("match ", "match   "))[1]
        again["provided_contract"] = contract
        repeat = io.apply(c, reopened, "format", [again])
        assert repeat["identities"]["test"] == pin
        observed = {str(i): native(c, dict(pub, package_path=clean), tables, work, pin, i, width) for i in (0, 3)}
        print(store, pub["version_hash"], cold["solver_checks"], warm["solver_checks"], fresh["solver_checks"])
        return dict(version=pub["version_hash"], row=row, rule=rule, receipts=receipts, controls=errors,
                    native=observed, cold=cold, warm=warm, recovery=fresh)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    server, base = Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve()
    base.mkdir(parents=True)
    results = {}
    widths = (1, 8, 16, 64) if sys.argv[3:] == ["--finite"] else (64,)
    with ThreadPoolExecutor(2) as pool:
        for width in widths:
            folder = base / str(width)
            file, sqlite = pool.map(lambda store: run(server, folder, store, width), ("file", "sqlite"))
            assert file == sqlite
            results[str(width)] = file
    assert len({r["row"]["implHash"] for r in results.values()}) == len(widths)
    assert len({r["cold"]["query"] for r in results.values()}) == len(widths)
    if len(widths) > 1:
        prior = group.DRAFT / "reports/implementation-074-bounded-c-str.json"
        assert results["64"] == json.loads(prior.read_bytes())
        (base / "finite.json").write_text(json.dumps(results, sort_keys=True, indent=2) + "\n")
    (base / "bounded.json").write_text(json.dumps(results["64"], sort_keys=True, indent=2) + "\n")
