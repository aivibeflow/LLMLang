"""Independent receipt check. Run with Python 3.11+ and both gzip files."""
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "schedule.json").read_bytes())
FIXTURE = json.loads((HERE / PLAN["fixture"]).read_bytes())
PIN = "d0fb715da990e7771cbad0451f77566bc80883d5"


def digest(data):
    return sha256(data).hexdigest()


def subject_check(subject, version):
    for role in ("provider", "consumer"):
        tables = subject[role + "_tables"]
        files = subject[role + "_files"]
        for name, table in tables.items():
            assert json.loads(bytes.fromhex(files[name + ".json"])) == table
        assert tables["package"]["selection"]["version"] == version
        assert tables["package"]["snapshot_id"] == subject[role]["snapshot_id"]
    provider = subject["provider_tables"]
    consumer = subject["consumer_tables"]
    assert consumer["manifest"]["dependencies"] == {FIXTURE["provider"]: version}
    rules = json.loads(bytes.fromhex(subject["provider_files"]["contract_rules.json"]))
    assert rules == subject["rules"]["contract_rules"]
    predicates = {r["contractHash"]: r["predicate"]["expression"] for r in rules}
    ids = subject["ids"]
    for key, expression in FIXTURE["versions"][version].items():
        assert predicates[ids[key]] == expression
    assert predicates[ids["provided"]] == FIXTURE["providerGuarantee"]
    supply, = provider["functions"]
    assert supply["implHash"] == ids["supply"] and supply["canonicalBody"] == FIXTURE["providerBody"]["canonicalBody"]
    caller = subject["caller"]
    bindings = {b["interfaceHash"]: b["implHash"] for b in consumer["bindings"]}
    assert bindings[subject["interface"]] == caller
    body, = [x["canonicalBody"]["source"] for x in consumer["functions"] if x["implHash"] == caller]
    assert body == '{ return call("%s", "%s"); }' % (ids["supply"], ids["required"])
    report = subject["verified"]["report"]["report"]
    assert report["scalar_status"] == "VERIFIED"
    assert report["calls"] == [dict(caller_impl_hash=caller, callee_impl_hash=ids["supply"],
                                     required_contract_hash=ids["required"])]


def check_file(info, path=None):
    checksum, filename = info["gnu"].split("  ", 1)
    assert checksum == info["sha256"] and re.fullmatch("[0-9a-f]{64}", checksum)
    assert info["size"] > 0 and info["inode"] > 0
    if path is not None:
        assert filename == path
    if "hex" in info:
        contents = bytes.fromhex(info["hex"])
        assert len(contents) == info["size"] and digest(contents) == checksum
    return checksum


def response(row):
    raw = row["raw"]
    if "structuredContent" in raw:
        return raw["structuredContent"]
    return json.loads(raw["content"][0]["text"])


def check(data):
    assert data["protocol"] == PIN and "failure" not in data
    assert data["scripts"] == {name: digest((HERE / name).read_bytes()) for name in ("run.py", "audit.py")}
    assert data["fallback"] == "librtprobe.a"
    assert 0 < data["setup_ns"] < data["total_ns"] <= 300_000_000_000
    subjects = data["authored"]
    assert set(subjects) == {"1", "2"}
    for version, subject in subjects.items():
        subject_check(subject, version)
    first, second = subjects["1"], subjects["2"]
    assert first["interface"] == second["interface"] and first["caller"] != second["caller"]
    assert {k for k, v in first["ids"].items() if second["ids"][k] != v} == {"required"}
    rows = data["rows"]
    assert len(rows) == 10
    assert len({r["state"] for r in rows[1::2]} | {rows[0]["state"]}) == 6
    assert set(data["comparisons"]) == {pair["phase"] for pair in PLAN["pairs"]}
    costs, products, archives = [], [], {}
    for i, row in enumerate(rows):
        pair = PLAN["pairs"][i // 2]
        phase, label = pair["phase"], pair["input"]
        role = "fresh" if i % 2 else "warm"
        assert (row["phase"], row["role"]) == (phase, role)
        if role == "warm":
            assert row["state"] == rows[0]["state"]
        subject = subjects[pair["version"]]
        expected = FIXTURE["build"] | {"snapshot_id": subject["consumer"]["snapshot_id"]}
        assert row["request"] == expected
        imports = ("provider", "consumer") if role == "fresh" or i < 4 else ()
        for kind, (args, result) in zip(imports, row["imports"], strict=True):
            assert args == {"path": subject[kind]["package_path"]}
            assert result["snapshot_id"] == subject[kind]["snapshot_id"]
        before, after = row["before"], row["after"]
        if role == "fresh" or i == 0:
            assert not before["products"]
        else:
            assert before["products"] == rows[i-2]["after"]["products"]
        for snapshot in (before, after):
            for path, info in snapshot["products"].items():
                assert Path(path).is_relative_to(Path(row["state"]) / "artifacts")
                check_file(info, path)
            held = snapshot["held"]
            if i in (6, 8):
                assert set(held) == {"artifact", "header"}
                for key, info in held.items():
                    check_file(info)
                    initial = rows[4]["after"]["products"][response(rows[4])[key]]
                    assert info["inode"] == initial["inode"]
                    if i == 6 and snapshot is before:
                        assert info["sha256"] == initial["sha256"]
            else:
                assert not held
        archive = before["archive"]
        assert archive == after["archive"]
        if archive:
            assert "hex" in archive
        assert (archive is None) == (label is None)
        if label:
            checksum = check_file(archive, str(Path(row["state"]) / PLAN["installed"]))
            assert archives.setdefault(label, checksum) == checksum
            if i in (2, 4):
                assert row["archive_ns"] is None and archive == rows[0]["before"]["archive"]
            else:
                assert row["archive_ns"] > 0 and row["source"] == PLAN["sources"][label]
                assert check_file(row["prepared"]) == checksum
                assert row["prepared"]["hex"] == archive["hex"]
        else:
            assert row["archive_ns"] is None
        result = response(row)
        refused = row["raw"].get("isError", False)
        assert row["verdict"] == ("refused" if refused else "delivered")
        assert refused == (label is None)
        stages = [e for e in row["timing"] if e["category"] == "compiler"]
        assert not row["proof"] and 0 < row["rpc_ns"] <= 90_000_000_000
        files = {}
        probe_path = None
        if refused:
            assert result == dict(code="BuildFailed", message="missing C import archive librtprobe.a for linux-x86_64")
            assert not stages
            for path, info in after["products"].items():
                assert info == before["products"][path]
            if i == 6 and response(rows[4])["artifact"] in after["products"]:
                probe_path = response(rows[4])["artifact"]
        else:
            assert result["snapshot_id"] == expected["snapshot_id"] and result["target"] == expected["target"]
            assert list(result["native_imports"].values()) == [
                dict(abi="linux-x86_64-sysv", library="rtprobe", linkage="static_archive", symbol="transform")]
            stage, = stages
            assert stage["step"] == "rustc" and stage["status"] == "passed"
            assert 0 < stage["elapsed_ns"] <= row["rpc_ns"]
            for key in ("artifact", "header"):
                info = after["products"][result[key]]
                files[key] = info["sha256"]
                if key == "header":
                    assert "hex" in info
                if i in (4, 8):
                    assert result[key] == response(rows[2])[key]
            probe_path = result["artifact"]
        if probe_path:
            probe, = row["probes"]
            assert probe["path"] == probe_path and probe["exit"] == 0 and not probe["stderr"]
            delta = int(re.search(r"x\+(\d+)", PLAN["sources"][label or "A"])[1])
            assert json.loads(probe["stdout"]) == [41, PLAN["probe_argument"] + delta]
        else:
            assert row["probes"] == []
        products.append(files)
        if role == "fresh":
            assert products[i-1] == files
            assert data["comparisons"][phase] == {key: {"equal": True} for key in files}
        costs.append([phase, role, row["archive_ns"], row["rpc_ns"], sum(s["elapsed_ns"] for s in stages)])
    assert archives["A"] != archives["B"]
    assert products[2] == products[4] and products[8]["artifact"] != products[4]["artifact"]
    assert data["setup_ns"] + sum((r[2] or 0) + r[3] for r in costs) <= data["total_ns"]
    return dict(costs_ns=costs, setup_ns=data["setup_ns"], total_ns=data["total_ns"],
                retained=sorted(rows[6]["after"]["products"]), deliveries=sum(map(bool, products)))


def controls(data):
    for name in ("drop", "duplicate", "reorder", "snapshot", "stale", "refusal", "verdict"):
        altered = deepcopy(data)
        rows = altered["rows"]
        if name == "drop":
            rows.pop()
        elif name == "duplicate":
            rows[3] = rows[2]
        elif name == "reorder":
            rows.reverse()
        elif name == "snapshot":
            rows[2]["request"]["snapshot_id"] = rows[0]["request"]["snapshot_id"]
        elif name == "stale":
            rows[8]["probes"] = rows[4]["probes"]
        elif name == "refusal":
            rows[6]["raw"] = rows[4]["raw"]
            rows[6]["verdict"] = "delivered"
        else:
            rows[0]["verdict"] = "refused"
        try:
            check(altered)
        except AssertionError:
            continue
        raise ValueError("accepted mutation " + name)


def main():
    if not __debug__ or len(sys.argv) != 3:
        raise SystemExit("python3 -B audit.py first.json.gz clean.json.gz")
    series = []
    for path in sys.argv[1:]:
        with gzip.open(path) as stream:
            data = json.load(stream)
        summary = check(data)
        controls(data)
        print(json.dumps(summary, sort_keys=True))
        series.append(data)
    left, right = series
    assert left["tools"] == right["tools"]
    assert left["revision"] == right["revision"]
    assert left["rows"][0]["state"] != right["rows"][0]["state"]


if __name__ == "__main__":
    main()
