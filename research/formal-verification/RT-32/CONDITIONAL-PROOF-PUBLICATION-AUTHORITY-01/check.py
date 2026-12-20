#!/usr/bin/env python3
"""Check actual Lean role chains and compare isolated closed publication policies."""

import argparse
from contextlib import closing
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import sqlite3
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PIN = "e30753e6d1423cb9598368103632b0d37a4ac687"
PRIOR = "research/formal-verification/RT-32/CALLER-EVIDENCE-STATES-01"
LEAN_SHA256 = "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
ROLES = ("local", "provider", "leaf")
POLICIES = ("closed-only", "conditional-draft")


def require(condition, detail):
    if not condition:
        raise SystemExit(f"Conditional publication evidence mismatch: {detail}")


def digest(data):
    return sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def git_file(path):
    return subprocess.check_output(["git", "show", f"{PIN}:{path}"])


@dataclass(frozen=True)
class Checked:
    role: str
    subject: tuple
    theorem: str
    module: str


def kernel_check(lean, temporary):
    """Recompile the original exact rules and the new concrete declarations."""
    require(digest(lean.read_bytes()) == LEAN_SHA256, "exact Lean binary")
    checked_original = json.loads(git_file(f"{PRIOR}/evidence.json"))
    for name, expected in checked_original["sources_sha256"].items():
        content = git_file(f"{PRIOR}/{name}")
        require(digest(content) == expected, (name, "original exact fixture"))
        (temporary / name).write_bytes(content)
    for name in ("Fixture.lean", "WrongBinding.lean"):
        (temporary / name).write_bytes((HERE / name).read_bytes())

    old = subprocess.check_output([sys.executable, "-B", str(temporary / "run.py")])
    require(json.loads(old) == checked_original, "original exact model receipt")
    compiler_env = {"LC_ALL": "C", "LEAN_PATH": str(temporary)}

    def lean_run(args, ok=True):
        return subprocess.run([str(lean), "-DwarningAsError=true", *args], cwd=temporary,
                              env=compiler_env, capture_output=True, check=ok, text=True)

    rules = lean_run(["-o", "Discharge.olean", "Discharge.lean"])
    require(rules.stdout.encode() == (temporary / "axioms.txt").read_bytes(), "original kernel axiom list")
    concrete = lean_run(["-o", "Fixture.olean", "Fixture.lean"])
    names = ("callerLocal", "leafOld", "leafCurrent", "providerOld", "providerCurrent",
             "closedOld", "closedCurrent", "staleProvider", "staleImport")
    rows = concrete.stdout.splitlines()
    require(rows[:len(names)] ==
            [f"'AuthorityFixture.{name}' does not depend on any axioms" for name in names], "exact axiom-free roles")
    tuples = [tuple(map(int, re.findall(r"\d+", line))) for line in rows[len(names):]]
    require(tuples == [(1, 101, 17, 301), (2, 102, 17, 302)], "compiled generation/provider/Contract/import keys")
    wrong = lean_run(["WrongBinding.lean"], ok=False)
    require(wrong.returncode == 1 and wrong.stdout.count("error: Type mismatch") == 2 and
            all(term in wrong.stdout for term in ("Leaf old", "Leaf current", "Provider old", "Provider current")),
            "kernel rejects two wrong exact premise types")
    module = digest((temporary / "Fixture.olean").read_bytes())
    imported = digest((temporary / "Discharge.olean").read_bytes())
    local = Checked("local", (), "AuthorityFixture.callerLocal", module)
    keys = dict(zip(("old", "current"), tuples, strict=True))
    receipts = {
        key: [local, Checked("provider", subject, f"AuthorityFixture.provider{key.title()}", module),
              Checked("leaf", subject, f"AuthorityFixture.leaf{key.title()}", module)]
        for key, subject in keys.items()
    }
    return keys, receipts, {
        "tool_sha256": LEAN_SHA256, "lean": lean_run(["--version"]).stdout.strip(),
        "source_sha256": {name: digest((temporary / name).read_bytes())
                          for name in ("Discharge.lean", "Fixture.lean", "WrongBinding.lean")},
        "original_role_rules_receipt_sha256": digest(git_file(f"{PRIOR}/evidence.json")),
        "original_role_rules_replay": True, "modules_sha256": {"fixture": module, "imported_rules": imported},
        "axiom_reports": rows[:len(names)], "checked_keys": keys, "wrong_binding_refusals": 2,
    }


def classify(subject, receipts, diagnostic=None):
    """Return exact local status and transitive role closure before policy admission."""
    expected = {"local": (), "provider": subject, "leaf": subject}
    present = {}
    for role in ROLES:
        offers = [item.subject for item in receipts if item.role == role]
        if diagnostic == ("conflict", role):
            # A simulated dispute flag can suspend closure but never supplies proof.
            present[role] = "conflict"
        elif expected[role] in offers:
            present[role] = "checked"
        elif offers:
            present[role] = "stale"
        elif diagnostic == ("unknown", role):
            present[role] = "unknown"
        else:
            present[role] = "missing"
    closure = next((f"{present[role]}-{role}" for role in ROLES if present[role] != "checked"), "closed")
    return present, closure


def display(policy, local, closure, permitted):
    """Offer a conditional or inactive view without marking it as a closed result."""
    if permitted and closure == "closed":
        return "closed-evidence"
    if policy == "closed-only" or local != "checked":
        return "hidden"
    if not permitted:
        return "inactive-draft"
    if closure.startswith("conflict-"):
        return "disputed-draft"
    return "conditional-draft"


def publish(db, provided, eligible, fixture_subject, generation, expected_parent):
    """Check current exact scope, authority and predecessor atomically within the local fixture."""
    db.execute("BEGIN IMMEDIATE")
    current_subject, current_generation, allowed = db.execute(
        "SELECT subject, generation, allowed FROM policy").fetchone()
    parent = db.execute("SELECT coalesce(max(seq), 0) FROM history").fetchone()[0]
    if not allowed or current_generation != generation:
        outcome = "revoked"
    elif current_subject != canonical(fixture_subject):
        outcome = "stale-request"
    elif parent != expected_parent:
        outcome = "stale-parent"
    else:
        outcome = eligible if eligible != "closed" else "published"
    if outcome == "published":
        theorem_manifest = [record.__dict__ for record in provided if record.subject in ((), fixture_subject)]
        db.execute("INSERT INTO history VALUES (?, ?, ?, ?, ?)",
                   (parent + 1, current_subject, generation, parent, digest(canonical(theorem_manifest).encode())))
        db.commit()
    else:
        db.rollback()
    return outcome


def scenario(name, keys, full):
    """Select only available kernel-checked receipts or explicit fixture diagnostics."""
    binding = "old" if name in ("exact-old", "rebound-between-preview-and-commit") else "current"
    subject = keys[binding]
    checked = list(full[binding])
    diagnostic = None
    if name.startswith("missing-"):
        role = name.removeprefix("missing-")
        checked = [item for item in checked if item.role != role]
    elif name in ("stale-provider", "stale-leaf"):
        role = name.removeprefix("stale-")
        checked = [item for item in checked if item.role != role]
        checked.extend(item for item in full["old"] if item.role == role)
    elif name == "wrong-import":
        subject = (*subject[:3], keys["old"][3])
    elif name == "unknown-leaf":
        checked = [item for item in checked if item.role != "leaf"]
        diagnostic = ("unknown", "leaf")
    elif name == "later-unknown":
        diagnostic = ("unknown", "leaf")
    elif name == "fixture-conflict":
        diagnostic = ("conflict", "provider")
    return subject, checked, diagnostic


def experiment(path, name, keys, full, policy):
    """Observe controlled operation order in a disposable SQLite database."""
    subject, checked, diagnostic = scenario(name, keys, full)
    statuses, closure = classify(subject, checked, diagnostic)
    parent = 1 if name == "stale-parent" else 0
    with closing(sqlite3.connect(path)) as db:
        db.executescript("""
            CREATE TABLE policy (subject TEXT NOT NULL, generation INTEGER NOT NULL, allowed INTEGER NOT NULL);
            CREATE TABLE history (seq INTEGER PRIMARY KEY, subject TEXT NOT NULL, generation INTEGER NOT NULL,
                parent INTEGER NOT NULL, evidence TEXT NOT NULL);
        """)
        db.execute("INSERT INTO policy VALUES (?, 1, 1)", (canonical(subject),))
        db.commit()

        def revoke():
            db.execute("UPDATE policy SET generation = generation + 1, allowed = 0")
            db.commit()

        if name == "revoked-before-preview":
            revoke()
        allowed_before = bool(db.execute("SELECT allowed FROM policy").fetchone()[0])
        prior_display = display(policy, statuses["local"], closure, allowed_before)
        # This intentionally stale recommendation never calls the publication gate.
        preview_recommendation = allowed_before and closure == "closed" and parent == 0
        if name == "revoked-between-preview-and-commit":
            revoke()
        if name == "rebound-between-preview-and-commit":
            db.execute("UPDATE policy SET subject = ?", (canonical(keys["current"]),))
            db.commit()
        result = publish(db, checked, closure, subject, 1, parent)
        before_revoke = db.execute("SELECT * FROM history ORDER BY seq").fetchall()
        if name == "closed-then-revoked":
            revoke()
        after_revoke = db.execute("SELECT * FROM history ORDER BY seq").fetchall()
        require(before_revoke == after_revoke, (name, "revocation must preserve the historical row"))
    with closing(sqlite3.connect(path)) as reopened:
        active_key, current_generation, allowed = reopened.execute(
            "SELECT subject, generation, allowed FROM policy").fetchone()
        rows = reopened.execute("SELECT * FROM history ORDER BY seq").fetchall()
        require(rows == after_revoke, "exact reopened historical bytes")
        active = bool(allowed and rows and rows[-1][1] == active_key and rows[-1][2] == current_generation)
        final_roles, final_closure = classify(tuple(json.loads(active_key)), checked, diagnostic)
        later_display = display(policy, final_roles["local"], final_closure, allowed)
    return {
        "policy": policy, "local": statuses["local"], "roles": statuses, "composition": closure,
        "current_roles": final_roles, "current_composition": final_closure,
        "preview_display": prior_display, "final_display": later_display, "publication": result,
        "history": rows, "currently_applicable_history": active,
        "nonpublishing_preview_recommendation": preview_recommendation,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lean", type=Path, required=True)
    selection = parser.parse_args()
    expected_bytes = (HERE / "cases.json").read_bytes()
    oracle = json.loads(expected_bytes)
    expected = oracle["rows"]
    records = {}
    with tempfile.TemporaryDirectory() as directory:
        temp = Path(directory)
        compiled = temp / "lean"
        compiled.mkdir()
        keys, receipts, identities = kernel_check(selection.lean.resolve(), compiled)
        for name, want in expected.items():
            cases = []
            for policy in POLICIES:
                observed = experiment(temp / f"{name}-{policy}.sqlite", name, keys, receipts, policy)
                signature = [observed["local"], observed["composition"], observed["publication"],
                             len(observed["history"]), observed["currently_applicable_history"],
                             observed["nonpublishing_preview_recommendation"]]
                require(signature == want, (name, policy, signature))
                cases.append(observed)
            require(cases[0]["history"] == cases[1]["history"], (name, "display cannot change publication"))
            for phase in ("preview", "final"):
                conditional = set(oracle["conditional_preview_ids"])
                inactive = set(oracle["inactive_preview_ids"])
                if phase == "final":
                    conditional.update(oracle["conditional_final_additional_ids"])
                    inactive.update(oracle["inactive_final_additional_ids"])
                projection = (["hidden", "conditional-draft"] if name in conditional else
                              ["hidden", "inactive-draft"] if name in inactive else
                              ["hidden", "disputed-draft"] if name == "fixture-conflict" else
                              ["hidden", "hidden"] if name == "missing-local" else
                              ["closed-evidence", "closed-evidence"])
                require([row[f"{phase}_display"] for row in cases] == projection,
                        (name, phase, "independent display expectation"))
            records[name] = cases
    print(json.dumps({"schema": "llmlang.rt32.conditional-proof-publication.v1", "baseline": PIN,
                      "sqlite": sqlite3.sqlite_version, "python": platform.python_version(),
                      "case_oracle_sha256": digest(expected_bytes), "kernel": identities,
                      "independent_policy_observations": records}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
