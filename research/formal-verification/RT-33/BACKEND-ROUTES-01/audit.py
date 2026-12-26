"""Independent archive checks. Never load or call the producer."""
from collections import Counter
from copy import deepcopy
from functools import lru_cache
from hashlib import sha256
import gzip
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("integer", HERE.parent / "BACKEND-INTEGER-REUSE-01/audit.py")
integer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(integer)
REG = "40bd03868774efe339db8f4b4808f915091c0705"
HISTORY = {"verification_runs", "verification_obligations"}
# Role groups for a successful base, excluding guard subchecks.
GROUPS = dict(portable=5, layout=1, call=2, record=2, floating=16, sequence=1, pointer=0,
              mutation=5, observation=4, composition=3, region=2, concurrency=2, stdlib=46)
# Surviving jobs from the prime, independently of the receipt file names.
# Unchanged provider, identity roles, compatibility, constructors and untouched methods.
PRESERVED = {"call-equiv": 1, "call-weak": 1, "floating-invalid": 2,
             "mutation-clear": 4, "observation-order": 3, "composition-lt": 1, "region-credit": 1}
BAD = {"portable-literal": "REJECTED", "portable-conditional": "UnsupportedProfile",
       "layout-wide": "REJECTED", "layout-portable": "UNSUPPORTED", "call-missing": "ERROR",
       "call-weak": "UNKNOWN", "record-wrong": "REJECTED", "floating-invalid": "REJECTED",
       "sequence-value": "UNKNOWN", "pointer-offset": "UNSUPPORTED", "mutation-clear": "REJECTED",
       "observation-order": "REJECTED", "composition-lt": "REJECTED", "region-credit": "REJECTED",
       "concurrency-relaxed": "REJECTED"}
GOOD_EDITS = {"call-equiv", "call-binding", "record-B"}
ROSTER = set(BAD) | GOOD_EDITS | {f"{k}-{v}" for k in GROUPS for v in ("base", "switch")}


def digest(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()).hexdigest()


def report(e):
    v = e["response"]
    return v.get("verification", v).get("report", {}).get("report", {})


def status(e):
    return report(e).get("status", e["response"].get("code"))


def check_ids(tables):
    for k, row in tables["verification_obligations"].items():
        snake = {re.sub("[A-Z]", lambda m: "_" + m[0].lower(), name): val
                 for name, val in row.items() if name != "obligationHash"}
        assert k == row["obligationHash"] == digest(["llmlang-verification-obligation/v1", snake]), row
    for k, row in tables["verification_runs"].items():
        assert row["obligationHash"] in tables["verification_obligations"]
        assert k == row["runId"] == digest(["llmlang-verification-run/v2", row["obligationHash"],
                                            row["status"], row["toolchainDigest"], row["checkedAt"]]), row


def check_receipts(rows):
    for path, row in rows.items():
        key = path.split("/")[-1]
        if "rawHex" in row:
            assert bytes.fromhex(row["rawHex"]) in (key.encode() + bytes(2), key.encode() + bytes(4))
            continue
        proof = row.get("rows", row.get("proof"))
        assert proof and row["digest"] == digest([key, proof]), path


def source(view):
    return {k: v for k, v in view["tables"].items() if k not in HISTORY}


def roles(r):
    return [row for name, entries in r.items() if name.endswith("_checks") and isinstance(entries, list)
            for row in entries]


def bindings(t, r):
    paired = {(x["contractHash"], x["ruleHash"]) for x in t["contract_rules"].values()}
    t = dict(t, contract_rules={x["ruleHash"]: x for x in t["contract_rules"].values()})
    for item in t["bindings"].values():
        assert item["implHash"] in t["functions"] and item["interfaceHash"] in t["interfaces"]
        assert t["interfaces"][item["interfaceHash"]]["publicContractHash"] in t["contracts"]
    for h, f in t["functions"].items():
        assert h == f["implHash"] and f["providedContractHash"] in t["contracts"]
    for row in roles(r):
        for key, table in (("implementation_hash", "functions"), ("contract_hash", "contracts"),
                           ("struct_impl_hash", "structures"), ("interface_hash", "interfaces"),
                           ("rule_hash", "contract_rules")):
            if row.get(key):
                assert row[key] in t[table], (key, row[key])
        if row.get("rule_hash") and row.get("contract_hash"):
            assert (row.get("call", row)["contract_hash"], row["rule_hash"]) in paired
        if row.get("kind") == "body_conformance":
            assert t["functions"][row["implementation_hash"]]["providedContractHash"] == row["contract_hash"]
        if row.get("interface_hash") and row.get("kind") == "public_refinement":
            assert t["interfaces"][row["interface_hash"]]["publicContractHash"] == row["contract_hash"]


@lru_cache(None)
def replay(tool, stream):
    result = subprocess.run([tool, "-smt2", "-in"], input=stream, capture_output=True, text=True, timeout=60)
    assert result.returncode == 0 and not result.stderr and "(error " not in result.stdout, result.stdout[-300:]
    answers = [s for s in result.stdout.splitlines() if s in ("sat", "unsat", "unknown")]
    assert len(answers) == stream.count("(check-sat") and "unknown" not in answers
    return answers


def queries(e, solver):
    out = []
    direct = 0
    for stream in e["toolInputs"]["smt2"]:
        answers = replay(solver, stream)
        if not answers:
            continue
        if ":boogie-vc-id" in stream:
            chunks = integer.selected_vcs(stream)
        else:
            direct += len(answers)
            chunks = {i: q for i, q in enumerate(stream.split("(reset)")) if "(check-sat" in q}
        for key, chunk in chunks.items():
            n = chunk.count("(check-sat")
            assert n
            query = re.sub(r"^\(set-option :timeout [0-9]+\)\n", "", chunk, flags=re.M)
            out.append((key if isinstance(key, str) else "direct", digest(query), tuple(answers[:n])))
            answers = answers[n:]
        assert not answers
    v = e["response"]
    stats = v.get("verification", v).get("cache_stats", {})
    if stats:
        assert stats["direct_z3_checks_started"] == direct
    return out


def check_track(track, solver, expected, prime=False):
    events = track["events"]
    offset = -2 if prime else -5
    assert [e["tool"] for e in events[offset:]] == (["inspect_spg", "verify_workspace"] if prime else
        ["inspect_spg", "verify_workspace", "verify_workspace", "inspect_spg", "commit_workspace"])
    view, first = events[offset:offset+2] if not prime else events[-2:]
    scope = first["request"]
    assert view["request"] == {"workspace_id": scope["workspace_id"]}
    before = view["response"]
    assert before["revision"] == scope["expected_revision"]
    check_receipts(track["before"])
    check_receipts(track["after"])
    assert track["before"].items() <= track["after"].items()
    for e in events[:offset]:
        assert not e["error"]
        queries(e, solver)
    assert status(first) == expected, (expected, status(first))
    for e in ([first] if prime else events[-4:-2]):
        assert status(e) == expected and e["request"] == scope
        reply = e["response"].get("verification", e["response"])
        if "workspace_id" in reply:
            assert (reply["workspace_id"], reply["revision"]) == (scope["workspace_id"], scope["expected_revision"])
    q = queries(first, solver)
    if prime:
        return before, q
    repeat, inspected, commit = events[-3:]
    after = inspected["response"]
    assert inspected["request"] == view["request"] and before["revision"] == after["revision"]
    assert source(before) == source(after)
    t = after["tables"]
    check_ids(t)
    bindings(t, report(first))
    assert commit["request"] == scope
    assert track["after"] == track["final"]
    for e in (first, repeat):
        ids = e["response"].get("run_ids", [])
        assert len(ids) == len(set(ids)) and set(ids) <= set(t["verification_runs"])
    if expected in ("VERIFIED", "PARTIALLY_VERIFIED"):
        assert not commit["error"] and commit["response"]["snapshot_id"]
        package = commit["package"]
        assert package["package.json"]["snapshot_id"] == commit["response"]["snapshot_id"]
        for table, rows in source(after).items():
            assert sorted(map(digest, rows.values())) == sorted(map(digest, package[table + ".json"])), table
        published = {name: {row[key]: row for row in package[name + ".json"]} for name, key in
                     [("verification_runs", "runId"), ("verification_obligations", "obligationHash")]}
        check_ids(published)
        assert t["verification_obligations"] == published["verification_obligations"]
        assert set(t["verification_runs"]) <= set(published["verification_runs"])
        assert commit["publishedRuns"] == [[row, published["verification_obligations"][row["obligationHash"]]]
                                           for row in package["verification_runs.json"]]
    else:
        assert commit["error"] and "package" not in commit and "package_path" not in commit["response"]
        assert commit["response"]["code"] in ("VerificationFailed", "UnsupportedProfile")
        assert status(commit) == expected
    rerun = queries(repeat, solver)
    assert rerun == queries(commit, solver)
    assert Counter(rerun) <= Counter(q)
    return after, q, rerun


def hits(e):
    v = e["response"]
    return v.get("verification", v).get("cache_stats", {}).get("verdicts", {}).get("hits", 0)


def boolean_replay(events, fresh, manifest):
    from base64 import b64decode
    import itertools
    forms = {
        "pairs_in_order(left, right)": (
            "(declare-const left_yields Bool)\n         (declare-const right_yields Bool)\n"
            "         (assert (or (not true)\n                     (not (= left_yields left_yields))\n"
            "                     (and left_yields right_yields (not true))))",
            2, lambda l, r: not True or l != l or (l and r and not True)),
        "first_iterator_event(value)": (
            "(declare-const yielded Bool)\n        (assert (or (and yielded (not yielded)) "
            "(and (not yielded) (not (not yielded)))))",
            1, lambda y: (y and not y) or (not y and not (not y))),
    }
    wire = "".join(fresh[-4]["toolInputs"]["smt2"])
    rows = [r for r in report(events[-4])["sequence_checks"] if "checked_certificate" in r]
    assert len(rows) == len(forms) and {r["predicate"] for r in rows} == set(forms)
    covered = []
    for row in rows:
        formula, arity, violation = forms[row["predicate"]]
        assert wire.count(formula + "\n(check-sat)") == 1
        key = digest(["llmlang-bool-enumeration/v1", manifest["language_version"],
                      manifest["language_component_registry_digest"], formula])
        assert key == row["history_query_digest"] == row["certificate_evidence"]["query_digest"]
        use = row["verification_run_reuse"]
        assert use["certificate_rechecked"] and use["solver_check_avoided"]
        run = events[-5]["response"]["tables"]["verification_runs"][use["run_id"]]
        assert run["obligationHash"] == use["obligation_hash"]
        payload = b64decode(row["checked_certificate"]["payload"], validate=True)
        assert not any(violation(*v) for v in itertools.product((False, True), repeat=arity))
        assert payload == key.encode() + bytes(2**arity)
        covered.append(wire.split(formula)[0].count("(check-sat"))
    return covered


def subjects(k, case, t, full):
    family, edit = k.split("-")
    events = case["fresh"]["events"]
    first = events[-4]
    r = report(first)
    wire = "".join(first["toolInputs"]["smt2"])
    bodies = "".join(x["canonicalBody"] for x in t["functions"].values())
    compact = re.sub(r"\s", "", bodies)
    if family in ("layout", "call") and edit != "missing":
        arm = family + "_" + ("base" if edit == "switch" else edit)
        src = next(iter(first["toolInputs"]["bpl"]), "")
        integer.check_subject({"transcript": events}, integer.PLAN["arms"][arm], arm, r, src, t)
    if family == "portable":
        dep = case["prime"]["events"][2]
        assert dep["response"]["snapshot_id"] == events[0]["response"]["snapshot_id"]
        pkg = dep["package"]
        assert {x["canonicalBody"] for x in pkg["functions.json"]} == {"{ return 37i32; }", "{ return 81i32; }"}
        assert {x["predicate"]["expression"] for x in pkg["contract_rules.json"]} == {
            "result == 37", "result == 81", "result >= 0"}
        assert {x["os"] for x in pkg["bindings.json"]} == {"macos", ""}
        if edit != "conditional":
            src, = [s for s in first["toolInputs"]["bpl"] if "body_portable_caller" in s]
            assert "result_value >= 0" in src and ("result_value == 37" in src) == (edit == "literal")
            assert all(x >= 0 for x in (37, 81)) and not all(x == 37 for x in (37, 81))
    if family == "record":
        tag = 2 if edit == "wrong" else 1
        assert "value:sample,tag:1u8" in compact
        assert wire.count("(define-fun record_actual_1 () Int 1)") == 2
        assert wire.count(f"(define-fun record_expected_1 () Int {tag})") == 2
        assert all(q[-1] == ("unsat" if tag == 1 else "sat",) for q in full) and len(full) == 2
    if family == "sequence":
        value = "7u8" if edit == "value" else "byte"
        assert f"dst[prefix]={value};" in compact
        assert "(store storage cursor " + value.removesuffix("u8") + ")" in wire
        assert len(full) == 1 and full[0][-1] == ("sat" if value == "7u8" else "unsat",)
    if family == "pointer":
        assert ("if!c_is_null(task){task}else{thread_slot}" in compact) == (edit != "offset")
        assert not full
    if family == "region":
        credit = 6 if edit == "credit" else 7
        assert f"draft.left.balance=6i64;draft.right.balance={credit}i64;" in compact
        assert (9 + 4 == 6 + credit) == (k not in BAD)
    if family == "mutation":
        assert ("self.balance=-1i64;" in compact) == (edit == "clear")
        assert len(r["state_mutation_checks"]) == 9
    if family == "observation":
        upper = 2 if edit == "order" else 1
        assert f"self.upper={upper}i64;call(" in compact and "self.lower=self.upper;" in compact
        assert (0 <= upper <= 1) == (k not in BAD)
    if family == "composition":
        assert sorted(x["predicate"]["state"]["binary"]["operator"] for x in t["contract_rules"].values()) == [
            "ge", "lt" if edit == "lt" else "ge"]
        assert full[-1][-1] == ("unsat" if edit == "lt" else "sat",)
    if family == "floating":
        assert len(r["floating_checks"]) == 16
        assert ("0.0f64" in compact) == (edit == "invalid")
        assert "4607182418800017408" in wire
        for row in r["floating_checks"]:
            if row.get("failed") == "callee-precondition":
                call = row["call"]
                assert call["arguments"]["value"]["bits"] == "0x4000000000000000"
                assert row["predicate"] == "bits(value) == 0x3ff0000000000000"
                assert call["callee_impl_hash"] in t["functions"]
    if family == "concurrency":
        assert ("Acquire" in bodies and "Release" in bodies) == (edit != "relaxed")
        allowed = {-1} | {2*x + y for x in (0, 1) for y in (0, 1) if edit == "relaxed" or not x or y}
        assert len(r["concurrency_checks"]) == 2 and not full
        for row in r["concurrency_checks"]:
            assert sorted(allowed) == row["possible_results"]
            for item in row["primitive_assumptions"]:
                assert any((item["implementation_hash"], item["contract_hash"], item["runtime_digest"]) ==
                           (b["implementation_hash"], b["primitive_contract_hash"], b["primitive_runtime_digest"])
                           for b in r["primitive_boundaries"])
    if family == "stdlib":
        assert len(r["syscall_checks"]) == 6 and len(r["generic_arithmetic_checks"]) == 6
        for row in r["syscall_checks"]:
            assert row["status"] == "PROVED_UNDER_ASSUMPTION" and row["predicate"] == "read_writes_prefix(dst)"
            for field in ("primitive_contract_hash", "errno_primitive_contract_hash", "syscall_contract_hash"):
                if field in row:
                    target = "syscall" if field.startswith("syscall") else "primitive"
                    assert row[field] in {b[target + "_contract_hash"] for b in r[target + "_boundaries"]}
    for e in (first, case["warm"]["events"][-4]):
        if e["toolInputs"]["bpl"] and "boogie_source_sha256" in report(e):
            assert report(e)["boogie_source_sha256"] in {sha256(s.encode()).hexdigest() for s in e["toolInputs"]["bpl"]}


def imported(data, seed, solver, directory):
    saved = json.load(gzip.open(directory / f"imported-{seed}.json.gz"))
    assert saved["registration"] == "d2c7d9bec78cf9fa50572e554d746e8303f3fb6a" and saved["seed"] == seed
    assert set(saved["cases"]) == {"sequence", "stdlib"}
    result = {}
    for name, entry in saved["cases"].items():
        producer = entry["producer"]
        events = entry["events"]
        standard = name == "stdlib"
        expected = "PARTIALLY_VERIFIED" if standard else "VERIFIED"
        view, full, repeat = check_track(producer, solver, expected)
        original = data["cases"][name + "-base"]["fresh"]["events"]
        assert not repeat and full == queries(original[-4], solver)
        package = producer["events"][-1]["package"]
        assert events[-7]["response"]["snapshot_id"] == package["package.json"]["snapshot_id"]
        assert events[-6]["request"]["snapshot_id"] == package["package.json"]["snapshot_id"]
        assert source(view) == source(events[-5]["response"]) == source(original[-2]["response"])
        t = events[-5]["response"]["tables"]
        check_ids(t)
        assert t["verification_runs"] == {r["runId"]: r for r in package["verification_runs.json"]}
        assert t["verification_obligations"] == view["tables"]["verification_obligations"]
        assert not entry["before"] and entry["after"] == entry["final"]
        check_receipts(entry["after"])
        first = events[-4]
        assert status(first) == status(events[-3]) == expected
        assert first["request"] == events[-3]["request"] == events[-1]["request"]
        stats = first["response"]["cache_stats"]["verification_runs"]
        assert not hits(first) and not stats["local_rows"]
        assert stats["package_rows"] == stats["certificates_rechecked"] == (2 if standard else 0)
        excluded = boolean_replay(events, original, view["manifest"]) if standard else []
        assert queries(first, solver) == [q for i, q in enumerate(full) if i not in excluded]
        assert not queries(events[-3], solver) and not queries(events[-1], solver)
        assert events[-1]["error"] and events[-1]["response"]["code"] == "Conflict"
        result[name] = {"checks": sum(len(q[2]) for q in full) - len(excluded),
                        "certificates": len(excluded), "commit": "Conflict"}
    return result


def semantic(value):
    if isinstance(value, list):
        return [semantic(x) for x in value]
    if isinstance(value, dict):
        return {k: semantic(v) for k, v in value.items() if k not in {
            "reused", "reused_procedures", "solver_check", "verification_run_reuse", "certificate_evidence"}}
    return value


def claim(r):
    return semantic({k: r[k] for k in r if k.endswith("_checks") and isinstance(r[k], list)
                     or k in ("checks", "identities", "calls", "contract_ir", "boogie_source_sha256",
                              "primitive_boundaries", "syscall_boundaries", "unsupported")})


def audit_case(k, case, a, c):
    family, edit = k.split("-")
    prime, fresh, warm = (case[x] for x in ("prime", "fresh", "warm"))
    good = "PARTIALLY_VERIFIED" if family in ("concurrency", "stdlib") else "VERIFIED"
    expected = BAD.get(k, good)
    solver = c if edit == "switch" else a
    old, prior = check_track(prime, a, good, True)
    new, full, residual = check_track(fresh, solver, expected)
    hot, actual, again = check_track(warm, solver, expected)
    assert source(new) == source(hot) and new["manifest"] == hot["manifest"]
    assert (source(old) == source(new)) == (edit in ("base", "switch", "missing"))
    assert hot["tables"]["verification_obligations"] == new["tables"]["verification_obligations"]
    assert prime["after"] == warm["before"]
    target = prime["after"] | fresh["after"]
    if k == "stdlib-switch":
        skipped = set(target) - set(warm["after"])
        assert len(skipped) == 2 and skipped <= set(fresh["after"])
        for key in skipped:
            assert target.pop(key)["proof"] == {"status": "VERIFIED"}
    assert warm["after"] == target
    overlap = set(prime["after"]) & set(fresh["after"])
    reused = PRESERVED.get(k, 0)
    if edit == "base" or k == "concurrency-switch":
        reused = GROUPS[family]
    setup = {"stdlib-switch": 2, "stdlib-base": 4}.get(k, 0)
    assert len(overlap) == reused + setup + (2 if k == "floating-base" else 0), (len(overlap), reused)
    assert hits(warm["events"][-4]) == reused, (hits(warm["events"][-4]), reused)
    assert claim(report(warm["events"][-4])) == claim(report(fresh["events"][-4]))
    for track in (fresh, warm):
        assert claim(report(track["events"][-4])) == claim(report(track["events"][-3]))
    subjects(k, case, new["tables"], full)
    assert again == residual
    # Positions in the frozen fresh job order, calibrated on development seed 37.
    # Each state mutation includes its entry and boundary checks.
    carry = {"call-equiv": [4, 5], "call-weak": [4, 5], "composition-lt": [1],
             "mutation-clear": [*range(5), *range(8, 14)], "observation-order": [0, 1, 6, 7],
             "region-credit": [0], "floating-invalid": [2, 3, 41, 42, 43]}
    if family == "stdlib":
        carry[k] = boolean_replay(warm["events"], fresh["events"], new["manifest"])
    omit = range(len(full)) if edit == "base" else carry.get(k, [])
    assert [q for i, q in enumerate(full) if i not in omit] == actual
    assert hits(fresh["events"][-4]) == 0
    repeat_hits = {"portable-literal": 1, "layout-wide": 1, "call-weak": 3, "composition-lt": 2,
                   "floating-invalid": 11, "mutation-clear": 4, "observation-order": 3, "region-credit": 1,
                   "call-equiv": 3}.get(k, 0 if k in BAD else GROUPS[family])
    for track in (fresh, warm):
        for index in (-3, -1):
            assert hits(track["events"][index]) == repeat_hits
    if k == "portable-base":
        prior = queries(prime["events"][2], a) + prior
    if edit == "base":
        assert not actual and Counter(full) == Counter(prior)
    elif reused or k == "stdlib-switch":
        assert Counter(actual) <= Counter(full)
    else:
        assert Counter(actual) == Counter(full)
    return dict(status=expected, hits=reused, retained=len(overlap), subject=digest(source(new)),
                obligations=digest(new["tables"]["verification_obligations"]),
                counts=[sum(len(q[2]) for q in qs) for qs in (actual, full, residual)],
                queryDigests=[digest(qs) for qs in (actual, full, residual)])


def audit(data, a, c):
    assert data["registration"] == REG and set(data["cases"]) == ROSTER
    assert data["tools"]["server"] == "5c21a78d87d34d4406019516a880c8c10c952f02ac57b234a0beb81aa93c3c51"
    for key, path in [("z3_a", a), ("z3_c", c)]:
        assert data["tools"][key] == integer.PLAN["tools"][key] == sha256(Path(path).read_bytes()).hexdigest()
    summary = {}
    for key, case in data["cases"].items():
        try:
            summary[key] = audit_case(key, case, a, c)
        except Exception:
            print(key, file=sys.stderr)
            raise
    return summary


def assemble(seed, directory=HERE):
    paths = {"cohort": REG, "dependencies": "dca15e94f29212a9efedce4858fb8d9a8878f19c",
             "recovery": "499ca023b9f09e05d764e91d700b00e3755d7a7d"}
    selected = {}
    for name, registration in paths.items():
        data = json.load(gzip.open(directory / f"{name}-{seed}.json.gz"))
        assert data["seed"] == seed and data["registration"] == registration
        roster = {"dependencies": ("portable", "concurrency"), "recovery": ("composition", "stdlib")}
        assert set(data["cases"]) == {k for k in ROSTER if name == "cohort" or k.split("-")[0] in roster[name]}
        if name == "cohort":
            combined = data
        assert data["tools"] == combined["tools"]
        for key in ("boogie", "boogie_driver"):
            assert data["tools"][key] == integer.PLAN["tools"][key]
        wrappers = {k: sha256(s.encode()).hexdigest() for k, s in data["wrappers"].items()}
        for k, case in data["cases"].items():
            if name == "cohort" and k.split("-")[0] in roster["dependencies"] + roster["recovery"]:
                continue
            assert k not in selected
            selected[k] = case
            for t, phase in case.items():
                mode = "C" if k.endswith("-switch") and t != "prime" else "A"
                version = "4.15.4" if mode == "C" else "4.13.3"
                for e in phase["events"]:
                    r = report(e)
                    if "tools" in r:
                        assert r["tools"]["Z3"]["executable_sha256"] == wrappers[mode]
                        assert version in r["tools"]["Z3"]["version"]
                        assert r["tools"]["Boogie"]["executable_sha256"] == wrappers["boogie"]
                    for n in ("state_solver", "floating_solver", "sequence_solver"):
                        if n in r:
                            assert r[n]["version"] == version
    combined["cases"] = selected
    return combined


def controls(data, a, c):
    def reject(key, alter):
        case = deepcopy(data["cases"][key])
        alter(case["warm"]["events"])
        try:
            audit_case(key, case, a, c)
        except (AssertionError, KeyError, ValueError):
            return
        raise AssertionError(key)
    reject("record-base", lambda e: e.pop(-3))
    reject("mutation-clear", lambda e: e.insert(-3, e[-4]))
    reject("region-credit", lambda e: e[-4]["request"].update(expected_revision=0))
    reject("record-wrong", lambda e: report(e[-4]).update(status="VERIFIED"))
    reject("sequence-value", lambda e: e[-4]["toolInputs"].update(smt2=[]))
    reject("observation-order", lambda e: e[-2]["response"]["tables"].update(functions={}))
    reject("stdlib-switch", lambda e: next(x for x in report(e[-4])["sequence_checks"]
           if "checked_certificate" in x)["checked_certificate"].update(payload="AAAA"))
    reject("call-equiv", lambda e: e[-1]["package"].update({"verification_runs.json": []}))


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    seed, a, c = sys.argv[1:4]
    data = assemble(seed, Path(sys.argv[4]) if len(sys.argv) > 4 else HERE)
    summary = audit(data, a, c)
    controls(data, a, c)
    imports = imported(data, seed, a, Path(sys.argv[4]) if len(sys.argv) > 4 else HERE)
    print(json.dumps({"imports": imports, "paired": summary}, indent=2, sort_keys=True))
