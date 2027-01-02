"""Audit archived or freshly captured bytes without running an archived binary."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess as sp
import sys
import tarfile
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("assertions required")

D = Path(__file__).resolve().parent
OLD = D.parent / "F80-COPYSIGN-CORRESPONDENCE-01"
sys.path.insert(0, str(D.parent / "F80-OPTIMIZED-BYTE-DECODER-01"))
import decode

NAMES = """O0.json O0.probe.rs O0.rs O0.out O3 O3.json O3.log O3.out O3.probe.rs
O3.rlib O3.rs ordinary.json graph.json refused-mutants-0.smt2.gz verified-reference-0.smt2.gz""".split()
SIGN = 1 << 79
J = 1 << 63


def digest(data):
    return sha256(data).hexdigest()


def pairs():
    for exp in range(32768):
        low = 1 if exp == 0 else J if exp == 32767 else J + exp
        for flags in range(4):
            yield (flags >> 1)*SIGN + (exp << 64) + low, (flags & 1)*SIGN
    edge = [0, 1, J-1, 3*J, (0x3fff << 64)+J, (0x4000 << 64)+J+0x12345,
            (0x7fff << 64)-1, SIGN-J, SIGN-J+1, SIGN-J//2+0x1234]
    words = [v+s for v in edge for s in (0, SIGN)]
    for m in words:
        for d in words:
            yield m, d


def subject(r, g, data):
    author = r["authoring"][1]
    impl = author["identities"]["copy_sign"]
    f = g["functions"][impl]
    binding, = g["bindings"].values()
    assert f == r["stored_subject"] and binding["implHash"] == f["implHash"] == impl
    assert binding["interfaceHash"] == author["identities"]["copy_sign_api"]
    interface = g["interfaces"][binding["interfaceHash"]]
    assert interface["name"] == "copy_sign"
    assert interface["publicContractHash"] == f["providedContractHash"]
    rule, = g["contract_rules"].values()
    contract, body = author["ops"]
    assert rule["contractHash"] == f["providedContractHash"] == author["identities"]["copy_sign_contract"]
    assert rule["predicate"]["expression"] == contract["rules"][0]["predicate"]
    assert g["function_signatures"][f["functionSignatureHash"]]["functionSignatureContent"] == body["signature"]
    source = D.parents[3] / "draft/src/server/upgrade/f80_copysign.llm"
    assert digest(source.read_bytes()) == json.loads((OLD/"protocol.json").read_bytes())["inputs"][str(source.relative_to(D.parents[3]))]
    assert source.read_text().strip() == body["canonical_body"] == f["canonicalBody"]
    assert [(x["label"], x["error"]) for x in r["checks"]] == [
        ("verified-reference", None), ("published-reference", None), ("refused-mutants", "VerificationFailed")]
    export = "llmlang_source_" + impl
    assert len(r["artifacts"]) == 2
    for level, row in zip(("O0", "O3"), r["artifacts"]):
        req = dict(snapshot_id=r["snapshot"], target="linux-x86_64", optimize=level == "O3")
        reply = row["reply"]
        assert row["request"] == req and reply["snapshot_id"] == req["snapshot_id"]
        assert reply["exports"] == {"f80_sign_copy.copy_sign": export}
        assert reply["verification_status"] == "unchecked"
        assert row["link"][5:8] == ["opt-level="+level[1], "--extern", "llmlang_native="+reply["artifact"]]
        assert export.encode() in data[level+".probe.rs"]
        assert ("opt-level=3" in json.loads(data[level+".json"])) == req["optimize"]
    assert data["O0.rs"] == data["O3.rs"]
    assert digest(data["O3.rs"]) == "b2b035eddfe91c1433e7741d30f021f9b7eff4edb3604d9d571735d2bf4da786"
    assert data["O3.rs"].count(export.encode()) == 1
    return export


def mapped(binary, log, export):
    def rows(flag):
        lines = sp.check_output(["readelf", "-W", flag, binary], text=True, timeout=15)
        return [x.split() for x in lines.splitlines() if x.strip()]
    sym, = [x for x in rows("-s") if export in x[-1]]
    assert sym[2:5] == ["72", "FUNC", "GLOBAL"]
    va = int(sym[1], 16)
    start, = [int(x[1],16)+va-int(x[2],16) for x in rows("-l")
              if x[0] == "LOAD" and x[6:8] == ["R","E"]
              and 0 <= va-int(x[2],16) <= int(x[4],16)-72]
    addr, span, perms, offset, dev, inode, path, live = log.decode().split(maxsplit=7)
    lo, hi = [int(x,16) for x in span.split("-")]
    assert perms == "r-xp" and lo <= int(addr) <= hi-72
    assert int(addr)-lo+int(offset,16) == start
    code = binary.read_bytes()[start:start+72]
    archive = json.loads((OLD/"raw/37/instructions-O3.json").read_bytes())
    assert code == bytes(json.loads(live)) == bytes.fromhex("".join(x["bytes"] for x in archive["instructions"]))
    return code, start


def proof(tmp, code):
    base = (OLD/"LoadedCopysign.lean").read_text()
    profile = (D/"Profile.lean.in").read_text()
    fault = code[:16]+b"\0"+code[17:]
    assert code[16] == 128
    swapped = code[:64]+code[67:71]+code[64:67]+code[71:]
    missing = code[:67]+code[71:]
    zero = bytes(10)
    donor = zero[:9]+b"\x80"
    for image, want in [(code, donor), (fault, zero)]:
        assert decode.execute(decode.decode(image), zero, donor) == want
    controls = ""
    for altered in (swapped, missing):
        try:
            decode.execute(decode.decode(altered), zero, donor)
        except ValueError as exc:
            assert str(exc) == "wrong ABI memory trace"
        else:
            raise AssertionError("bad store trace admitted")
        controls += f"example : interpret {list(altered)} (0,0) 0 = none := by rfl\n"
    controls += f"example : interpret {list(fault)} (0,0) 0x8000 = some (0,0) := by rfl\n"
    controls += "example : source (0,0) 0x8000 = (0x8000,0) := by rfl\n"
    logs = {}
    for name, image in [("Reference", code), ("SignLoss", fault)]:
        path = tmp/(name+".lean")
        path.write_text(base + profile.replace("BYTE_LIST", str(list(image))) + controls)
        run = sp.run([sys.argv[1], path.name], cwd=tmp, capture_output=True, text=True, timeout=120)
        if name == "Reference":
            assert run.returncode == 0 and "'live_canonical' depends on axioms: [propext, Classical.choice, Quot.sound]" in run.stdout, run
        else:
            assert run.returncode == 1 and run.stdout.count("error:") == 1 and "Tactic `rfl` failed" in run.stdout, run
        logs[name] = dict(sha=digest(path.read_bytes()), exit=run.returncode, stdout=run.stdout, stderr=run.stderr)
    return logs


def audit(data, tmp):
    r = json.loads(data["ordinary.json"])
    g = json.loads(data["graph.json"])
    export = subject(r, g, data)
    binary = tmp/"reader"
    binary.write_bytes(data["O3"])
    code, start = mapped(binary, data["O3.log"], export)
    inputs, expected = bytearray(), bytearray()
    for m, d in pairs():
        inputs.extend(m.to_bytes(10,"little")+d.to_bytes(10,"little"))
        expected.extend(((m % SIGN)+(d & SIGN)).to_bytes(10,"little"))
    sys.path.insert(0, str(OLD))
    import check
    assert inputs == check.corpus()
    assert len(expected) == 1314720 and expected == data["O0.out"] == data["O3.out"]
    return dict(files={k:digest(v) for k,v in data.items()}, export=export, offset=start,
                code=code.hex(), inputs=digest(inputs), cases=len(expected)//10,
                proof=proof(tmp, code), verdict="conditional")


def main():
    if len(sys.argv) == 3:
        data = {k:(Path(sys.argv[2])/k).read_bytes() for k in NAMES}
    else:
        with tarfile.open(D/"raw.tar.xz") as tar:
            assert tar.getnames() == NAMES
            data = {k:tar.extractfile(k).read() for k in NAMES}
    with TemporaryDirectory() as temp:
        result = audit(data, Path(temp))
    r = json.loads(data["ordinary.json"])
    g = json.loads(data["graph.json"])
    stale = dict(g, bindings={"stale": dict(next(iter(g["bindings"].values())), implHash="0"*64)})
    rows = r["artifacts"]
    for record, graph in [(r, stale), (dict(r, artifacts=rows[:1]), g),
                          (dict(r, artifacts=rows+rows[:1]), g),
                          (dict(r, artifacts=rows[::-1]), g)]:
        try:
            subject(record, graph, data)
        except (AssertionError, KeyError):
            continue
        raise AssertionError("wrong subject admitted")
    if len(sys.argv) == 2:
        saved = json.loads((D/"receipt.json").read_bytes())
        assert saved == result and dict(saved, verdict="met") != result
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
