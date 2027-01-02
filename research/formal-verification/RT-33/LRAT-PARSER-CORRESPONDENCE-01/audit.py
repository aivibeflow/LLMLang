"""Independent byte grammar, ordered RUP, exhaustive valuation and ABI replay."""

from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import sys
from fixtures import cases, contexts

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "1e31652d81ac6924b3729e7029aad6597d1b7da8"
PIN = "0401861921fe259ac487d30a6d1523af52ec4ba1"


def require(condition):
    if not condition:
        raise ValueError()


def natural(s):
    require(re.fullmatch(rb"[1-9][0-9]?", s) and int(s) <= 96)
    return int(s)


def literals(fields, bound):
    out = []
    for raw in fields:
        require(re.fullmatch(rb"-?[123]", raw))
        n = int(raw)
        require((abs(out[-1]) if out else 0) < abs(n) <= bound)
        out.append(n)
    return out


def decode(q, p):
    require(len(q) <= 1024 and 0 < len(p) <= 4096 and p.endswith(b"\n") and q.endswith(b"\n"))
    header, *clauses = q[:-1].split(b"\n")
    tag = re.fullmatch(rb"p cnf ([1-3]) (0|[1-9][0-9]?)", header)
    require(tag and len(clauses) == int(tag[2]) <= 32)
    n = int(tag[1])
    rows = []
    for line in clauses:
        *ls, end = line.split(b" ")
        require(end == b"0")
        rows.append(literals(ls, n))
    steps = []
    top = len(rows)
    lines = p[:-1].split(b"\n")
    require(len(lines) <= 64)
    for line in lines:
        parts = line.split(b" ")
        require(len(parts) >= 3 and parts[-1] == b"0")
        ident = natural(parts[0])
        if parts[1] == b"d":
            require(ident == top)
            steps.append((0, None, list(map(natural, parts[2:-1]))))
        else:
            cut = parts[1:-1].index(b"0") + 1
            steps.append((ident, literals(parts[1:cut], n), list(map(natural, parts[cut + 1 : -1]))))
            top = ident
    return n, rows, steps


def propagate(live, row, ids):
    if not ids or not all(i in live for i in ids):
        return False
    true = {-x for x in row}
    for i in ids:
        remaining = [x for x in live[i] if -x not in true]
        if not remaining:
            return True
        if len(remaining) != 1:
            return False
        true.add(remaining[0])
    return False


def check(rows, steps):
    live = dict(enumerate(rows, 1))
    top = len(rows)
    for j, (i, c, hs) in enumerate(steps):
        if i == 0:
            if not hs or len(set(hs)) != len(hs) or not live.keys() >= set(hs):
                return False
            for h in hs:
                del live[h]
        else:
            if i != top + 1 or not propagate(live, c, hs):
                return False
            if not c:
                return j == len(steps) - 1
            live[i] = c
            top = i
    return False


def code(c):
    return sum({1: 1, 2: 3, 3: 9}[abs(x)] * (1 + (x > 0)) for x in c)


def project(rows, actions):
    if len(rows) > 3 or not actions or not actions[-1][0]:
        return None
    if any(len(a[2]) > 3 for a in actions):
        return None
    earlier = actions[:-1]
    deleted = 0
    if earlier and not earlier[-1][0] and len(earlier[-1][2]) == 1:
        deleted = earlier[-1][2][0]
        earlier = earlier[:-1]
    if earlier and (len(earlier) != 1 or not earlier[0][0]):
        return None

    def triple(xs):
        return list(xs) + [0] * (3 - len(xs))

    def add(a):
        return [a[0], code(a[1]), *triple(a[2])]

    return [
        len(rows),
        *triple(list(map(code, rows))),
        *(add(earlier[0]) if earlier else [0] * 5),
        deleted,
        *add(actions[-1]),
    ]


def holds(lit, m):
    return bool(m & (1 << (abs(lit) - 1))) == (lit > 0)


def truth(rows):
    return [m for m in range(8) if all(any(holds(l, m) for l in c) for c in rows)]


def pair(q, p):
    try:
        n, rows, actions = decode(q, p)
    except ValueError:
        return False, None
    ok = check(rows, actions)
    models = truth(rows)
    assert not (models and ok)
    stream = [[i, code(c), *hs] if i else [0, *hs] for i, c, hs in actions]
    return ok, [n, list(map(code, rows)), stream, project(rows, actions)]


def binding(c, s, q, p, m):
    rev, scope, n, a, g, pol = c
    k = -g if pol else g
    expected = f"p cnf {n} 2\n{a} 0\n{k} 0\n".encode()
    if c != s or q != expected:
        return False
    counterexamples = [v for v in range(1 << n) if holds(a, v) and holds(g, v) != bool(pol)]
    if m == -1:
        accepted = pair(q, p)[0]
        if p == b"3 0 1 2 0\n":
            assert accepted == (not counterexamples)
        return accepted
    return p == b"" and m in counterexamples


def digest(data):
    return sha256(data).hexdigest()


def validate(r, archive=True):
    prior = json.loads((HERE.parent / "LLMLANG-LRAT-NATIVE-TRACE-01/evidence.json").read_text())
    assert r["base"] == BASE and r["status"] == 0 and not r["stderr"] and 0 < r["total_s"] < 900
    assert r["execute_s"] < 180
    for f in ["run.py", "fixtures.py", "protocol.md", "mcp_e2e.py"]:
        path = HERE / f if f != "mcp_e2e.py" else ROOT / "draft/build/server/tests" / f
        assert digest(path.read_bytes()) == r["pins"][f]
    assert set(r["modules"]) == set("Bridge Main Ordered Trace Strict Wire Dimacs Guards".split())
    axioms = Counter()
    for name, m in r["modules"].items():
        path = ROOT / m["path"]
        assert path.name == name + ".lean" and digest(path.read_bytes()) == m["sha256"]
        for line in m["log"].splitlines():
            theorem, used = line.split(" depends on axioms: ")
            axioms[used] += 1
    assert axioms == {"[propext]": 8, "[propext, Classical.choice, Quot.sound]": 17}
    for t in "decoder_history correspondence gate_binds frame_exact proof_exact model_exact".split():
        assert f"'Bridge.{t}' depends on axioms: " in r["modules"]["Bridge"]["log"]
    rows = list(cases())
    vc = list(contexts())
    names = [name for name, q, p in rows] + [f"vc-{i}-{x[-1]}" for i, x in enumerate(vc)]
    assert len(rows) == 1687 and len(names) == len(set(names)) == len(r["responses"]) == 3063
    assert names == r["names"]
    expected = [[list(q), list(p)] for _, q, p in rows] + [
        [list(q), list(p), list(c), list(s), m] for c, s, q, p, m, _ in vc
    ]
    assert json.dumps(r["inputs"]) == json.dumps(expected)
    outputs = {}
    counts = Counter()
    differences = []
    for (name, q, p), (ok, old, w) in zip(rows, r["responses"][: len(rows)], strict=True):
        verdict, packet = pair(q, p)
        assert verdict is ok and json.dumps(w) == json.dumps(packet), name
        counts["accepted" if ok else "trace refusal" if packet else "decode refusal"] += 1
        if old is not ok:
            differences.append((name, old, ok))
        if packet and packet[3] is not None:
            outputs[name] = int(ok)
    assert differences == [("wrong-tag", True, False), ("proof-tail-3", True, False)]
    assert len(outputs) == 1618
    subjects = Counter()
    for x, y in zip(vc, r["responses"][len(rows) :], strict=True):
        assert binding(*x[:-1]) is y
        if x[-1] != "same":
            assert not y
        subjects[
            (
                ("proof" if x[4] == -1 else "model")
                if y
                else ("original refusal" if x[-1] == "same" else "mutation refusal")
            )
        ] += 1
    ops = r["mcp"]
    assert [o for o, _, _ in ops] == ["create_package"] + ["apply_change_set"] * 5 + [
        "verify_workspace",
        "commit_workspace",
        "build_package",
        "build_package",
    ]
    assert ops[0][1] == {"language_version": "2.5.8.1.1", "name": "lrat_native_trace"}
    workspace = ops[0][2]["workspace_id"]
    assert r["ids"] == prior["authored"]
    assert (
        digest(json.dumps([args["operations"] for _, args, _ in ops[1:6]], sort_keys=True).encode())
        == "5f5bc52ca65ba1e6970ea7a3593f133775e9c734b44cfbf1f371a682bf14f78f"
    )
    for i, name in enumerate("propagate resolve invert rup check_trace".split()):
        _, args, result = ops[i + 1]
        assert args["idempotency_key"] == "stage-" + name and args["workspace_id"] == workspace
        assert args["expected_revision"] == i and result["revision"] == i + 1
        ids = r["ids"][name]
        assert (
            all(result["identities"][k] == ids[k] for k in result["identities"])
            and {"f", "spec"} <= result["identities"].keys()
        )
        (f,) = [o for o in args["operations"] if o["op"] == "put_function"]
        assert digest(f["canonical_body"].encode()) == ids["body_sha256"]
        assert f["signature"] == ids["signature"] and f["provided_contract"] == {"local": "spec"}
    assert ops[5][1]["operations"][-1]["declaration"] == {
        "abi": "linux-x86_64-sysv",
        "symbol": "llmlang_c_lrat_native_trace",
    }
    assert ops[6][1] == ops[7][1] == dict(workspace_id=workspace, expected_revision=5)
    assert ops[6][2]["report"]["report"]["status"] == "VERIFIED"
    s = r["strict"]
    assert s["request"] == ops[7][1] | {"evidence_policy": "strict"}
    assert (
        s["before"] == s["after"] and s["after"]["revision"] == 5 and s["after"]["workspace_id"] == workspace
    )
    assert set(s["errors"]) == {"verify_workspace", "commit_workspace"}
    for err in s["errors"].values():
        assert err["code"] == "InvalidArguments" and err["message"].startswith(
            "unknown field `evidence_policy`"
        )
    snap = ops[7][2]["snapshot_id"]
    for k, (_, args, out) in zip(["O0", "O3"], ops[8:], strict=True):
        assert args == dict(
            artifact_kind="c_shared", target="linux-x86_64", snapshot_id=snap, optimize=k == "O3"
        )
        assert out["snapshot_id"] == r[k]["snapshot"] == snap and out["verification_status"] == "unchecked"
        assert out["exports"] == {"lrat_native_trace.check_trace": "llmlang_c_lrat_native_trace"}
        assert r[k]["outputs"] == outputs and all(type(v) == int for v in r[k]["outputs"].values())
        assert r[k]["elf"]["code_sha256"] == prior["profiles"][k]["elf"]["code_sha256"]
        if archive:
            assert r[k]["elf"] == prior["profiles"][k]["elf"]
            assert (
                r[k]["raw"]
                == {
                    "O0": "e3bff61fa21d49b1e232aa2d858f9ba2203adbba14b60085d92df79f980a7031",
                    "O3": "d767de22936356dc45eeb37a2e059692aa210111ad308a88b055a84123b8d0fc",
                }[k]
            )
    if archive:
        assert snap == "6ace933e997d80428af71abcac39224b7cd861490ed153a9668f16c0ded386fa" and r["head"] == PIN
        assert r["lean_elf"] == "8019c590de41e1cf34186d7634853871c80d367a9284c731884065a82a413f00"
    return counts, differences, Counter(outputs.values()), subjects, axioms


def controls(r):
    tests = [
        ("omit", lambda a: a["responses"].pop()),
        ("duplicate", lambda a: a["names"].__setitem__(1, a["names"][0])),
        ("query", lambda a: a["inputs"][0][0].pop()),
        ("proof", lambda a: a["inputs"][0][1].pop()),
        ("revision", lambda a: a["inputs"][1687][3].__setitem__(0, 18)),
        ("premise", lambda a: a["inputs"][1687][3].__setitem__(3, -1)),
        ("model", lambda a: a["inputs"][1689].__setitem__(4, 0)),
        ("word", lambda a: a["responses"][0][2][3].__setitem__(0, 1)),
        ("verdict", lambda a: a["responses"][0].__setitem__(0, False)),
        ("native", lambda a: a["O3"]["outputs"].__setitem__(a["names"][0], 0)),
        ("elf", lambda a: a["O0"]["elf"].update(code_sha256="")),
        ("snapshot", lambda a: a["O3"].update(snapshot="")),
        ("strict", lambda a: a["strict"]["errors"]["commit_workspace"].update(message="stale")),
        ("axiom", lambda a: a["modules"]["Bridge"].update(log="")),
    ]
    for label, change in tests:
        a = deepcopy(r)
        change(a)
        try:
            validate(a, False)
        except AssertionError:
            continue
        raise ValueError(label)
    print("rejected", *[t[0] for t in tests])


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) > 2:
        sys.exit("Run without -O, optional replay receipt")
    archive = len(sys.argv) == 1
    r = json.load(gzip.open(HERE / "raw.json.gz" if archive else sys.argv[1]))
    for label, result in zip(
        ["wire", "prior differences", "native per profile", "context", "axioms"],
        validate(r, archive),
        strict=True,
    ):
        print(label, result)
    if archive:
        a = json.load(gzip.open(HERE / "initial.json.gz"))
        assert (
            a["head"] == "1ce30eb69d3f567e0c4ec382c8961d484e00dcd3"
            and not a["mcp"]
            and "propagate.llmlang" in a["failure"]
        )
        assert all(
            a[k] == r[k]
            for k in "base inputs names responses modules lean_elf status stderr versions".split()
        )
        print("partial Lean batch reproduced")
    controls(r)
