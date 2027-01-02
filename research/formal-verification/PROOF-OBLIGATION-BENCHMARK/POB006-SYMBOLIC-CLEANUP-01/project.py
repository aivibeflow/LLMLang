"""Read exactly the archived POB-006 source shape and compare its conditional trace model."""
import argparse
import hashlib
from itertools import product
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
BENCH = Path("research/formal-verification/PROOF-OBLIGATION-BENCHMARK")
SOURCE = BENCH / "POB006-NATIVE-OWNERS-01/bodies.json"
PROCESS = BENCH / "POB006-ORDERED-PROCESS-01"


def get(path):
    return json.loads(path.read_text())


def exact(pattern, text):
    found = re.fullmatch(pattern, text)
    assert found, text
    return found.groups()


def parse(root):
    """Extract control order and signal codes, refusing anything outside the pinned syntax."""
    bodies = {name: re.sub(r"\s+", "", data["canonicalBody"]) for name, data in get(root / SOURCE).items()}
    acquire, = exact(r"\{pob_cleanup::event\((\d+)i32\+id\);record::pob_cleanup::Owner\{tag:id\}\}", bodies["acquire"])
    release, = exact(r"\{pob_cleanup::event\((\d+)i32\+self\.tag\);\}", bodies["dispose"])
    failed, failed_result, fine, fine_result = exact(
        r"\{iffail!=0i32\{pob_cleanup::event\((\d+)i32\);return(\d+)i32;\}"
        r"pob_cleanup::event\((\d+)i32\);(\d+)i32\}", bodies["finish"])
    statements, = exact(r"\{(.+)pob_cleanup::finish\(fail\)\}", bodies["reference_scope"])
    ref_acquires = []
    ref_cutoffs = []
    for remaining in statements.split(";"):
        if not remaining:
            continue
        result = re.fullmatch(r"(?:\})?let_\w+=pob_cleanup::acquire\((\d+)i32\)", remaining)
        if result:
            ref_acquires.append(int(result[1]))
            continue
        guard = re.fullmatch(r"ifcount==(\d+)i32\{returnpob_cleanup::finish\(fail\)", remaining)
        assert guard, remaining
        ref_cutoffs.append([int(guard[1]), len(ref_acquires)])
    assert len(ref_acquires) == 3 and ref_cutoffs == [[0, 0], [1, 1], [2, 2]]

    defer = (r"let(\w+)=pob_cleanup::acquire\((\d+)i32\);"
             r"ifcount==(\d+)i32\{pob_cleanup::finish\(1i32\);return\1;\}")
    # A fresh group identifies the second returned owner independently.
    second = defer.replace(r"\1", r"\4")
    first_name, first_slot, first_count, second_name, second_slot, second_count, third_name, third_slot, third_return = (
        exact(r"\{" + defer + second + r"let(\w+)=pob_cleanup::acquire\((\d+)i32\);"
              r"pob_cleanup::finish\(1i32\);(\w+)\}", bodies["defer_final"]))
    assert len({first_name, second_name, third_name}) == 3 and third_name == third_return
    assert (first_count, second_count) == ("1", "2")
    inner, = exact(r"\{letresult=pob_cleanup::reference_scope\(count,fail\);"
                   r"pob_cleanup::event\((\d+)i32\);result\}", bodies["reference"])
    deferred_inner, deferred_exit = exact(
        r"\{iffail!=0i32\{ifcount!=0i32\{let_deferred=pob_cleanup::defer_final\(count\);"
        r"pob_cleanup::event\((\d+)i32\);return(\d+)i32;\}\}"
        r"pob_cleanup::reference\(count,fail\)\}", bodies["deferred"])
    assert (inner, failed_result) == (deferred_inner, deferred_exit)
    outer = []
    for route, config in get(root / PROCESS / "bodies.json").items():
        wrapper, = exact(r"\{letsize=slice::len\(args\);ifsize>7\{return95;\}"
                         r"letcount=\(size/2\)asI32;letfail=\(size%2\)asI32;"
                         rf"letresult=pob_cleanup::{route}\(count,fail\);pob_cleanup::event\((\d+)i32\);result\}}",
                         re.sub(r"\s+", "", config["canonicalBody"]))
        outer.append(int(wrapper))
    assert len(set(outer)) == 1
    return {"acq": int(acquire), "release": int(release), "failed": int(failed), "fine": int(fine),
            "failed_result": int(failed_result), "fine_result": int(fine_result), "inner": int(inner),
            "outer": outer[0], "ref_acquires": ref_acquires, "ref_cutoffs": ref_cutoffs,
            "defer_acquires": list(map(int, (first_slot, second_slot, third_slot)))}


def project(source, count, failure, deferred):
    """Follow source control and track the transferred owner under explicit drop semantics."""
    transfer = deferred and failure and count != 0
    if transfer:
        acquired = source["defer_acquires"][:count]
        moved = acquired[-1:]
        local = acquired[:-1]
    else:
        local_count = dict(source["ref_cutoffs"]).get(count, len(source["ref_acquires"]))
        acquired = source["ref_acquires"][:local_count]
        moved = []
        local = acquired
    return ([source["acq"] + token for token in acquired]
            + [source["failed"] if failure else source["fine"]]
            + [source["release"] + token for token in reversed(local)]
            + [source["inner"]] + [source["release"] + token for token in moved]
            + [source["outer"]]), moved


def observes_o1(prefix, source):
    live, ever = set(), set()
    for code in prefix:
        if source["acq"] <= code < source["acq"] + 3:
            identity = code - source["acq"]
            if identity in ever:
                return False
            ever.add(identity)
            live.add(identity)
        elif source["release"] <= code < source["release"] + 3:
            identity = code - source["release"]
            if identity not in live:
                return False
            live.remove(identity)
    return not live


def ledger(root, source):
    published = get(root / PROCESS / "audit.json")
    result = []
    for route in ("reference", "deferred"):
        actual = published[f"{route}/{route}"]
        assert actual["formal_status"] == "ASSUMPTIONS_RECORDED"
        by_input = {(row["n"], row["failure"]): row for row in actual["cases"]}
        for count, failure in product(range(4), (False, True)):
            events, moved = project(source, count, failure, route == "deferred")
            row = by_input[(count, failure)]
            assert row["events"] == events and row["retained_at_inner"] == moved
            inner = observes_o1(events[:events.index(source["inner"])], source)
            assert inner == row["cleanup_o1"]
            outer = observes_o1(events, source)
            assert outer
            result.append({"route": route, "count": count, "failure": failure, "trace": events,
                           "inner_o1": inner, "outer_o1": outer, "transferred": moved})
    assert sum(not row["inner_o1"] for row in result) == 3
    return result


def lean(source, rows):
    data = []
    for row in rows:
        flag = str(row["failure"]).lower()
        mode = "true" if row["route"] == "deferred" else "false"
        body = ", ".join(map(str, row["trace"]))
        data.append(f"  ⟨{mode}, {row['count']}, {flag}, [{body}]⟩")
    template = (HERE / "Trace.lean.in").read_text()
    constants = {
        "@ACQ@": source["acq"], "@RELEASE@": source["release"], "@FAILED@": source["failed"],
        "@FINE@": source["fine"], "@INNER@": source["inner"], "@OUTER@": source["outer"],
        "@REFERENCE_IDS@": source["ref_acquires"], "@DEFERRED_IDS@": source["defer_acquires"],
        "@CAPTURES@": ",\n".join(data),
        "@CUTOFFS@": "[" + ", ".join(f"({n}, {count})" for n, count in source["ref_cutoffs"]) + "]",
    }
    for key, value in constants.items():
        assert template.count(key) == 1
        template = template.replace(key, str(value))
    return template


def main():
    cli = argparse.ArgumentParser()
    for name in ("root", "evidence", "lean"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    data = parse(args.root)
    rows = ledger(args.root, data)
    pinned = {str(relative): hashlib.sha256((args.root / relative).read_bytes()).hexdigest()
              for relative in (SOURCE, PROCESS / "bodies.json", PROCESS / "audit.json", PROCESS / "observer.c")}
    args.evidence.write_text(json.dumps({"pinned_inputs": pinned, "extracted_source": data, "rows": rows},
                                       sort_keys=True, indent=2) + "\n")
    args.lean.write_text(lean(data, rows))


if __name__ == "__main__":
    main()
