"""Exercise local transactions over the two ordinary selected bindings."""

import itertools
import json
import os
import sqlite3
import sys
import tempfile
from contextlib import closing
from pathlib import Path

HERE = Path(__file__).resolve().parent
REF = HERE.parents[1] / "RT-32/EXACT-CALL-REFERENCE-01"
sys.path.insert(0, str(REF))
os.chdir(REF)
import replay as ref

CASES = """exact omit-value omit-error stale-value stale-error dispute-value dispute-error
missing-local duplicate query subject roster corrupt missing-list expired before between after switch""".split()


def request(target, policy, pair, case):
    offered = []
    for role, signer in zip(("value", "error"), pair):
        if case == "omit-" + role:
            continue
        key = role + ("-new" if target ^ (case == "stale-" + role) else "")
        if role == "value" and case in ("query", "subject", "roster"):
            key = role + "-" + case
        if role == "error" and case == "corrupt":
            key += "-bad"
        offered.append([signer, key])
    if case == "duplicate":
        offered.append(offered[0])
    return dict(
        target=target,
        policy=policy,
        pair=pair,
        case=case,
        offered=offered,
        dispute=case[8:] if case.startswith("dispute-") else None,
        local=case != "missing-local",
        year=2031 if case == "expired" else 2030,
        absent=pair[0] if case == "missing-list" else None,
    )


def run(native, database):
    scope, bindings = ref.trace()
    assert bindings == [
        next(iter(native[k]["result"]["tables"]["bindings"].values())) for k in ("original", "current")
    ]
    assert (
        native["queries"][scope["query"]]
        == json.loads(Path("../STORED-CALLEE-CHECKER-REPLAY-01/evidence.json").read_text())[
            "exact_source_wire"
        ]
    )
    chains, signatures, rows = {}, {}, []

    def check(db, req):
        target, revoked = db.execute("select * from active").fetchone()
        matches, paths = [], []
        for signer, key in req["offered"]:
            content, ok, raw = ref.signature(signer, key)
            signatures[signer + "/" + key] = [ok, raw]
            state = "revoked" if signer == "A" and revoked else "clear"
            if signer == req["absent"]:
                state = "missing"
            path = (signer, signer if signer in req["policy"] else "B", state, req["year"])
            # A replaced by B has no applicable A list under root B.
            if path[:2] == ("A", "B") and state == "revoked":
                path = ("A", "B", "clear", req["year"])
            reason, log = ref.chain(*path)
            chains["/".join(map(str, path))] = [reason, log]
            paths.append(reason)
            expected = dict(binding=bindings[target], scope=ref.digest(scope), role=content["role"])
            matches.append(content["role"] if ok and content == expected else "-")
        covered = req["local"] and sorted(matches) == sorted(scope["consumed"])
        closed = covered and not req["dispute"] and all(p == "valid" for p in paths)
        return dict(
            target=target,
            revoked=revoked,
            matches=matches,
            paths=paths,
            covered=covered,
            closed=bool(closed),
        )

    with closing(sqlite3.connect(database, isolation_level=None)) as db:
        db.executescript(
            "create table active(target, revoked); insert into active values(0,0);"
            "create table history(id integer primary key, receipt text);"
        )
        for i, args in enumerate(
            itertools.product(range(2), ("B", "AB"), ("AA", "AB", "BA", "BB"), CASES)
        ):
            req = request(*args)
            case = req["case"]
            db.execute("update active set target=?, revoked=?", (req["target"], case == "before"))
            preview = check(db, req)
            with closing(sqlite3.connect(database, isolation_level=None)) as other:
                if case == "between":
                    other.execute("update active set revoked=1")
                if case == "switch":
                    other.execute("update active set target=1-target")
            db.execute("begin immediate")
            commit = check(db, req)
            if commit["closed"]:
                receipt = dict(request=req, scope=ref.digest(scope), binding=bindings[commit["target"]])
                db.execute("insert into history values(?,?)", (i, ref.encode(receipt).decode()))
            db.commit()
            if case == "after":
                db.execute("update active set revoked=1")
            with closing(sqlite3.connect(database)) as reader:
                stored = reader.execute("select receipt from history where id=?", (i,)).fetchone()
                final = check(reader, json.loads(stored[0])["request"] if stored else req)
                rows.append(
                    dict(
                        request=req,
                        preview=preview,
                        commit=commit,
                        final=final,
                        published=bool(stored),
                        applicable=bool(stored and final["closed"]),
                    )
                )
    with closing(sqlite3.connect(database)) as reader:
        history = list(reader.execute("select * from history order by id"))
    return dict(
        scope=scope, bindings=bindings, signatures=signatures, chains=chains, rows=rows, history=history
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as scratch:
        print(
            json.dumps(
                run(json.loads(Path(sys.argv[1]).read_text()), Path(scratch) / "test.db"),
                sort_keys=True,
                separators=(",", ":"),
            )
        )
