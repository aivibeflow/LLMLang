"""Cross-check the archived c3 residual observations without authoring new subjects."""
from collections import Counter
import gzip
import itertools
import json
from pathlib import Path
import re
import sys


def need(condition, msg):
    if not condition:
        raise ValueError(msg)


def cleanup_predicate(events, marker):
    reads, releases = Counter(), Counter()
    ordered = True
    for tag in events[:events.index(marker)]:
        if 100 <= tag <= 102:
            reads[tag - 100] += 1
        if 200 <= tag <= 202:
            key = tag - 200
            releases[key] += 1
            ordered &= reads[key] >= releases[key]
    return ordered and reads == releases and all(v == 1 for v in releases.values())


def compare_cleanup(data):
    answer = {}
    for subject in ("reference", "deferred"):
        row = data[subject]
        need(row["formal_status"] == "ASSUMPTIONS_RECORDED", (subject, "expected archived formal status"))
        need({(k["primitive"], k["status"]) for k in row["primitive_boundaries"]} == {("c_import", "ASSUMED")},
             (subject, "primitive boundary does not match"))
        ran, inner_failed, outer_failed = set(), [], []
        for record in row["process_cases"]:
            case = record["case"]["id"]
            m = re.fullmatch(r"cleanup-([0-3])-([01])",case)
            need(m and case not in ran, (subject, case, "unexpected or duplicate case"))
            n, failed = map(int, m.groups())
            ran.add(case)
            obs = record["observed"]
            need(record["status"] == "PASSED" and obs["stderr"] == "" and obs["exit"] == 17 * failed,
                 (subject, case, "unexpected native outcome"))
            need(record["implementation_hash"] == row["pins"]["main"]["implementation"]
                 and record["contract_hash"] == row["pins"]["process_contract"],
                 (subject, case, "wrong retained process subject"))
            lines = bytes.fromhex(obs["stdout"]).decode("ascii").splitlines()
            need(all(re.fullmatch(r"(?:e|live):[0-9]+", s) for s in lines), (subject, case, "unknown observation line"))
            events = [int(s[2:]) for s in lines if s.startswith("e:")]
            need([x for x in events if 100 <= x <= 102] == list(range(100, 100+n)),
                 (subject, case, "observed acquisition roster changed"))
            need(events.count(950) == events.count(960) == 1 and events.index(950) < events.index(960),
                 (subject, case, "wrong boundary"))
            if not cleanup_predicate(events, 950):
                inner_failed.append(case)
            if not cleanup_predicate(events, 960):
                outer_failed.append(case)
        need(ran == {f"cleanup-{n}-{f}" for n, f in itertools.product(range(4), range(2))},
             (subject, "unexercised native input"))
        want = [f"cleanup-{n}-1" for n in range(1,4)] if subject == "deferred" else []
        need(sorted(inner_failed) == want and not outer_failed, (subject, "O1 independent expectation disagrees"))
        answer[subject] = {"cases": len(ran), "inner_failures": sorted(inner_failed), "outer_failures": outer_failed}
    return answer


def compare_index(data, bodies):
    summary = {}
    variants = ["direct_reference", "direct_alternative", "direct_shifted"]
    for name in variants:
        row = data["direct_proofs"][name]
        need(row["body"] == bodies[name]["canonicalBody"], (name, "wrong stored subject"))
        report = row["report"]["report"]
        need(report["status"] == "UNSUPPORTED" and not row["report"]["ok"] and row["gate"] == "VerificationFailed",
             (name, "historical role or gate changed"))
        need(not report["checks"] and row["assertions"] == [], (name, "generated proof route present"))
        roles = {v["kind"]:v for v in report["unsupported"]}
        need(len(report["unsupported"]) == 2 and set(roles) == {"body_conformance","public_refinement"},
             (name, "wrong role roster"))
        need(all(v["implementation_hash"] == row["ids"][name] and v["contract_hash"] == row["ids"]["lookup"]
                 for v in roles.values()) and roles["public_refinement"]["interface_hash"] == row["ids"][f"{name}_api"],
             (name, "role identity not bound"))
        need([v["predicate"]["expression"] for v in row["stored_rules"]] ==
             ["slice::len(bytes) <= 3usize", "0 <= i and i < (slice::len(bytes) as I64)",
              "result == 256 * i + (bytes[i] as I64)"],
             (name, "wrong retained required expressions"))
    for mode in ("O0","O3"):
        native = data["direct_native"]["modes"][mode]
        # The first 20 rows are the original benchmark roster, followed by
        # each project extension's varied byte carriers. Do not score the latter.
        actuals = native["actual"][:20]
        need(len(actuals) == 20, (mode, "incomplete original cohort"))
        pos, shifted_guard, shifted_wrong = [], [], []
        for (n,i), vals in zip(itertools.product(range(4),range(-1,4)), actuals):
            need(len(vals) == 3, (mode,n,i,"wrong variant count"))
            if not 0 <= i < n:
                need(vals == [-1,-1,-1],(mode,n,i,"outside domain disposition"))
                continue
            pos.append([n,i])
            need(vals[0] == vals[1] == 257*i, (mode,n,i,"wrong original position/value"))
            if vals[2] == -2:
                need(i == n-1, (mode,n,i,"guard refuses interior shifted request"))
                shifted_guard.append([n,i])
            else:
                need(vals[2] == 257*(i+1) and i+1 < n,(mode,n,i,"shift changed more than index"))
                shifted_wrong.append([n,i])
        need(len(pos) == 6 and len(shifted_guard) == len(shifted_wrong) == 3, (mode,"wrong discriminators"))
        summary[mode] = {"original_cases":20,"admitted":len(pos),"outside":20-len(pos),
                         "shifted_guard_returns":shifted_guard,"shifted_wrong_reads":shifted_wrong}
    return {"ordinary_unsupported_roles":6,"solver_assertions_for_exact_typed_cases":0,"native_original":summary}


def compare(cleanup, typed, bodies):
    return {"cleanup":compare_cleanup(cleanup),"index":compare_index(typed,bodies)}


if __name__ == "__main__":
    folder = Path(__file__).resolve().parent.parent
    read = lambda p: json.loads((folder / p).read_bytes())
    print(json.dumps(compare(
        read("POB006-EMITTED-MIR-01/seed-37/replay.json"),
        json.loads(gzip.decompress((folder / "POB-025-TYPED-INDEX-WITNESSES-01/evidence-37.json.gz").read_bytes())),
        read("POB-025-TYPED-INDEX-WITNESSES-01/bodies.json")
    ), indent=2, sort_keys=True))
