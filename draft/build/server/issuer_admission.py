"""Owner administration for the optional server issuer-admission feature."""
from contextlib import closing, contextmanager
import json
from pathlib import Path
import secrets
import sqlite3

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from premise_authority import digest, encode, pin, require


def initialize(state, issuers, quorum):
    """Provision a new, offline state directory before first daemon startup."""
    keys = sorted(issuers)
    require(type(quorum) is int and 1 <= quorum <= len(keys) == len(set(keys)))
    for key in keys:
        Ed25519PublicKey.from_public_bytes(bytes.fromhex(pin(key)))
    policy = dict(keys=keys, quorum=quorum, instance=secrets.token_hex(32))
    state = Path(state)
    state.mkdir(mode=0o700)
    (state / "issuer-policy").write_text(digest(policy))
    with closing(sqlite3.connect(state / "issuers.sqlite3")) as db, db:
        db.executescript("""
            CREATE TABLE policy(id INTEGER PRIMARY KEY CHECK(id=1), body TEXT NOT NULL);
            CREATE TABLE votes(claim TEXT NOT NULL, role TEXT NOT NULL, issuer TEXT NOT NULL,
                approve INTEGER NOT NULL CHECK(approve IN (0,1)), signature TEXT NOT NULL,
                PRIMARY KEY(claim, role, issuer, approve));
            CREATE TABLE revoked(issuer TEXT PRIMARY KEY);
        """)
        db.execute("INSERT INTO policy VALUES (1,?)", (encode(policy).decode(),))
    return policy


@contextmanager
def transaction(state):
    root = Path(state).resolve()
    with closing(sqlite3.connect((root / "issuers.sqlite3").as_uri() + "?mode=rw", uri=True)) as db, db:
        db.execute("BEGIN IMMEDIATE")
        policy = json.loads(db.execute("SELECT body FROM policy WHERE id=1").fetchone()[0])
        require(digest(policy) == (root / "issuer-policy").read_text())
        yield db, policy


def ballot(subject, role, approve):
    """Sign only after reviewing the exact subject returned by verify_workspace."""
    require(subject["domain"] == "llmlang-issuer-admission/v1")
    require(pin(role) in subject["roles"] and type(approve) is bool)
    return encode(["llmlang-issuer-vote/v1", digest(subject), role, approve])


def submit(state, subject, role, issuer, approve, signature):
    with transaction(state) as (db, policy):
        require(subject["policy"] == digest(policy) and issuer in policy["keys"])
        require(not db.execute("SELECT 1 FROM revoked WHERE issuer=?", (issuer,)).fetchone())
        raw = bytes.fromhex(signature)
        require(raw.hex() == signature)
        Ed25519PublicKey.from_public_bytes(bytes.fromhex(issuer)).verify(raw, ballot(subject, role, approve))
        db.execute("INSERT INTO votes VALUES (?,?,?,?,?)", (digest(subject), role, issuer, approve, signature))


def revoke(state, issuer):
    """Permanently withdraw this local issuer's grants and objections."""
    with transaction(state) as (db, policy):
        require(issuer in policy["keys"])
        db.execute("INSERT INTO revoked VALUES (?)", (issuer,))
