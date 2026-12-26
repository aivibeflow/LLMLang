"""Reconstruct the static resolution matrix without loading the producer."""
from copy import deepcopy
import gzip
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "inputs.json").read_bytes())
OLD = HERE.parent / "PRIMED-ARCHIVE-WITHDRAWAL-01"
LABELS = ("initial", "equal", "diverge", "change", "invalid", "override")
EXPECTED = {"left": "AABBXD", "right": "AAACXD"}
VALUES = {"A": 8, "B": 16, "C": 24, "D": 32}
LAYOUTS = ["--A", "-AA", "-BA", "-BC", "XBC", "DBC"]
SLOTS = ("local", "left", "right")


def digest(data):
    return sha256(data).hexdigest()


def key(value):
    return digest(json.dumps(value, sort_keys=True, separators=(",", ":")).encode())


def file_hash(info, path):
    assert info["gnu"] == info["sha256"] + "  " + str(path)
    if str(path).endswith(".a"):
        assert "hex" in info
    if "hex" in info:
        payload = bytes.fromhex(info["hex"])
        assert digest(payload) == info["sha256"] and len(payload) == info["size"]
    return info["sha256"]


def identity(data):
    assert "failure" not in data and 0 < data["elapsed_ns"] <= 300_000_000_000
    assert data["scripts"] == {p: digest((HERE / p).read_bytes())
                               for p in ("inputs.json", "protocol.md", "run.py", "audit.py")}
    build = json.loads((OLD / "qualified-build.json").read_bytes())
    assert data["server"]["sha256"] == build["binary"]["sha256"] == PLAN["server_sha256"]
    assert build["revision"] == PLAN["build_revision"]
    for name in ("cc", "ld", "ar", "objcopy", "rustc"):
        assert data["tools"][name]["sha256"] == build["tools"][name]["sha256"]
    raw = (OLD / "first.json.gz").read_bytes()
    assert digest(raw) == PLAN["packages_sha256"]
    original = json.loads(gzip.decompress(raw))["authored"]["2"]
    for role in ("provider", "consumer"):
        files = original[role + "_files"]
        assert data["package_files"][role] == {k: digest(bytes.fromhex(v)) for k, v in files.items()}
    assert len(data["sessions"]) == 14
    sessions = {entry["root"]: entry for entry in data["sessions"]}
    assert len(sessions) == 14
    for entry in sessions.values():
        for role, (actual, path, result) in zip(("provider", "consumer"), entry["imports"], strict=True):
            assert actual == role and Path(path).parts[-2:] == ("action_" + role, "2")
            assert result["snapshot_id"] == original[role]["snapshot_id"]
    return sessions


def inputs(row, layout, hashes, previous):
    root = Path(row["root"])
    locations = {"local": root / "state/native-libraries/linux-x86_64",
                 "left": root / "left", "right": root / "right"}
    assert row["before"] == row["after"] and set(row["before"]) == set(SLOTS)
    installed = set()
    values = {}
    for slot, symbol in zip(SLOTS, layout, strict=True):
        info = row["before"][slot]
        if symbol == "-":
            assert info is None
            values[slot] = None
            continue
        path = locations[slot] / "librtprobe.a"
        checksum = values[slot] = file_hash(info, path)
        assert hashes.setdefault(symbol, checksum) == checksum
        if symbol == "X":
            assert bytes.fromhex(info["hex"]) == PLAN["invalid"].encode()
        elif previous.get(slot) == info:
            assert row["role"] == "warm"
        else:
            installed.add(slot)
            direct = row["direct"][slot]
            assert direct["source"] == PLAN["sources"][symbol]
            assert direct["file"] == info and direct["argv"][3] == str(path)
            assert direct["result"] == str(VALUES[symbol])
    assert set(row["direct"]) == installed
    return values


def delivered(row, symbol):
    raw = row["raw"]
    response = raw.get("structuredContent")
    if response is None:
        response = json.loads(raw["content"][0]["text"])
    compiler = [e for e in row["timing"] if e["category"] == "compiler"]
    assert not row["proof"] and 0 < row["rpc_ns"] <= 90_000_000_000
    if symbol == "X":
        assert raw["isError"] and row["verdict"] == "refusal"
        assert response == dict(code="BuildFailed", message="C import requires a regular static archive")
        assert not compiler and "probe" not in row
        return ("refused",)
    assert not raw.get("isError") and row["verdict"] == "delivery"
    assert response["snapshot_id"] == PLAN["request"]["snapshot_id"]
    assert response["target"] == "linux-x86_64"
    assert list(response["native_imports"].values()) == [
        dict(abi="linux-x86_64-sysv", library="rtprobe", linkage="static_archive", symbol="transform")]
    stage, = compiler
    assert stage["step"] == "rustc" and stage["status"] == "passed"
    assert 0 < stage["elapsed_ns"] <= row["rpc_ns"]
    probe = row["probe"]
    assert probe["exit"] == 0 and not probe["stderr"] and probe["path"] == response["artifact"]
    assert json.loads(probe["stdout"]) == [41, VALUES[symbol]]
    assert set(row["products"]) == {response["artifact"], response["header"]}
    assert "hex" in row["products"][response["header"]]
    for path in row["products"]:
        assert Path(path).parent == Path(row["root"]) / "state/artifacts"
    return tuple(file_hash(row["products"][response[k]], response[k]) for k in ("artifact", "header"))


def audit(data):
    sessions = identity(data)
    rows = data["rows"]
    assert len(rows) == 24 and len(data["comparisons"]) == 12
    hashes, results, candidates = {}, {}, []
    used = set()
    for i, row in enumerate(rows):
        phase = i // 2 % 6
        order = ["left", "right"] if i < 12 else ["right", "left"]
        arm = ("warm", "fresh")[i % 2]
        symbol = EXPECTED[order[0]][phase]
        assert (row["order"], row["phase"], row["role"]) == (order, LABELS[phase], arm)
        assert row["request"] == PLAN["request"] and row["provision_ns"] > 0
        root = row["root"]
        entry = sessions[root]
        assert entry["search"].split(":") == [str(Path(root) / slot) for slot in order]
        assert Path(root).parts[-2:] == (order[0], "warm" if arm == "warm" else LABELS[phase])
        assert (root in used) == (arm == "warm" and phase > 0)
        used.add(root)
        previous = rows[i-2]["after"] if arm == "warm" and phase else {}
        values = inputs(row, LAYOUTS[phase], hashes, previous)
        result = delivered(row, symbol)
        assert results.setdefault(symbol, result) == result
        if symbol == "X":
            assert row["products"] == (rows[i-2]["products"] if arm == "warm" else {})
        if arm == "fresh":
            assert data["comparisons"][i//2] == ({} if symbol == "X" else {"artifact": True, "header": True})
            continue
        prefix = []
        for slot in ["local", *order]:
            prefix.append((slot, values[slot]))
            if values[slot] is not None:
                break
        assert prefix[-1][1] == hashes[symbol]
        candidates.append((result, {"request": key(row["request"]),
                                    "unordered": key([row["request"], values]),
                                    "initial_path": key([row["request"], order, values["right"]]),
                                    "prefix": key([row["request"], prefix])}))
    assert len(used) == 14 and len(set(hashes.values())) == 5
    assert len({results[s][0] for s in VALUES}) == 4 and len({results[s][1] for s in VALUES}) == 1
    counts = {}
    for name in candidates[0][1]:
        alias = split = 0
        for (a, ka), (b, kb) in combinations(candidates, 2):
            alias += a != b and ka[name] == kb[name]
            split += a == b and ka[name] != kb[name]
        counts[name] = dict(aliases=alias, splits=split)
    assert all(counts[k]["aliases"] > 0 for k in ("request", "unordered", "initial_path"))
    assert counts["prefix"]["aliases"] == 0
    return dict(results=results, comparisons=66, counts=counts, elapsed_ns=data["elapsed_ns"])


def controls(data):
    for case in ("drop", "duplicate", "reorder", "subject", "order", "stale", "input", "verdict"):
        altered = deepcopy(data)
        rows = altered["rows"]
        if case == "drop":
            rows.pop()
        elif case == "duplicate":
            rows[1] = rows[0]
        elif case == "reorder":
            rows.reverse()
        elif case == "subject":
            rows[0]["request"]["snapshot_id"] = PLAN["provider"]
        elif case == "order":
            altered["sessions"][0]["search"] = ":".join(reversed(altered["sessions"][0]["search"].split(":")))
        elif case == "stale":
            rows[4]["probe"]["stdout"] = rows[0]["probe"]["stdout"]
        elif case == "input":
            rows[4]["before"]["left"]["hex"] = rows[0]["before"]["right"]["hex"]
        else:
            rows[8]["verdict"] = "delivery"
        try:
            audit(altered)
        except AssertionError:
            continue
        raise ValueError("accepted " + case)


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 3:
        raise SystemExit("python3 -B audit.py FIRST.json.gz CLEAN.json.gz")
    records = []
    summaries = []
    for path in sys.argv[1:]:
        with gzip.open(path) as stream:
            record = json.load(stream)
        summary = audit(record)
        controls(record)
        print(json.dumps(summary, sort_keys=True))
        records.append(record)
        summaries.append(summary)
    assert summaries[0]["results"] == summaries[1]["results"]
    assert summaries[0]["counts"] == summaries[1]["counts"]
    first, clean = records
    assert first["revision"] == clean["revision"] and first["tools"] == clean["tools"]
    assert first["sessions"][0]["root"] != clean["sessions"][0]["root"]
