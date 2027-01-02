"""Compare defensive release admission policies using a local signed ledger."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import sqlite3
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BUILD = HERE.parent / "BUILD-ATTESTATION-01/run.py"
CRYPTO = runpy.run_path(str(BUILD))
GENESIS = "0" * 64
PREDICATE = {"subject_sha256": sha256(b"isolated package").hexdigest(), "recipe": "compiler-fixture/r1",
             "policy": "reviewed-release/r1", "epoch": 1}


def encoded(value):
    """Encode a closed signed fixture predicate with stable field ordering."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode("ascii")


def append(db, statement, head):
    """Advance a local SQLite digest chain with an exact compare-and-swap."""
    db.execute("BEGIN IMMEDIATE")
    actual = db.execute("SELECT sequence, digest FROM head").fetchone()
    if actual != head:
        db.execute("ROLLBACK")
        return None
    seq, previous = head
    payload = statement.payload
    digest = sha256(encoded({"sequence": seq + 1, "previous": previous,
                             "statement_sha256": sha256(payload).hexdigest()})).hexdigest()
    db.execute("INSERT INTO entry VALUES (?, ?, ?, ?)", (seq + 1, previous, digest, payload))
    db.execute("UPDATE head SET sequence=?,digest=?", (seq + 1, digest))
    db.execute("COMMIT")
    return seq + 1, digest


def semantic_view(db):
    """Validate recorded sequence, links and exact statement bytes independently."""
    previous = GENESIS
    payloads = set()
    for expected, (sequence, link, digest, payload) in enumerate(db.execute(
            "SELECT sequence, previous, digest, bytes FROM entry ORDER BY sequence"), 1):
        assert (expected, previous) == (sequence, link)
        required = sha256(encoded({"sequence": sequence, "previous": link,
                                   "statement_sha256": sha256(payload).hexdigest()})).hexdigest()
        assert required == digest
        previous = digest
        payloads.add(sha256(payload).hexdigest())
    state = db.execute("SELECT sequence, digest FROM head").fetchone()
    assert state[1] == previous
    return state, payloads


def decision(openssl, work, authorities, claim, checkpoint, expected, stored, current_epoch):
    """Compare signature-only, exact authority and current witnessed-log policies."""
    verify = CRYPTO["verify"]
    subject, exact = verify(openssl, work, authorities, claim, expected)
    issuer = json.loads(claim.payload)["builder"]
    exact = exact and issuer == "builder" and current_epoch == expected["epoch"]
    state, payloads = stored
    checkpoint_expected = {"subject_sha256": state[1], "sequence": state[0], "epoch": current_epoch}
    _, log_bound = verify(openssl, work, authorities, checkpoint, checkpoint_expected)
    log_bound = log_bound and json.loads(checkpoint.payload)["builder"] == "witness"
    included = sha256(claim.payload).hexdigest() in payloads
    return {"subject_signature": subject, "exact_current_authority": exact,
            "exact_and_witnessed_in_log": exact and log_bound and included}


def exercise(openssl, work):
    """Run fixtures with distinct local keys and measure reopen and revocation results."""
    actors = {role: CRYPTO["keys"](openssl, work, role) for role in ("builder", "witness", "former_builder")}
    authorities = {role: pair[1] for role, pair in actors.items()}

    def signed(role, predicate):
        return CRYPTO["sign"](openssl, work, actors[role][0], {"builder": role, "predicate": predicate})

    def checkpoint(state, epoch=1, role="witness"):
        return signed(role, {"subject_sha256": state[1], "sequence": state[0], "epoch": epoch})

    current = signed("builder", PREDICATE)
    replacement = signed("builder", PREDICATE | {"recipe": "compiler-fixture/r2"})
    unknown_issuer = signed("former_builder", PREDICATE)
    database = work / "ledger.sqlite"
    db = sqlite3.connect(database, isolation_level=None)
    db.execute("PRAGMA journal_mode=WAL")
    db.execute("CREATE TABLE head(sequence INTEGER, digest TEXT)")
    db.execute("CREATE TABLE entry(sequence INTEGER PRIMARY KEY, previous TEXT, digest TEXT, bytes BLOB)")
    db.execute("INSERT INTO head VALUES (0, ?)", (GENESIS,))
    initial, _ = semantic_view(db)
    receipt = checkpoint(initial)

    db.execute("BEGIN IMMEDIATE")
    db.execute("UPDATE head SET sequence=1, digest=?", ("f" * 64,))
    db.close()
    db = sqlite3.connect(database, isolation_level=None)
    try:
        restored = semantic_view(db)
        assert restored == (initial, set())
        before = decision(openssl, work, authorities, current, receipt, PREDICATE, restored, 1)
        first = append(db, current, initial)
        assert first is not None
        conflict = append(db, replacement, initial)
        assert conflict is None
        current_view = semantic_view(db)
        assert current_view[0] == first
        first_checkpoint = checkpoint(first)
        after = decision(openssl, work, authorities, current, first_checkpoint, PREDICATE, current_view, 1)
        second = append(db, replacement, first)
        assert second is not None
    finally:
        db.close()

    with sqlite3.connect(database) as reader:
        live = semantic_view(reader)
    fresh = checkpoint(second)
    cases = {
        "uncommitted_append_reopened": (before, (True, True, False)),
        "committed_with_current_checkpoint": (after, (True, True, True)),
    }
    for name, claim, seal, epoch, expected in (
        ("retained_exact_claim", current, fresh, 1, (True, True, True)),
        ("prior_checkpoint_on_new_head", current, first_checkpoint, 1, (True, True, False)),
        ("checkpoint_from_builder", current, checkpoint(second, role="builder"), 1, (True, True, False)),
        ("known_key_wrong_issuer_role", unknown_issuer, fresh, 1, (True, False, False)),
        ("recorded_recipe_mismatch", replacement, fresh, 1, (True, False, False)),
        ("old_authority_epoch", current, checkpoint(second, epoch=2), 2, (True, False, False)),
    ):
        cases[name] = (decision(openssl, work, authorities, claim, seal, PREDICATE, live, epoch), expected)
    output = {}
    for name, (actual, expected) in cases.items():
        assert tuple(actual.values()) == expected, (name, actual, expected)
        output[name] = actual
    return {"cases": output, "stale_append_refused": conflict is None,
            "uncommitted_head_rolled_back": restored[0] == initial,
            "reopened_head": {"sequence": live[0][0], "sha256": live[0][1]}}


def main():
    """Emit stable verdicts and content digests, excluding temporary key material."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--openssl", default="openssl")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-signed-ledger-") as temporary:
        data = exercise(args.openssl, Path(temporary))
    print(json.dumps({
        "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
        "openssl": subprocess.check_output([args.openssl, "version"], text=True).strip(),
        "source_sha256": {path.name if path != BUILD else "BUILD-ATTESTATION-01/run.py":
                          sha256(path.read_bytes()).hexdigest() for path in (Path(__file__), BUILD)},
        **data,
    }, indent=2))


if __name__ == "__main__":
    main()
