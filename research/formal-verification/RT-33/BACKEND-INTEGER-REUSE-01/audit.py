"""Check the ordinary matrix against separate finite arithmetic and ABI oracles."""

from collections import Counter
import ctypes
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
FIX = json.loads((HERE / "fixtures.json").read_bytes())
TRACKS = ("same_catalog", "fresh")
TYPES = {"U8": ctypes.c_uint8, "U16": ctypes.c_uint16, "U32": ctypes.c_uint32}
COUNTS = {
    "call_base": (4, 4), "call_equiv": (4, 6), "call_weak": (5, 7),
    "call_binding": (4, 4), "layout_base": (2, 2), "layout_wide": (3, 3),
    "layout_portable": (0, 0), "tool_b": (4, 4), "tool_c": (4, 4),
    "fixed_a": (0, 4), "fixed_b": (4, 4), "fixed_c": (4, 4),
}


def digest(data):
    return sha256(data).hexdigest()


def load(path):
    contents = Path(path).read_bytes()
    return json.loads(gzip.decompress(contents) if contents.startswith(b"\x1f\x8b") else contents)


def steps(track, name):
    return [e for e in track["transcript"] if e["tool"] == name]


def report(entry):
    reply = entry["response"]
    return reply.get("verification", reply)["report"]["report"]


def procedures(source):
    return {line.split("(", 1)[0].split()[1]: body for line, body in (
        (chunk.splitlines()[0], chunk) for chunk in re.split(r"(?=^procedure )", source, flags=re.M)[1:]
    )}


def logical_stream(entry):
    selected = [stream for stream in entry["toolInputs"]["smt2"] if "(check-sat)" in stream]
    assert len(selected) <= 1
    return selected[0] if selected else ""


def selected_vcs(stream):
    result = {}
    for chunk in stream.split("(set-info :boogie-vc-id ")[1:]:
        name, tail = chunk.split(")\n", 1)
        assert name not in result
        result[name] = tail.split("(reset)\n", 1)[0].strip()
    assert sum(v.count("(check-sat)") for v in result.values()) == stream.count("(check-sat)")
    return result


def replay(solver, stream):
    if not stream:
        return []
    completed = subprocess.run([solver, "-in", "-smt2"], input=stream, text=True, capture_output=True, timeout=30,
                               check=True)
    assert not completed.stderr and "(error " not in completed.stdout
    results = [line for line in completed.stdout.splitlines() if line in ("sat", "unsat", "unknown")]
    assert len(results) == stream.count("(check-sat)")
    return results


def contract_rules(table, pin):
    return {item["kind"]: item["predicate"]["expression"] for item in table["contract_rules"].values()
            if item["contractHash"] == pin}


def shape_size(fields):
    offsets = {"U8": 1, "U16": 2, "U32": 4}
    position = 0
    alignment = 1
    for item in fields:
        size = offsets[item["type"]]
        alignment = max(alignment, size)
        position = (position + size - 1) // size * size + size
    expected = (position + alignment - 1) // alignment * alignment

    class HostRecord(ctypes.Structure):
        _fields_ = [(item["name"], TYPES[item["type"]]) for item in fields]

    assert ctypes.sizeof(HostRecord) == expected
    return expected


def check_subject(track, arm, label, detailed, source, table):
    subject, = {binding["implHash"] for binding in table["bindings"].values()}
    function = table["functions"][subject]
    named = detailed.get("identities", {})
    caller_alias = next((key for key, row in named.items() if row["implementation_hash"] == subject), None)
    check = next((row for row in detailed["checks"] if row["function"] == caller_alias), None)
    body = function["canonicalBody"]
    provided = function["providedContractHash"]
    fixture = FIX[arm["family"]]
    assert contract_rules(table, provided) == fixture["provided"]
    inventory = table["verification_obligations"]
    proc = procedures(source) if source else {}
    if arm["family"] == "call":
        call, = detailed["calls"]
        callee = call["callee_impl_hash"]
        required = call["required_contract_hash"]
        assert call["caller_impl_hash"] == subject
        providers = table["functions"]
        assert providers[callee]["canonicalBody"] == fixture[arm["provider"]]["canonicalBody"]
        assert providers[callee]["providedContractHash"] == provided
        assert contract_rules(table, required) == fixture[arm["required"]]
        assert body == fixture["caller"]["canonicalBody"].replace("@callee@", callee).replace("@required@", required)
        edge, = [row for row in inventory.values() if row["kind"] == "call_compatibility"]
        assert (edge["callerImplHash"], edge["calleeImplHash"], edge["callerRequiredContractHash"]) == (
            subject, callee, required)
        permitted = {n: [r for r in range(256) if (r >= n if arm["required"] == "weak_required" else r == n + 1)]
                     for n in range(6)}
        assert all(n + 1 in values for n, values in permitted.items())
        weak = any(v != n + 1 for n, values in permitted.items() for v in values)
        assert weak == (label == "call_weak")
        provider_alias, = [key for key, row in named.items() if row["implementation_hash"] == callee and
                           row["required_or_public_contract_hash"] == required]
        callee_signature = "required_body_" + provider_alias
        expected_rule = {"provided": "result_value == (arg_0 + 1)", "same_required": "(arg_0 + 1) == result_value",
                         "weak_required": "result_value >= arg_0"}[arm["required"]]
        assert f"call tmp_0, tmp_1 := {callee_signature}(arg_0);" in proc[check["body_procedure"]]
        assert expected_rule in proc[callee_signature] and "arg_0 <= 5" in proc[callee_signature]
        assert "tmp_0" in proc["body_" + provider_alias] and "(arg_0 + 1)" in proc["body_" + provider_alias]
        if weak:
            assert not detailed.get("reused_obligations") or check["body_procedure"] not in check.get("reused_procedures", [])
            counterexample, = check["body_counterexamples"]
            n = counterexample["arguments"]["n"]
            assert n in permitted and n in permitted[n]
            assert counterexample["status"] == "unconfirmed" and counterexample["observed_outcome"] == {
                "error": None, "value": n + 1}
            assert check["body"] == "error"
        else:
            assert check["body"] == "verified"
        return {"subject": subject, "callee": callee, "required": required, "provided": provided,
                "callObligation": edge["obligationHash"], "abstractViolations": sum(len(v) - 1 for v in permitted.values())}
    structure, = table["structure_bindings"].values()
    struct = structure["structImplHash"]
    declaration = table["structures"][struct]["canonicalDeclaration"]
    fields = [{"name": x["name"], "type": x["kind"]["scalar"]} for x in declaration["fields"]]
    authored, = [op for edit in steps(track, "apply_change_set") for op in edit["request"]["operations"]
                 if op["op"] == "put_function"]
    assert fields == fixture[arm["fields"]] and authored["canonical_body"] == fixture["source"]["canonicalBody"]
    assert re.sub(r"\s+", "", body) == "{returnsize_of::<Record_" + struct + ">();}"
    assert (function["arch"], function["os"]) == (arm["arch"], arm["os"])
    size = shape_size(fields)
    if arm["arch"]:
        assert f"result_value := {size};" in proc[check["body_procedure"]]
        assert "result_value == 4" in proc[check["body_procedure"]]
        if size != 4:
            witness, = check["body_counterexamples"]
            assert witness["status"] == "confirmed-source" and witness["observed_outcome"] == {
                "error": None, "value": size}
    else:
        unsupported, = detailed["unsupported"]
        assert unsupported["kind"] == "platform_premise" and unsupported["platform_premise"] == "LinuxX86_64RecordLayout"
        assert unsupported["implementation_hash"] == subject
        assert not source
    return {"subject": subject, "layout": struct, "provided": provided, "hostSize": size}


def observed(track, label, arm, scope_label, solver, training_source=""):
    assert "captureError" not in track, track.get("captureError")
    first, second = steps(track, "verify_workspace")
    commit, = steps(track, "commit_workspace")
    assert first["request"] == second["request"] == commit["request"]
    after = steps(track, "inspect_spg")[-1]["response"]["tables"]
    detailed, repeated = report(first), report(second)
    want = {"call_weak": "UNKNOWN", "tool_c": "VERIFIED"}.get(label, arm["status"])
    assert detailed["status"] == repeated["status"] == want
    arm_publish = want == "VERIFIED"
    assert commit["error"] != arm_publish
    if commit["error"]:
        assert commit["response"]["code"] == "VerificationFailed" and report(commit)["status"] == want
    else:
        assert commit["response"]["package_path"] and commit["publishedRuns"]
        assert all(row["obligationHash"] == run["obligationHash"] for run, row in commit["publishedRuns"])
    count = COUNTS[label][TRACKS.index(scope_label)]
    sources = first["toolInputs"]["bpl"]
    assert len(sources) == int(bool(count))
    source = sources[0] if sources else training_source
    origin = check_subject(track, arm, label, detailed, source, after)
    if source:
        assert digest(source.encode()) == detailed["boogie_source_sha256"] == repeated["boogie_source_sha256"]
    if arm_publish:
        seen = {row["obligationHash"] for _, row in commit["publishedRuns"]}
        assert set(after["verification_obligations"]) <= seen
    actions = []
    for phase, entry in (("first", first), ("repeat", second), ("commit", commit)):
        stream = logical_stream(entry)
        results = replay(solver, stream)
        expected_count = count if phase == "first" else (2 if label in ("call_weak", "layout_wide") else 0)
        assert len(results) == expected_count, (label, scope_label, phase, results)
        assert Counter(results) == Counter({"unsat": len(results) - (label in ("call_weak", "layout_wide")),
                                           "sat": int(label in ("call_weak", "layout_wide"))})
        sources = entry["toolInputs"]["bpl"]
        assert len(sources) == bool(expected_count)
        if sources:
            assert sources == [source]
        at = 0
        for name, query in selected_vcs(stream).items():
            width = query.count("(check-sat)")
            solver_statuses = results[at:at + width]
            matched = next((row for row in detailed["checks"] if row["body_procedure"] == name), None)
            rejected = bool(matched and matched["body"] == "error")
            assert solver_statuses[0] == ("sat" if rejected else "unsat")
            at += width
        actions.append({"checks": len(results), "boogieRuns": len(sources), "replay": results})
    return {"status": want, "publish": arm_publish, "origin": origin, "actions": actions,
            "reuseOnFirst": detailed.get("reused_obligations", 0),
            "reuseOnRepeat": repeated.get("reused_obligations", 0),
            "obligations": sorted(after["verification_obligations"]),
            "sourceSha256": detailed.get("boogie_source_sha256"),
            "reportedZ3": detailed.get("tools", {}).get("Z3", {}).get("version")}, selected_vcs(logical_stream(first))


def main(path, solver):
    data = load(path)
    assert data["baseline"] == PLAN["baseline"]
    assert data["captureSha256"] == digest((HERE / "capture.py").read_bytes())
    assert data["protocolSha256"] == digest((HERE / "protocol.json").read_bytes())
    assert data["fixturesSha256"] == digest((HERE / "fixtures.json").read_bytes())
    assert data["arms"].keys() == PLAN["arms"].keys()
    assert all(digest(w["source"].encode()) == w["sha256"] for w in data["wrappers"].values())
    assert all(data["tools"][k] == PLAN["tools"][k] for k in data["tools"])
    outcome = {}
    for label in PLAN["order"]:
        arm = data["arms"][label]
        training_source = ""
        training = arm.get("training")
        if training is not None:
            baseline, = [entry for entry in training if entry["tool"] == "verify_workspace"]
            same_begin, _ = steps(arm["same_catalog"], "verify_workspace")
            assert baseline["request"] == same_begin["request"]
            assert report(baseline)["status"] == "VERIFIED" and report(baseline).get("reused_obligations", 0) == 0
            assert replay(solver, logical_stream(baseline)) == ["unsat"] * 4
            training_source, = baseline["toolInputs"]["bpl"]
        warm, warm_vc = observed(arm["same_catalog"], label, PLAN["arms"][label], TRACKS[0], solver, training_source)
        fresh, fresh_vc = observed(arm["fresh"], label, PLAN["arms"][label], TRACKS[1], solver)
        for field in ("sourceSha256", "status", "obligations", "origin", "reportedZ3", "publish"):
            assert warm[field] == fresh[field], (label, field)
        assert all(warm_vc[key] == fresh_vc[key] for key in warm_vc), label
        assert len(warm_vc) <= len(fresh_vc)
        omitted_checks = len(fresh_vc) - len(warm_vc)
        assert omitted_checks == warm["reuseOnFirst"] and fresh["reuseOnFirst"] == 0
        outcome[label] = {"seeded": warm, "fresh": fresh,
                          "matchedVcSha256": {key: digest(value.encode()) for key, value in warm_vc.items()}}
    base = outcome["call_base"]["fresh"]
    for label, field in (("call_equiv", "required"), ("call_weak", "required"), ("call_binding", "callee")):
        current = outcome[label]["fresh"]
        assert base["origin"][field] != current["origin"][field]
        assert base["origin"]["callObligation"] != current["origin"]["callObligation"]
        assert base["origin"]["provided"] == current["origin"]["provided"]
    for label in ("tool_b", "tool_c"):
        arm = outcome[label]["seeded"]
        assert all(arm[key] == base[key] for key in ("sourceSha256", "origin"))
        assert arm["obligations"] != base["obligations"]
    fixed_a = outcome["fixed_a"]["seeded"]
    for label in ("fixed_b", "fixed_c"):
        arm = outcome[label]["seeded"]
        assert all(arm[key] == fixed_a[key] for key in ("sourceSha256", "origin", "obligations"))
    assert outcome["fixed_b"]["seeded"]["reportedZ3"] == fixed_a["reportedZ3"]
    assert outcome["fixed_c"]["seeded"]["reportedZ3"] != fixed_a["reportedZ3"]
    first, changed = (outcome[label]["fresh"] for label in ("layout_base", "layout_wide"))
    assert first["origin"]["provided"] == changed["origin"]["provided"]
    assert first["origin"]["layout"] != changed["origin"]["layout"]
    assert first["obligations"] != changed["obligations"]
    print(json.dumps(outcome, indent=2, sort_keys=True))


if __name__ == "__main__":
    main(*sys.argv[1:])
