"""Validate archived and optional fresh receipts, then kernel-check the generated claims."""

import gzip, json, re, subprocess, sys, tempfile, time
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from cases import INPUTS, SCALAR, RECORD, BODY, FIELDS, operations, oracle
from generate import emit

HERE = Path(__file__).resolve().parent
archive = (HERE / "t2.json.gz").read_bytes()
assert (
    __debug__
    and sha256(archive).hexdigest() == "5c6151b4a7a27f9a7eb7ad8be211007caea738274fda5c52299ce60ad7259a4f"
)
base = json.loads(gzip.decompress(archive))


def check(d):
    assert d["inputs"] == base["inputs"] == json.loads(json.dumps(INPUTS))
    assert d["rustc"] == base["rustc"] and d["tools"] == base["tools"] and len(d["trials"]) == 2
    selected = {}
    count = 0
    for trial in d["trials"]:
        assert set(trial) == set(base["trials"][0])
        for key, row in trial.items():
            assert "failure" not in row
            events = row["events"]
            assert [e["tool"] for e in events] == [
                "create_package",
                "apply_change_set",
                "inspect_spg",
                "verify_workspace",
                "commit_workspace",
            ]
            expected = base["trials"][0][key]
            package = RECORD if key in (RECORD, "swapped") else SCALAR
            assert events[1]["args"]["operations"] == operations(package, None if key in INPUTS else key)
            allowed = key in INPUTS or key == "lazy"
            assert [e["error"] for e in events] == [False] * 4 + [not allowed]
            report = events[3]["result"]["report"]
            assert report["ok"] == allowed and report["report"]["status"] == (
                "VERIFIED" if allowed else "REJECTED"
            )
            graph = events[2]["result"]
            assert graph == expected["events"][2]["result"] and not graph["manifest"]["dependencies"]
            if not allowed:
                assert events[-1]["result"]["code"] == "VerificationFailed"
                continue
            snapshot = events[-1]["result"]["snapshot_id"]
            assert json.loads(bytes.fromhex(row["tables"]["package.json"])) == dict(
                name=package, selection=dict(version="1", entry_point=None), snapshot_id=snapshot
            )
            tables = graph["tables"]
            for name, rows in tables.items():
                if name.startswith("verification_"):
                    continue
                stored = json.loads(bytes.fromhex(row["tables"][name + ".json"]))
                assert sorted(stored, key=str) == sorted(rows.values(), key=str)
            if key == "lazy":
                continue
            names = set(BODY if key == SCALAR else FIELDS)
            assert set(row["profiles"]) == {"0", "3", "s"}
            assert not graph["call_graph"]["edges"] and len(tables["bindings"]) == len(names)
            for node in graph["call_graph"]["nodes"]:
                full = node["name"]
                name = full.split(".")[1]
                names.remove(name)
                impl = node["id"]
                (binding,) = [b for b in tables["bindings"].values() if b["implHash"] == impl]
                interface = tables["interfaces"][binding["interfaceHash"]]
                function = tables["functions"][impl]
                assert (
                    interface["name"] == full
                    and function["providedContractHash"] == interface["publicContractHash"]
                )
                item = dict(
                    package=key,
                    impl=impl,
                    interface=binding["interfaceHash"],
                    contract=function["providedContractHash"],
                    body=function["canonicalBody"],
                    code={},
                )
                for mode, b in row["profiles"].items():
                    reference = expected["profiles"][mode]
                    assert "failure" not in b and b["args"] == reference["args"]
                    assert (
                        b["source"] == expected["profiles"]["0"]["source"]
                        and b["source_id"] == reference["source_id"]
                    )
                    assert b["exports"] == reference["exports"]
                    if mode != "s":
                        imported, built = b["events"]
                        assert imported["tool"] == "import_package" and built["tool"] == "build_package"
                        assert imported["args"]["path"] == events[-1]["result"]["package_path"]
                        assert built["args"]["optimize"] == (mode == "3")
                        assert (
                            imported["result"]["snapshot_id"]
                            == snapshot
                            == built["args"]["snapshot_id"]
                            == built["result"]["snapshot_id"]
                        )
                        assert built["result"]["exports"] == b["exports"]
                        assert (
                            built["result"]["verification_status"]
                            == imported["result"]["verification_status"]
                            == "unchecked"
                        )
                    else:
                        assert not b["events"]
                    if mode != "0":
                        assert b["linked"] == reference["linked"]
                    span = b["spans"][name]
                    symbol = b["exports"][full]
                    assert symbol in span["symbol"] and symbol in b["source"]
                    assert symbol == ("llmlang_source_" + impl if package == SCALAR else "llmlang_c_" + name)
                    assert span["code"] == reference["spans"][name]["code"]
                    asm = re.findall(r"^\s*([a-f0-9]+):\t([a-f0-9 ]+)\t", span["asm"], re.M)
                    raw = b""
                    for addr, part in asm:
                        assert int(addr, 16) == span["addr"] + len(raw)
                        raw += bytes.fromhex(part)
                    assert raw.hex() == span["code"]
                    item["code"][mode] = span["code"]
                    if key == SCALAR:
                        assert b["driver"] == reference["driver"]
                        assert b["lines"] == [
                            (f"Ok({v})" if type(v) == int else f"Err({v})")
                            for args in INPUTS[key]
                            for k in BODY
                            for v in [oracle(k, *args)]
                        ]
                    result = b["outputs"][name]
                    assert result == [oracle(name, *args) for args in INPUTS[key]]
                    count += len(result)
                assert selected.setdefault(name, item) == item
            assert not names
    assert count == 7128
    values = d["trials"][0][SCALAR]["profiles"]["3"]["outputs"]
    for k, expected in [("reverse", (1, 0, 0)), ("lazy", (6, 6, 0)), ("changed", (36, 0, 36))]:
        pairs = list(zip(values["first"], values[k]))
        assert (
            sum(x != y for x, y in pairs),
            sum(type(x) != type(y) for x, y in pairs),
            sum(type(x) == type(y) == int and x != y for x, y in pairs),
        ) == expected
    digits = d["trials"][0][RECORD]["profiles"]["3"]["outputs"]
    assert digits["digits"] == digits["reorder"]
    assert sum(a != b for a, b in zip(digits["digits"], digits["swapped"])) == 240
    assert list(map(sum, digits["digits"])) == list(map(sum, digits["swapped"]))
    return selected


def controls():
    for label, path, value in [
        ("dropped input", ["inputs", SCALAR], []),
        (
            "changed binding",
            ["trials", 0, SCALAR, "events", 2, "result", "call_graph", "nodes", 0, "id"],
            "dead",
        ),
        ("changed bytes", ["trials", 0, RECORD, "profiles", "s", "spans", "digits", "code"], "c3"),
        ("wrong value", ["trials", 0, RECORD, "profiles", "0", "outputs", "digits", 1], [1, 0]),
        ("missing error", ["trials", 1, SCALAR, "profiles", "3", "outputs", "first", 3], 0),
        ("wrong error", ["trials", 1, SCALAR, "profiles", "3", "outputs", "first", 3], "DivisionByZero"),
        (
            "wrong snapshot",
            ["trials", 1, RECORD, "profiles", "3", "events", 0, "result", "snapshot_id"],
            "stale",
        ),
    ]:
        copy = deepcopy(base)
        at = copy
        for k in path[:-1]:
            at = at[k]
        at[path[-1]] = value
        try:
            check(copy)
        except AssertionError:
            print("rejected", label)
        else:
            raise ValueError(label)


if __name__ == "__main__":
    selected = check(base)
    controls()
    if len(sys.argv) > 2:
        assert check(json.load(gzip.open(sys.argv[2]))) == selected
    lean = sys.argv[1]
    version = subprocess.check_output([lean, "--version"], text=True, timeout=10)
    assert "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9" in version
    print(version, flush=True)
    with tempfile.TemporaryDirectory() as temp:
        p = Path(temp) / "Check.lean"
        p.write_text((HERE / "Semantics.lean").read_text() + emit(selected))
        print("Lean input SHA256", sha256(p.read_bytes()).hexdigest(), flush=True)
        start = time.monotonic()
        out = subprocess.run(
            [lean, p], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=180
        )
        print(out.stdout)
        out.check_returncode()
        assert (
            len(out.stdout.splitlines()) == 23
            and "'ratioRange' depends on axioms: [propext]" in out.stdout
            and out.stdout.count("depends on axioms: [propext, Classical.choice, Quot.sound]") == 22
        )
        print("Kernel and elaboration seconds", round(time.monotonic() - start, 3))
