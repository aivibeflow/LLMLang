"""Interpret only the pinned ordinary MIR normal paths and compare actual events."""
import argparse
from collections import Counter
from dataclasses import dataclass
import gzip
from hashlib import sha256
import json
from itertools import product
from pathlib import Path
import re


HERE = Path(__file__).resolve().parent
SOURCE = "llmlang_source_"


@dataclass(frozen=True)
class Owner:
    token: int


@dataclass(frozen=True)
class Borrow:
    owner: Owner


class Trace:
    def __init__(self, mir, pins):
        segments = re.findall(r"(?ms)^fn .*?^}", mir)
        self.functions = {match[1]: segment for segment in segments
                          if (match := re.match(r"fn (llmlang_source_[0-9a-f]{64}|llmlang_main)\(", segment))}
        for role in ("acquire", "dispose", "finish", "reference_scope", "defer_final", "reference", "deferred"):
            assert SOURCE + pins[role]["implementation"] in self.functions
        dispose = SOURCE + pins["dispose"]["implementation"]
        drop, = (body for body in segments if body.startswith("fn llmlang_record_owner_0::<impl at ") and
                 "::drop(_1: &mut Record_" in body.splitlines()[0])
        assert re.search(rf"_\d+ = {dispose}\(copy _1\) -> \[return:", drop)
        self.functions["owner_drop"] = drop
        self.records = []
        self.live = set()
        self.ever = set()

    def signal(self, value):
        self.records.append(f"e:{value}")
        if 100 <= value <= 102:
            token = value - 100
            assert token not in self.ever
            self.ever.add(token)
            self.live.add(token)
        elif 200 <= value <= 202:
            self.live.remove(value - 200)
        else:
            assert value in (900, 901, 950, 960)
            self.records.append(f"live:{sum(1 << token for token in self.live)}")
        return value

    def execute(self, key, parameters):
        body = self.functions[key]
        blocks = dict(re.findall(r"(?ms)^    (bb\d+): \{\n(.*?)^    \}", body))
        state = dict(zip((f"_{index}" for index in range(1, len(parameters) + 1)), parameters))

        def operand(raw):
            if (item := re.fullmatch(r"const (-?\d+)_(?:i32|usize)", raw)):
                return int(item[1])
            if raw in ("const true", "const false"):
                return int(raw.endswith("true"))
            if raw == "const RangeFull":
                return "range"
            if (item := re.fullmatch(r"(copy|move) (_\d+)", raw)):
                value = state.pop(item[2]) if item[1] == "move" else state[item[2]]
                assert item[1] == "move" or not isinstance(value, Owner)
                return value
            if (item := re.fullmatch(r"(?:copy|move) \((_\d+)\.([01]): \w+\)", raw)):
                return state[item[1]][int(item[2])]
            if (item := re.fullmatch(r"copy \(\(\*(_\d+)\)\.0: i32\)", raw)):
                return state[item[1]].owner.token
            if raw.startswith("&") and raw[1:] in state:
                return state[raw[1:]]
            raise AssertionError(f"unrecognized operand {raw}")

        def assign(raw):
            if (item := re.fullmatch(r"Record_[0-9a-f]{64} \{ tag: (.*) \}", raw)):
                return Owner(operand(item[1]))
            if (item := re.fullmatch(r"(AddWithOverflow|Eq|Gt|Div|Rem)\((.*), (.*)\)", raw)):
                first, second = operand(item[2]), operand(item[3])
                if item[1] == "AddWithOverflow":
                    value = first + second
                    return value, not -(1 << 31) <= value < (1 << 31)
                return {"Eq": lambda: first == second, "Gt": lambda: first > second,
                        "Div": lambda: first // second, "Rem": lambda: first % second}[item[1]]()
            if (item := re.fullmatch(r"PtrMetadata\((.*)\)", raw)):
                return len(operand(item[1]))
            if (item := re.fullmatch(r"(.*) as i32 \(IntToInt\)", raw)):
                return operand(item[1])
            return operand(raw)

        block = "bb0"
        for _ in range(128):
            assert block in blocks
            jumped = False
            for line in blocks[block].strip().splitlines():
                line = line.strip()
                if line == "return;":
                    assert all(not isinstance(value, Owner) for name, value in state.items() if name != "_0")
                    return state.get("_0")
                if (item := re.fullmatch(r"goto -> (bb\d+);", line)):
                    block = item[1]
                elif (item := re.fullmatch(r"switchInt\((.*)\) -> \[(.*)\];", line)):
                    cases = dict(part.split(": ") for part in item[2].split(", "))
                    block = cases.get(str(int(operand(item[1]))), cases["otherwise"])
                elif (item := re.fullmatch(r"drop\((_\d+)\) -> \[return: (bb\d+), .*\];", line)):
                    assert item[1] in state, ("drop without a live local", item[1])
                    value = state.pop(item[1])
                    if isinstance(value, Owner):
                        self.execute("owner_drop", [Borrow(value)])
                    else:
                        assert key == "llmlang_main" and item[1] == "_1" and isinstance(value, list)
                    block = item[2]
                elif (item := re.fullmatch(r"assert\(!(.*?), \"[^\"]*\", .*\) -> \[success: (bb\d+), .*\];", line)):
                    assert not operand(item[1])
                    block = item[2]
                elif (item := re.fullmatch(r"(_\d+) = (.*)\((.*?)\) -> \[return: (bb\d+), .*\];", line)):
                    callee = item[2]
                    args = [operand(part) for part in item[3].split(", ")] if item[3] else []
                    if re.fullmatch(r"llmlang_source_([a-f0-9]{64})::foreign_\1", callee):
                        assert callee.split("::")[0] == key
                        value = self.signal(*args)
                    elif callee == "<Vec<Vec<u8>> as Index<RangeFull>>::index":
                        assert args[1] == "range"
                        value = args[0]
                    else:
                        value = self.execute(callee, args)
                    state[item[1]], block = value, item[4]
                elif (item := re.fullmatch(r"(_\d+) = (.*);", line)):
                    state[item[1]] = assign(item[2])
                    continue
                else:
                    raise AssertionError(f"unrecognized statement {line}")
                jumped = True
                break
            assert jumped
        raise AssertionError("bounded MIR path did not terminate")


def owns_once(events):
    active, ever = set(), set()
    for code in events:
        if 100 <= code <= 102:
            if code - 100 in ever:
                return False
            ever.add(code - 100)
            active.add(code - 100)
        if 200 <= code <= 202:
            if code - 200 not in active:
                return False
            active.remove(code - 200)
    return not active


def polarity_checks(events):
    positions = [index for index, value in enumerate(events) if 200 <= value <= 202]
    assert len(positions) == 3
    loss, duplicate, reversed_pair = events[:], events[:], events[:]
    first, second, _ = positions
    del loss[first]
    duplicate.insert(first, events[first])
    reversed_pair[first], reversed_pair[second] = events[second], events[first]
    assert not owns_once(loss) and not owns_once(duplicate)
    assert owns_once(reversed_pair) and reversed_pair != events


def perturb_mir(raw, pins, expected):
    """Challenge the actual first two normal drop statements at count three."""
    original = Trace(raw, pins)
    subject = SOURCE + pins["reference_scope"]["implementation"]
    source = original.functions[subject]
    normal = re.findall(r"(?ms)^    (bb\d+): \{\n        (drop\(_\d+\) -> \[return: bb\d+, .*?\];)\n    \}", source)
    # Choose the only chain with three adjacent normal drop blocks.
    drops = dict(normal)
    chain = []
    for block, statement in normal:
        following = re.search(r"return: (bb\d+)", statement)[1]
        if following in drops:
            third = re.search(r"return: (bb\d+)", drops[following])[1]
            if third in drops:
                assert not chain
                chain = [statement, drops[following], drops[third]]
    first, second, _ = chain
    first_owner = re.search(r"drop\((_\d+)\)", first)[1]
    second_owner = re.search(r"drop\((_\d+)\)", second)[1]
    loss = source.replace(first, "goto -> " + re.search(r"return: (bb\d+)", first)[1] + ";", 1)
    duplicate = source.replace(second, second.replace(second_owner, first_owner), 1)
    reverse = source.replace(first, "@@FIRST@@", 1).replace(second, second.replace(second_owner, first_owner), 1)
    reverse = reverse.replace("@@FIRST@@", first.replace(first_owner, second_owner), 1)
    for label, candidate in (("loss", loss), ("duplicate", duplicate), ("reorder", reverse)):
        mutation = Trace(raw, pins)
        mutation.functions[subject] = candidate
        try:
            mutation.execute("llmlang_main", [["78"] * 7])
        except AssertionError:
            assert label != "reorder"
        else:
            assert label == "reorder" and mutation.records != expected
            assert owns_once(int(line[2:]) for line in mutation.records if line.startswith("e:"))


def audit(directory):
    recorded = json.loads((directory / "replay.json").read_bytes())
    counts = Counter()
    for route, package in recorded.items():
        raw = gzip.decompress((directory / f"{route}.mir.gz").read_bytes())
        assert sha256(raw).hexdigest() == package["identities"]["mir_sha256"]
        actual_keys = set()
        assert package["formal_status"] == "ASSUMPTIONS_RECORDED"
        assert package["identities"]["elf_machine"] == 62
        for execution in package["process_cases"]:
            argc = len(execution["case"]["args"])
            actual_keys.add(divmod(argc, 2))
            runner = Trace(raw.decode(), package["pins"])
            code = runner.execute("llmlang_main", [["78"] * argc])
            seen = execution["observed"]
            assert code == seen["exit"] and not seen["stderr"]
            assert "\n".join(runner.records) + "\n" == bytes.fromhex(seen["stdout"]).decode()
            assert runner.live == set()
            events = [int(line[2:]) for line in runner.records if line.startswith("e:")]
            inner = events.index(950)
            counts[f"{route}_inner_o1"] += owns_once(events[:inner])
            counts[f"{route}_outer_o1"] += owns_once(events)
            if route == "reference" and argc >= 6:
                polarity_checks(events)
                counts["loss_duplicate_reorder_audits"] += 1
                if argc == 7:
                    perturb_mir(raw.decode(), package["pins"], runner.records)
                    counts["normal_mir_controls"] = 3
            counts["native_mir_matches"] += 1
        assert actual_keys == set(product(range(4), range(2)))
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replays", nargs="+", type=Path)
    counts = [audit(directory) for directory in parser.parse_args().replays]
    assert all(row == counts[0] for row in counts)
    print(json.dumps({"replays": len(counts), "per_replay": counts[0]}, indent=2, sort_keys=True))
