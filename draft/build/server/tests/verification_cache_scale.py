"""HTTP MCP regression at the live named inventory widths, using scalar stand-ins."""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import monotonic_ns

from mcp_e2e import local, scope
from unified_cycle_e2e import apply
from unified_duplicates_e2e import create, session

INVENTORY = Path(__file__).resolve().parents[3] / "reports/implementation-073-075-live-named.json"


def operations(name, offset, rows, selected):
    yield dict(op="put_contract", id="bound", rules=[dict(kind="ensures", predicate="result >= 0")])
    for i in range(rows):
        yield dict(op="put_function", id=f"f{i}", signature="() -> I32",
                   canonical_body=f"{{ return {offset + i}i32; }}", provided_contract=local("bound"))
        if i < selected:
            yield dict(op="put_interface", id=f"a{i}", name=f"{name}.f{i}", signature="() -> I32",
                       public_contract=local("bound"))
            yield dict(op="bind", interface=local(f"a{i}"), implementation=local(f"f{i}"),
                       expected_implementation=None)


def run(binary, root):
    inventory = json.loads(INVENTORY.read_text())["packages"]
    journal = root / "timing"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    records = []

    def request(phase, operation):
        journal.write_text("")
        start = monotonic_ns()
        reply = client.call(operation, scope(edit))
        elapsed = monotonic_ns() - start
        stats = reply["cache_stats"]
        events = [json.loads(line) for line in journal.read_text().splitlines()]
        batches = sum(e["category"] == "solver" and e["step"] == "Boogie and Z3" for e in events)
        if "boogie_batches_started" in stats:
            assert batches == stats["boogie_batches_started"]
        if phase != "cold":
            assert batches == 0 and stats["direct_z3_checks_started"] == 0, stats
        else:
            assert batches > 0, stats
        record = dict(package=source, phase=phase, wall_ns=elapsed, batches=batches, cache=stats)
        if operation == "verify_workspace":
            assert reply["report"]["ok"]
            report = reply["report"]["report"]
            record.update(checks=len(report["checks"]), source=report["boogie_source_sha256"])
            assert record["checks"] == inventory[source]["rows"]
            assert stats["verdicts"]["misses" if phase == "cold" else "hits"] == record["checks"]
        else:
            record["version"] = reply["version_hash"]
        records.append(record)
        print(source, phase, elapsed // 1000000, batches, flush=True)

    with session(binary, root / "state", "sqlite") as client:
        offset = selected = 0
        for i, (source, counts) in enumerate(inventory.items()):
            name = f"scalar{i}"
            edit = apply(client, create(client, name), "install",
                         *operations(name, offset, counts["rows"], counts["selected"]))
            offset += counts["rows"]
            selected += counts["selected"]
            request("cold", "verify_workspace")
            request("warm", "verify_workspace")
            assert records[-1]["source"] == records[-2]["source"]
            request("commit", "commit_workspace")
        assert (offset, selected) == (274, 262)
    with session(binary, root / "state", "sqlite") as client:
        for i, source in enumerate(inventory):
            edit = client.call("open_workspace", {"package_name": f"scalar{i}"})
            request("restart", "verify_workspace")
            assert records[-1]["source"] == records[3*i]["source"]
    if "generation_disk" in records[0]["cache"]:
        assert sum(r["cache"]["generation_disk"]["hits"] for r in records if r["phase"] == "restart") > 0
    return dict(binary=sha256(binary.read_bytes()).hexdigest(), records=records)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        result = run(Path(sys.argv[1]).resolve(), Path(directory))
        Path(sys.argv[2]).write_text(json.dumps(result, sort_keys=True) + "\n")
