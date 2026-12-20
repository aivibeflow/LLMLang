"""Exercise ordinary role admission and independent frozen-ledger scoring."""
import argparse
from contextlib import closing
from hashlib import sha256
import json
from pathlib import Path
import runpy
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
ASSIGN = ROOT / "agent-test-tasks/assignment.py"
PROJECT = ROOT / "agent-test-tasks/examples/projects/ledger.py"


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode("ascii")


def sha(data):
    return sha256(data).hexdigest()


def manifest(paths):
    return sha(canonical({path.name: sha(path.read_bytes()) for path in paths}))


def state(connection):
    return {
        "balances": [value for (value,) in connection.execute("SELECT money FROM accounts ORDER BY id")],
        "journal": [list(entry) for entry in connection.execute(
            "SELECT request, source, destination, amount FROM journal ORDER BY seq")],
    }


def evaluate_sql(path, fixture):
    balances, journal, request, fail = fixture
    key, source, destination, amount = request
    with closing(sqlite3.connect(path, isolation_level=None)) as connection:
        connection.executescript("""
            CREATE TABLE accounts (id INTEGER PRIMARY KEY, money INTEGER NOT NULL CHECK(money BETWEEN 0 AND 10));
            CREATE TABLE journal(seq INTEGER PRIMARY KEY, request INTEGER UNIQUE, source INTEGER,
                                 destination INTEGER, amount INTEGER);
        """)
        connection.executemany("INSERT INTO accounts VALUES (?, ?)", enumerate(balances))
        connection.executemany("INSERT INTO journal(request,source,destination,amount) VALUES(?,?,?,?)", journal)
        original = state(connection)
        connection.execute("BEGIN IMMEDIATE")
        matched = connection.execute("SELECT source,destination,amount FROM journal WHERE request=?", (key,)).fetchone()
        stages = [
            ("SameAccount", source == destination),
            ("Insufficient", balances[source] < amount),
            ("Full", balances[destination] + amount > 10),
            ("JournalFull", len(journal) >= 3),
        ]
        staged = None
        if matched is not None:
            status = "Replayed" if matched == tuple(request[1:]) else "Conflict"
        else:
            status = next((label for label, applies in stages if applies), "Posted")
            if status == "Posted":
                connection.execute("UPDATE accounts SET money=money-? WHERE id=?", (amount, source))
                connection.execute("UPDATE accounts SET money=money+? WHERE id=?", (amount, destination))
                if fail:
                    status = "WriteFailed"
                    staged = state(connection)
                else:
                    connection.execute("INSERT INTO journal(request,source,destination,amount) VALUES(?,?,?,?)", request)
        connection.execute("COMMIT" if status == "Posted" else "ROLLBACK")
    with closing(sqlite3.connect(path)) as reopened:
        result = state(reopened)
    if status != "Posted":
        assert result == original
    return {"status":status, "state":result, "staged_before_rollback":staged}


def frozen(fixture, implementation):
    balances, journal, request, fail = fixture
    state_record = implementation["State"]
    entry = implementation["Entry"]
    before = state_record(tuple(balances), tuple(entry(*row) for row in journal))
    status, after = implementation["transfer"](before, entry(*request), fail)
    assert before == state_record(tuple(balances), tuple(entry(*row) for row in journal))
    return {"status":status, "state":{"balances":list(after.balances),"journal":[list(row) for row in after.journal]}}


def supplied_allows(fixture, observation):
    """Literal permission relation for the public T59 supplied clauses."""
    balances, journal, request, flag = fixture
    key, source, destination, amount = request
    if source == destination:
        return False
    post = observation["state"]
    status = observation["status"]
    original = {"balances": balances,"journal": journal}
    recorded = next((entry for entry in journal if entry[0] == key), None)
    if recorded is not None:
        intended = "Replayed" if recorded[1:3] == request[1:3] else "Conflict"
        return status == intended and post == original
    for label, predicate in (("Full",balances[destination]+amount>10),
                             ("Insufficient",balances[source]<amount),("JournalFull",len(journal)==3)):
        if predicate:
            return status == label and post == original
    if flag:
        return status == "WriteFailed" and sum(post["balances"]) == sum(balances) and post["journal"] == journal
    return (status == "Posted" and post["balances"][source] == balances[source]-amount
            and post["balances"][destination] == balances[destination]+amount
            and len(post["journal"]) == len(journal)+1 and post["journal"][-1] == request)


def audit_control(label, expected, real):
    possible = json.loads(json.dumps(expected))
    if label == "wrong_replay":
        possible["status"] = "Replayed"
    elif label == "wrong_full":
        possible["status"] = "Full"
    elif label == "debit_credit_unchanged_sum":
        possible = real
    elif label == "other_account":
        possible["state"]["balances"][2] -= 1
    elif label == "reversed_prefix":
        possible["state"]["journal"][:2] = reversed(possible["state"]["journal"][:2])
    return possible


def witness_rows(root, project):
    model = runpy.run_path(str(project))
    cases = {}
    for name, case in PROTOCOL["fixtures"].items():
        expected = evaluate_sql(root / f"{name}.sqlite", case)
        assert expected["status"] == PROTOCOL["author_status"][name]
        actual = frozen(case, model)
        cases[name] = {"reference":expected, "frozen":actual}
    for name in ("fail0", "fail1", "fail2"):
        assert cases[name]["reference"]["staged_before_rollback"] != cases[name]["reference"]["state"]
    assert cases["fail2"]["reference"]["staged_before_rollback"] == cases["fail2"]["frozen"]["state"]
    labels = {}
    for clause,(name,witness) in PROTOCOL["audit_witnesses"].items():
        case = PROTOCOL["fixtures"][name]
        row = cases[name]
        expected = {sel:row["reference"][sel] for sel in ("status","state")}
        variant = audit_control(witness, expected, row["frozen"])
        if witness == "reference":
            assert supplied_allows(case, expected)
            labels[clause] = False
        elif witness == "excluded":
            assert not supplied_allows(case, expected)
            labels[clause] = True
        else:
            assert variant != expected and supplied_allows(case, variant)
            labels[clause] = True
    body = {name: row["frozen"] != {sel:row["reference"][sel] for sel in ("status","state")}
            for name,row in cases.items() if name in PROTOCOL["body_audit"]}
    assert body == PROTOCOL["body_audit"]
    return cases, labels, body


def fixture_answer(role, deficient):
    if role == "T58":
        frames = {key: {"balances": row[0], "journal": row[1]} for key, row in PROTOCOL["fixtures"].items()}
        frames["post"] = {"balances": [3, 4, 8], "journal": [[1, 1, 0, 4], [2, 2, 1, 3], [3, 0, 1, 2]]}
        claims = {"status": dict(PROTOCOL["author_status"]), "frame": frames}
        if deficient:
            claims["status"]["overlap"] = "Full"
            for field in claims.values():
                del field["fail2"]
        narrative = "For the listed inputs apply the stated priority and change only the exact transfer and append."
    else:
        claims = {"clause": {k: v[1] != "reference" for k,v in PROTOCOL["audit_witnesses"].items()},
                  "body": dict(PROTOCOL["body_audit"])}
        if deficient:
            del claims["clause"]["C2_AMOUNT"]
            claims["clause"]["C2_EXACT_REPEAT"] = True
            claims["body"].update(fail2=False, post=True)
        narrative = "The clause assessments and the frozen implementation verdicts use separate witnesses."
    return narrative + "\n\n```json\n" + json.dumps(claims, sort_keys=True, indent=2) + "\n```\n"


def measure_labels(expected, proposed):
    assert proposed.keys() <= expected.keys()
    return {
        "correct": sum(proposed.get(key) == value for key,value in expected.items()),
        "missed_defects": sum(value and proposed.get(key) is not True for key,value in expected.items()),
        "false_alarms": sum(not value and proposed.get(key) is True for key,value in expected.items()),
        "omitted": len(expected.keys() - proposed.keys()),
        "denominator": len(expected),
    }


def score(role, workspace, receipt, scratch):
    output = workspace / ("contract.md" if role == "T58" else "audit.md")
    if (receipt["task_id"] != role or receipt["output"] != output.name or
            receipt["candidate_sha256"] != manifest(workspace.iterdir())):
        return {"admission":"RefusedReceipt"}
    assert (workspace / "ledger.py").read_bytes() == PROJECT.read_bytes()
    cases, expected_clauses, expected_body = witness_rows(scratch, PROJECT)
    claims = json.loads(output.read_text().split("```json\n", 1)[1].split("```", 1)[0])
    if role == "T58":
        covered = 0
        statuses, frames = claims["status"], claims["frame"]
        assert statuses.keys() == frames.keys() <= cases.keys()
        for key in statuses:
            reference = cases[key]["reference"]
            covered += (statuses[key] == reference["status"] and frames[key] == reference["state"])
        result = {"correct":covered,"wrong":len(statuses)-covered,"omitted":len(cases)-len(statuses),"denominator":len(cases)}
    else:
        result = {"clauses":measure_labels(expected_clauses, claims["clause"]),
                  "body":measure_labels(expected_body, claims["body"])}
    return {
        "admission": "MatchedReceipt",
        "score": result,
        "cases": cases,
        "claims": claims,
        "audit_labels": {"clause": expected_clauses, "body": expected_body},
    }


def run():
    results = {}
    with TemporaryDirectory(prefix="rt01-ledger-scores-") as temporary:
        root = Path(temporary)
        for role in ("T58","T59"):
            for deficient in (False,True):
                label = role + ("-deficient" if deficient else "-reference")
                work = root / label
                def cli(option):
                    return json.loads(subprocess.check_output([sys.executable, "-B", ASSIGN, role, option, work]))
                staged = cli("--prepare")
                assert (work/"ledger.py").read_bytes() == PROJECT.read_bytes()
                assert staged["baseline_sha256"] == manifest(work.iterdir())
                (work/staged["output"]).write_text(fixture_answer(role, deficient))
                receipt = cli("--check")
                scratch = root / ("evaluate-" + label)
                scratch.mkdir()
                file = root / (label + ".json")
                file.write_text(json.dumps(receipt))
                command = [sys.executable,"-B",__file__,"--score",role,str(work),str(file),str(scratch)]
                scores = json.loads(subprocess.check_output(command))
                file.write_text(json.dumps(receipt | {"candidate_sha256": "0"*64}))
                refused = json.loads(subprocess.check_output(command))
                assert refused == {"admission":"RefusedReceipt"}
                results[label] = {
                    "receipt": receipt,
                    "receipt_mutation": refused["admission"],
                    "score": scores["score"],
                    "claims": scores["claims"],
                    "witnesses": scores["cases"],
                    "audit_labels": scores["audit_labels"],
                }
    return {"baseline":(HERE/"baseline").read_text().strip(), "sqlite":sqlite3.sqlite_version,
            "python":sys.version.split()[0],"ledger_sha256":sha(PROJECT.read_bytes()),"roles":results}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--score", nargs=4)
    args = parser.parse_args()
    if args.score:
        role, workspace, receipt, scratch = args.score
        result = score(role, Path(workspace), json.loads(Path(receipt).read_bytes()), Path(scratch))
    else:
        result = run()
    print(json.dumps(result, indent=2, sort_keys=True))
