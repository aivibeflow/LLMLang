"""Check obligation identities, complete cleanup order and actual descriptor bitmasks."""
import argparse
import gzip
import hashlib
from itertools import product
import json
from pathlib import Path


def decode(stream, n, failure):
    events = []
    live = set()
    seen = set()
    closed = set()
    boundaries = {}
    trace = iter(bytes.fromhex(stream).decode("ascii").splitlines())
    for line in trace:
        prefix, number = line.split(":")
        assert prefix == "e"
        event = int(number)
        events.append(event)
        if 100 <= event <= 102:
            tag = event - 100
            assert not boundaries and tag not in seen
            live.add(tag)
            seen.add(tag)
        elif 200 <= event <= 202:
            tag = event - 200
            assert boundaries and 960 not in boundaries and tag in live and tag not in closed
            live.remove(tag)
            closed.add(tag)
        else:
            assert event in (900 + int(failure), 950, 960) and event not in boundaries
            marker, mask = next(trace).split(":")
            assert marker == "live"
            assert int(mask) == sum(1 << tag for tag in live)
            boundaries[event] = sorted(live)
    assert list(boundaries) == [900 + int(failure), 950, 960]
    assert boundaries[900 + int(failure)] == list(range(n))
    assert seen == closed == set(range(n))
    assert boundaries[960] == []
    return boundaries[950], events


def compare(record, require_images):
    audited = {}
    namespace = hashlib.sha256(b"llmlang-archive-library/v1:pob006_process_events").hexdigest()
    linked = f"static=llmlang_import_{namespace}"
    for label, candidate in record["rows"].items():
        route, declared = label.split("/")
        negative = route != declared
        assert candidate["pending"] == "PROCESS_CASES_PENDING"
        assert candidate["pending_process"] == "NOT_RUN"
        assert candidate["formal_status"] == "ASSUMPTIONS_RECORDED"
        assert [row["status"] for row in candidate["primitive_boundaries"]] == ["ASSUMED"]
        assert candidate["closed_gate"] == "VerificationFailed"
        assert candidate["verify_process"] == ("FAILED" if negative else "PASSED")
        assert candidate["status"] == ("REJECTED" if negative else "TESTED_WITH_ASSUMPTIONS")
        assert candidate["process_gate"] == ("VerificationFailed" if negative else "published")
        ledger = {}
        for row in candidate["process_cases"]:
            assert row["implementation_hash"] == candidate["pins"]["main"]["implementation"]
            assert row["contract_hash"] == candidate["pins"]["process_contract"]
            assert row["contract_role"] == "provided"
            marker, count, failed = row["case"]["id"].split("-")
            n, failure = int(count), bool(int(failed))
            assert marker == "cleanup" and (n, failure) not in ledger
            args = row["case"]["args"]
            assert len(args) == 2 * n + failure and set(args) <= {"78"}
            assert row["case"]["stdin"] == row["case"]["stderr"] == row["observed"]["stderr"] == ""
            assert row["case"]["stdout_sink"] == "capture"
            assert row["observed"]["exit"] == row["case"]["exit"] == (17 if failure else 0)
            retained, events = decode(row["observed"]["stdout"], n, failure)
            claimed, _ = decode(row["case"]["stdout"], n, failure)
            expected = [n - 1] if route == "deferred" and n > 0 and failure else []
            assert retained == expected
            assert claimed == (expected if declared == "deferred" else [])
            left = n - len(expected)
            assert events == [*range(100, 100 + n), 900 + int(failure),
                              *(200 + slot for slot in reversed(range(left))), 950,
                              *[200 + slot for slot in expected], 960]
            assert (row["status"] == "PASSED") == (retained == claimed)
            ledger[n, failure] = {"n": n, "failure": failure, "events": events,
                                  "retained_at_inner": retained, "cleanup_o1": not retained,
                                  "process_status": row["status"]}
        assert set(ledger) == set(product(range(4), (False, True)))
        actual_failures = {item["evidence"]["case"]["id"] for item in candidate["failures"]
                           if item["kind"] == "process-case"}
        assert actual_failures == ({f"cleanup-{n}-1" for n in (1, 2, 3)} if negative else set())
        if require_images:
            assert set(candidate["native_images"]) == {"verify", "commit"}
            images = list(candidate["native_images"].values())
            assert len({image["rust_source_sha256"] for image in images}) == 1
            assert all(image["machine"] == 62 and image["target"] == "x86_64-unknown-linux-gnu"
                       and image["optimize"] == [] and len(image["sha256"]) == 64
                       and image["link_libraries"] == [linked] for image in images)
        audited[label] = {"formal_status": candidate["formal_status"], "verified_process": candidate["verify_process"],
                          "process_gate": candidate["process_gate"], "cases": [ledger[key] for key in sorted(ledger)]}
    assert record["rows"]["deferred/reference"]["pins"]["main"]["canonical_sha256"] == (
        record["rows"]["deferred/deferred"]["pins"]["main"]["canonical_sha256"])
    common = {"acquire", "dispose", "finish", "reference_scope", "defer_final", "reference", "deferred"}
    for name in common:
        assert len({json.dumps(route["pins"][name], sort_keys=True) for route in record["rows"].values()}) == 1
    if require_images:
        generated = {key: route["native_images"]["verify"]["rust_source_sha256"]
                     for key, route in record["rows"].items()}
        assert generated["deferred/reference"] == generated["deferred/deferred"]
        assert generated["reference/reference"] != generated["deferred/reference"]
    return audited


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipts", type=Path, nargs=2)
    parser.add_argument("--initial", action="store_true")
    args = parser.parse_args()
    first, second = [compare(json.loads(gzip.decompress(path.read_bytes())), not args.initial)
                     for path in args.receipts]
    assert first == second
    print(json.dumps(first, sort_keys=True, indent=2))
