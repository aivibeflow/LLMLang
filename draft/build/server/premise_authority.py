"""Local claim publication for verified single-export scalar call graphs.

The database owner selects issuers and trusts the server connection. Only
detached votes cross the issuer boundary. No operation grants SPG authority.
"""
from contextlib import closing, contextmanager
from hashlib import sha256
import json
from pathlib import Path
import re
import sqlite3

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


def encode(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, allow_nan=False,
                      separators=(",", ":")).encode()


def digest(value):
    return sha256(encode(value)).hexdigest()


def require(test):
    if not test:
        raise ValueError("invalid or unsupported premise evidence")


def pin(value):
    require(re.fullmatch("[0-9a-f]{64}", value))
    return value


def capture(client, workspace_id, revision):
    """Run the ordinary MCP gates, including commit. Return a trusted transcript."""
    events = []

    def call(tool, args):
        response = client.call_tool(tool, args)
        require(not response.get("isError"))
        result = response["structuredContent"]
        events.append([tool, args, result])
        return result

    scope = dict(workspace_id=workspace_id, expected_revision=revision)
    preview = call("verify_workspace", scope)
    require(preview["report"]["ok"] is True and
            preview["report"]["report"]["status"] == "VERIFIED")
    published = call("commit_workspace", scope)
    call("inspect_spg", dict(snapshot_id=published["snapshot_id"]))
    subjects(events)
    return events


def subjects(events):
    """Derive all required votes from a trusted capture, never from a vote."""
    (verify, scope, preview), (commit, args, receipt), (inspect, address, spg) = events
    require((verify, commit, inspect) == ("verify_workspace", "commit_workspace", "inspect_spg"))
    require(scope == args == dict(workspace_id=preview["workspace_id"],
                                  expected_revision=preview["revision"]))
    require(receipt["revision"] == preview["revision"] and
            address == dict(snapshot_id=pin(receipt["snapshot_id"])))
    report = preview["report"]["report"]
    require(preview["report"]["ok"] is True and preview["failures"] == [] and
            report["status"] == report["scalar_status"] == "VERIFIED" and
            report["primitive_boundaries"] == [] and not spg["manifest"]["dependencies"])
    pin(report["boogie_source_sha256"])
    tables = spg["tables"]
    binding, = tables["bindings"].values()
    root = binding["implHash"]
    public = tables["interfaces"][binding["interfaceHash"]]["publicContractHash"]
    functions = tables["functions"]
    graph = {key: set() for key in functions}
    expected = {("public_refinement", root, None, public)}
    for key, row in functions.items():
        require(pin(key) == row["implHash"] and row["arch"] == row["os"] == "")
        expected.add(("body_conformance", key, None, None))
    edges = {(e["caller"], e["callee"], e["required_contract_hash"])
             for e in spg["call_graph"]["edges"]}
    require(edges and edges == {(c["caller_impl_hash"], c["callee_impl_hash"],
                                 c["required_contract_hash"]) for c in report["calls"]})
    for caller, callee, contract in edges:
        graph[caller].add(callee)
        expected.add(("call_compatibility", caller, callee, contract))

    # Reject cycles, disconnected definitions and unsupported extra obligations.
    seen = set()
    pending = [root]
    while pending:
        node = pending.pop()
        if node not in seen:
            seen.add(node)
            pending.extend(graph[node])
    require(seen == set(functions))
    while graph:
        leaves = {k for k, v in graph.items() if not v}
        require(leaves)
        graph = {k: v - leaves for k, v in graph.items() if k not in leaves}

    runs = {}
    for rid in preview["run_ids"]:
        run = tables["verification_runs"][rid]
        oid = run["obligationHash"]
        require(oid not in runs and run["status"] == "VERIFIED" and
                rid == run["runId"] == digest(["llmlang-verification-run/v2", oid,
                    "VERIFIED", pin(run["toolchainDigest"]), run["checkedAt"]]))
        runs[oid] = rid
    obligations = tables["verification_obligations"]
    require(set(runs) == set(obligations))
    premises = {}
    for oid, row in obligations.items():
        body = {re.sub("[A-Z]", lambda m: "_" + m[0].lower(), k): v
                for k, v in row.items() if k != "obligationHash"}
        require(row["obligationHash"] == oid == digest(["llmlang-verification-obligation/v1", body]))
        kind, caller = row["kind"], row["callerImplHash"]
        expected.remove((kind, caller, row.get("calleeImplHash"),
                         row.get("callerRequiredContractHash", row.get("publicContractHash"))))
        if kind == "call_compatibility" or caller != root:
            premises[oid] = runs[oid]
    require(not expected)
    return digest(["llmlang-local-claim/v1", events]), premises


def ballot(claim, obligation, approve):
    require(type(approve) is bool)
    return encode(["llmlang-premise-vote/v1", pin(claim), pin(obligation), approve])


def initialize(path, issuers, quorum):
    """Create a new private store. Its issuer policy is immutable."""
    keys = sorted(issuers)
    require(type(quorum) is int and 1 <= quorum <= len(keys) == len(set(keys)))
    for key in keys:
        Ed25519PublicKey.from_public_bytes(bytes.fromhex(pin(key)))
    Path(path).touch(mode=0o600, exist_ok=False)
    with closing(sqlite3.connect(path)) as db, db:
        db.executescript("""
            CREATE TABLE policy(keys TEXT, quorum INTEGER);
            CREATE TABLE claims(id TEXT PRIMARY KEY, events BLOB);
            CREATE TABLE votes(claim TEXT, obligation TEXT, issuer TEXT, approve INTEGER,
                               signature TEXT, PRIMARY KEY(claim, obligation, issuer, approve));
            CREATE TABLE revoked(issuer TEXT PRIMARY KEY);
            CREATE TABLE history(id TEXT PRIMARY KEY, claim TEXT, receipt BLOB);
        """)
        db.execute("INSERT INTO policy VALUES (?,?)", (json.dumps(keys), quorum))


@contextmanager
def transaction(path):
    with closing(sqlite3.connect(Path(path).resolve().as_uri() + "?mode=rw", uri=True)) as db, db:
        db.execute("BEGIN IMMEDIATE")
        (keys, quorum), = db.execute("SELECT * FROM policy")
        yield db, json.loads(keys), quorum


def register(path, events):
    """Owner-only ingestion of capture() output, never untrusted JSON."""
    claim, premises = subjects(events)
    with transaction(path) as (db, _, _):
        db.execute("INSERT OR IGNORE INTO claims VALUES (?,?)", (claim, encode(events)))
    return claim, premises


def load(db, claim):
    (raw,), = db.execute("SELECT events FROM claims WHERE id=?", (claim,))
    actual, premises = subjects(json.loads(raw))
    require(actual == claim)
    return premises


def submit(path, claim, obligation, issuer, approve, signature):
    """Persist authenticated grants and objections. Duplicate ballots fail."""
    with transaction(path) as (db, keys, _):
        require(issuer in keys and obligation in load(db, claim))
        require(not db.execute("SELECT 1 FROM revoked WHERE issuer=?", (issuer,)).fetchone())
        Ed25519PublicKey.from_public_bytes(bytes.fromhex(issuer)).verify(
            bytes.fromhex(signature), ballot(claim, obligation, approve))
        db.execute("INSERT INTO votes VALUES (?,?,?,?,?)",
                   (claim, obligation, issuer, approve, signature))


def revoke(path, issuer):
    with transaction(path) as (db, keys, _):
        require(issuer in keys)
        db.execute("INSERT INTO revoked VALUES (?)", (issuer,))


def decide(path, claim, *, publish=False):
    """Atomically resolve current votes. Never accept a preview as authority."""
    with transaction(path) as (db, keys, quorum):
        premises = load(db, claim)
        retired = {key for key, in db.execute("SELECT issuer FROM revoked")}
        grants = {oid: [] for oid in premises}
        conflicts = []
        for oid, key, approval, sig in db.execute(
                "SELECT obligation,issuer,approve,signature FROM votes WHERE claim=? ORDER BY 1,2,3",
                (claim,)):
            require(key in keys and approval in (0, 1) and oid in premises)
            Ed25519PublicKey.from_public_bytes(bytes.fromhex(key)).verify(
                bytes.fromhex(sig), ballot(claim, oid, bool(approval)))
            if key not in retired:
                if approval:
                    grants[oid].append([key, sig])
                else:
                    conflicts.append([oid, key, sig])
        closed = all(len(v) >= quorum for v in grants.values())
        allowed = closed and not conflicts
        receipt = dict(claim=claim, keys=keys, quorum=quorum, runs=premises,
                       consumed={oid: rows[:quorum] for oid, rows in grants.items()})
        published = None
        if publish and allowed:
            published = digest(receipt)
            db.execute("INSERT OR IGNORE INTO history VALUES (?,?,?)",
                       (published, claim, encode(receipt)))
        history = {}
        for rid, raw in db.execute("SELECT id,receipt FROM history WHERE claim=?", (claim,)):
            prior = json.loads(raw)
            require(digest(prior) == rid)
            active = allowed and all(vote in grants[oid] for oid, rows in
                                     prior["consumed"].items() for vote in rows)
            history[rid] = dict(receipt=prior, active=active)
        return dict(local="server-verified", closed=closed, conflicts=conflicts,
                    grants=grants, allowed=allowed, published=published, history=history)
