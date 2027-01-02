"""Reconstruct each transition with a slot dictionary, PTE set and receiver queue."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

BASE = "787b79b10776846a98a0e55304837f0b8e08b0cc"
NAMES = ["advance", "install", "publish_page", "endpoint", "reprioritize", "reply"]
OPS = ["lookup", "retype", "mapPage", "unmap", "revoke", "receive", "send", "choose",
       "low", "overflow", "high"]


def reference():
    for used, cap, present in [(0,0,0), (4096,1,0), (4096,1,1), (4096,0,0)]:
        for blocked in [0, 1]:
            for worker in [250, 255]:
                for op, name in enumerate(OPS):
                    cursor = used
                    slots = {3:"page"} if cap else {}
                    pages = {3} if present else set()
                    recv = [1] if blocked else []
                    threads = {1:worker, 2:252}
                    result = 0
                    word = {"low":250, "overflow":256, "high":255}.get(name, 0)
                    if name == "lookup":
                        result = int(slots.get(3) == "page")
                    elif name == "retype":
                        if slots:
                            result = 1
                        else:
                            cursor = 0
                            slots[3] = "page"
                            cursor += 1 << 12
                    elif name == "mapPage":
                        if 3 in slots and 3 not in pages:
                            pages.add(3)
                        else:
                            result = 1
                    elif name == "unmap":
                        result = int(3 not in slots)
                        pages.discard(3)
                    elif name == "revoke":
                        if pages:
                            result = 1
                        else:
                            slots.clear()
                    elif name == "receive":
                        if recv:
                            result = 1
                        else:
                            recv.append(1)
                    elif name == "send":
                        if recv:
                            assert recv.pop(0) == 1
                            result = 7
                    elif name == "choose":
                        result = max(threads.keys() - set(recv), key=threads.get)
                    elif word in range(256):
                        threads[1] = word
                    else:
                        result = 4
                    yield [[op, used, cap, present, blocked, worker, word],
                           [cursor, len(slots), len(pages), len(recv), threads[1], result]]


def check(data, expected, bodies, axioms):
    assert data["inputs"] == {p:sha256(Path(p).read_bytes()).hexdigest()
                             for p in ["Chain.lean", "run.py", "PROTOCOL.md", "upstream.sha256"]}
    assert data["axioms"] == axioms
    assert len(data["attempts"]) == len(expected) == 176
    for n, (actual, wanted) in enumerate(zip(data["attempts"], expected, strict=True)):
        assert json.dumps(actual) == json.dumps(wanted), (n, actual, wanted)
    ids = data["identities"]
    assert len(data["checks"]) == len(data["functions"]) == len(bodies) == 6
    for name in NAMES:
        h = ids[name]
        row = data["functions"][h]
        assert h == row["implHash"] and row["canonicalBody"] == bodies[name]
        assert row["functionSignatureHash"] == "f014221a186aedfc82f39d0342c0762fe7dd5c0b64763c8f046da494a73410c1"
        contract = ids[name + "_contract"]
        assert row["providedContractHash"] == contract
        alias = "function_" + sha256(f"{h}:{contract}".encode()).hexdigest()
        checks = [x for x in data["checks"] if x["function"] == alias]
        assert len(checks) == 1
        item = checks[0]
        assert item["provided_contract_hash"] == item["public_contract_hash"] and item["impl_hash"].startswith("sha256:")
        assert item["body"] == item["refinement"] == "verified"
        assert all(item["domains"][role]["status"] == "inhabited" for role in ["provided", "public"])
    assert sorted(data["controls"]) == ["advance", "endpoint", "reply"]
    for name, control in data["controls"].items():
        denial = control["denial"]
        assert denial["code"] == "VerificationFailed"
        assert denial["verification"]["report"]["report"]["status"] == "REJECTED"
        failure, = denial["verification"]["failures"]
        assert failure["kind"] == "body-postcondition"
        f = failure["function"]
        assert f["impl_hash"] == control["identities"][name] != ids[name]
        assert f["provided_contract_hash"] == ids[name + "_contract"]
        assert f["canonical_body"] == control["canonicalBody"] != bodies[name]


def replay_lean(data):
    """Check the recorded ABI inputs, Op coding, and all results by kernel reduction."""
    examples = []
    for index, (args, out) in enumerate(data["attempts"]):
        op, cursor, child, pte, waiting, priority, word = args
        mem = ["fresh", "page", "mapped", "spent"][index // 44]
        blocked = str(bool((index // 22) % 2)).lower()
        high = str(bool((index // 11) % 2)).lower()
        state = f"⟨.{mem},{blocked},{high}⟩"
        action = "." + OPS[index % 11]
        before = f"⟨{cursor},{child},{pte},{waiting},{priority}⟩"
        after = "⟨" + ",".join(map(str, out[:5])) + "⟩"
        examples.append(f"example : wire {action} = ({op},{word}) ∧ encode {state} = {before} ∧ "
                        f"sourceStep {before} {action} = ({after},{out[5]}) := ⟨rfl,rfl,rfl⟩")
    with tempfile.TemporaryDirectory() as tmp:
        file = Path(tmp) / "Observed.lean"
        file.write_text(Path("Chain.lean").read_text() + "\n" + "\n".join(examples) + "\n")
        subprocess.run(["lean", str(file)], check=True, stdout=subprocess.DEVNULL)


def main():
    assert __debug__
    for p in ["PROTOCOL.md", "upstream.sha256"]:
        assert Path(p).read_bytes() == subprocess.check_output(["git", "show", BASE + ":./" + p])
    subprocess.run(["sha256sum", "-c", str(Path("upstream.sha256").resolve())],
                   cwd=sys.argv[1], check=True)
    output = subprocess.check_output(["lean", "Chain.lean"], text=True).splitlines()
    assert len(output) == 7 and all(x.endswith("depends on axioms: [propext]") for x in output[1:])
    args = list(reference()), dict(json.loads(output[0])), output[1:]
    data = json.loads(Path("raw.json").read_text())
    check(data, *args)
    replay_lean(data)
    for path in sys.argv[2:]:
        fresh = json.loads(Path(path).read_text())
        check(fresh, *args)
        for key in ["functions", "identities", "attempts", "checks", "axioms"]:
            assert data[key] == fresh[key], key
        volatile = {"package.json", "verification_runs.index.json", "verification_runs.json"}
        assert data["tables"].keys() == fresh["tables"].keys()
        for key in data["tables"].keys() - volatile:
            assert data["tables"][key] == fresh["tables"][key], key
        for name in data["controls"]:
            old, new = data["controls"][name], fresh["controls"][name]
            assert old["identities"] == new["identities"]
            assert old["canonicalBody"] == new["canonicalBody"]
    for label in ["omission", "duplicate", "stale", "wrong input", "result", "verdict", "body"]:
        bad = deepcopy(data)
        rows = bad["attempts"]
        match label:
            case "omission": rows.pop()
            case "duplicate": rows[1] = rows[0]
            case "stale": bad["inputs"]["Chain.lean"] = "0" * 64
            case "wrong input": rows[0][0][-1] = 256
            case "result": rows[1][1][0] = 0
            case "verdict": bad["checks"][0]["body"] = "unknown"
            case "body": bad["functions"][bad["identities"]["advance"]]["canonicalBody"] = "{}"
        try:
            check(bad, *args)
        except AssertionError:
            print("rejected", label)
        else:
            raise AssertionError(label)
    print("176 transitions agree, 6 contracts verified, 3 body mutants refused")


if __name__ == "__main__":
    main()
