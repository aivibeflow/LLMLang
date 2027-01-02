"""Exact identity checks for the separately registered U135 proof workload."""

from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess

MODE = "literal-shared-postcondition"
POSTCONDITION = "result >= -1"
N = 100
REGISTRATION = ("research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/"
                "proof-workload-registration.json")
ROUNDS = (("instrumented", "control"), ("control", "instrumented"), ("instrumented", "control"))
STAGES = ("server_open", "authoring_create", "authoring_apply", "verification",
          "authoring_commit", "migration", "migrated_load")
ROLES = ("Boogie", "Z3", "dotnet")
PAIR_EXCLUSIONS = {
    "functional_proof": ["legacy_snapshot"],
    "proof_audit": ["legacy_snapshot", "mapping_sha256"],
    "migrated_run": ["checked_at", "run_id"],
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(text):
    require(isinstance(text, str) and re.fullmatch(r"[0-9a-f]{64}", text), "expected exact SHA-256")
    return text


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def load_registration(amendment, subject, harness, original, helper):
    """Read immutable reviewed inputs. User flags alone cannot opt an experiment in."""
    for commit in (amendment, subject, harness):
        require(isinstance(commit, str) and re.fullmatch(r"[0-9a-f]{40}", commit)
                and git("cat-file", "-t", commit) == "commit", "expected full Git commit")
    require(subject != amendment and harness != amendment, "publication order is subject, amendment, harness")
    for earlier, later in ((original, amendment), (helper, amendment), (subject, amendment), (amendment, harness)):
        require(subprocess.run(["git", "merge-base", "--is-ancestor", earlier, later]).returncode == 0,
                "registered revision ancestry differs")
    record = json.loads(git("show", f"{amendment}:{REGISTRATION}"))
    require(set(record) == {"schema", "workload", "subject_revision", "suite", "n", "seed",
                            "rounds", "instrumented_stages", "tools", "executables", "pair_exclusions"},
            "unrecognized proof workload registration schema")
    require((record["schema"], record["workload"], record["subject_revision"], record["suite"],
             record["n"], record["seed"], record["rounds"], record["instrumented_stages"]) ==
            (1, MODE, subject, "migration", N, 0, [list(arms) for arms in ROUNDS], list(STAGES)),
            "registered workload and fixed sample schedule differ")
    require(record["pair_exclusions"] == PAIR_EXCLUSIONS, "registered pair projection differs")
    require(set(record["tools"]) == set(ROLES), "registered tool roles differ")
    for tool in record["tools"].values():
        require(set(tool) == {"version", "sha256"} and isinstance(tool["version"], str) and tool["version"],
                "incomplete registered tool identity")
        digest(tool["sha256"])
    require(set(record["executables"]) == {"migration", "audit"}, "registered subject executable roles differ")
    for executable in record["executables"].values():
        digest(executable)
    return {"amendment_revision": amendment, "harness_revision": harness, "registration": record}


def verify_harness(revision, files, file_digest):
    base = str(Path(REGISTRATION).parent)
    for name, path in files.items():
        raw = subprocess.check_output(["git", "show", f"{revision}:{base}/{name}"])
        require(file_digest(path) == sha256(raw).hexdigest(), f"loaded {name} differs from harness revision")


def verify_machine(proof, machine):
    record = proof["registration"]
    actual = machine["proof_tools"]
    require(set(actual) == set(ROLES), "machine proof tool roles differ")
    for role, expected in record["tools"].items():
        observed = actual[role]
        require(set(observed) == {"path", "version", "sha256"}, "invalid machine tool identity")
        require(Path(observed["path"]).is_absolute(), "expected absolute measured tool path")
        require({name: observed[name] for name in ("version", "sha256")} == expected,
                f"machine {role} differs from registration")
    for role, executable in record["executables"].items():
        require(machine["executables"][role] == executable, f"subject {role} differs from registration")


def ensure_observer_run(run, attempt_command, machine, discovery):
    """Join the raw RSS subject and helper roles to the registered proof campaign."""
    command = attempt_command[-5:]
    require(command[1:] == ["--ignored", "--exact", "large_spg_migration_scale", "--test-threads=1"]
            and Path(command[0]).is_absolute(), "unexpected proof migration command")
    require(run["kind"] == "run" and run["command"] == command,
            "observer journal does not describe the expected proof attempt")
    executable = run["executable"]
    require(executable["path"] == command[0]
            and executable["sha256"] == machine["executables"]["migration"],
            "observer journal used a different proof migration executable")
    require(run.get("helper_discovery") == discovery,
            "observer journal used a different proof discovery cap profile")
    tools = run["tools"]
    require(tools.get("dotnet") is None and tools.get("boogie_target") is None,
            "observer journal used managed helper matching in the direct apphost campaign")
    for role in ("Boogie", "Z3"):
        observed = tools[role.lower()]
        expected = machine["proof_tools"][role]
        require((observed["path"], observed["sha256"]) == (expected["path"], expected["sha256"]),
                f"observer journal used a different proof {role} role")


def runtime(machine, registered, file_digest):
    """Capture an explicit .NET apphost framework and match the verifier tools by role."""
    tools = {}
    for role, env in (("Boogie", "BOOGIE"), ("Z3", "Z3")):
        executable = Path(os.environ[env]).resolve(strict=True)
        tools[role] = machine["tools"][Path(os.environ[env]).name]
        require(tools[role]["path"] == str(executable), f"{role} must be a direct identified executable")
    base = Path(os.environ.get("DOTNET_ROOT_X64") or os.environ["DOTNET_ROOT"]).resolve(strict=True)
    host = (base / "dotnet").resolve(strict=True)
    require(host.parent == base, "registered .NET host must belong to the selected runtime root")
    version = registered["registration"]["tools"]["dotnet"]["version"]
    listing = subprocess.check_output([host, "--list-runtimes"], text=True)
    frameworks = [line.rsplit(" ", 1)[0]
                  for line in listing.splitlines() if line.startswith("Microsoft.NETCore.App ")]
    require(frameworks == [f"Microsoft.NETCore.App {version}"], "registered apphost runtime is not uniquely installed")
    tools["dotnet"] = {"path": str(host), "version": version, "sha256": file_digest(host)}
    machine["proof_tools"] = tools
    verify_machine(registered, machine)


def ensure_proof(timings, package, mapping_bytes, size, tools):
    """Check each arm in isolation before comparing deterministic semantic identities."""
    require(timings["workload"] == MODE and package["suite"] == "migration"
            and package["n"] == size, "proof workload differs")
    proof, audit = timings["functional_proof"], package["proof_audit"]
    require(proof["status"] == "VERIFIED" and proof["postcondition"] == audit["postcondition"] == POSTCONDITION
            and audit["workload"] == MODE, "required shared postcondition was not verified")
    require(digest(proof["legacy_snapshot"]) == digest(audit["legacy_snapshot"]) == timings["legacy_snapshot"],
            "legacy snapshot differs across proof and mapping")
    require(digest(proof["entry_implementation"]) == digest(audit["legacy_entry"]), "legacy entry differs")
    require(digest(proof["provided_contract_hash"]) == digest(audit["provided_contract_hash"]),
            "provided contract differs")
    digest(audit["rule_hash"])
    require(sha256(mapping_bytes).hexdigest() == audit["mapping_sha256"], "raw mapping differs from audited mapping")
    digest(proof["boogie_source_sha256"])
    for role in ("Boogie", "Z3"):
        observed = proof["tools"][role]
        require((observed["executable_sha256"], observed["version"]) ==
                (tools[role]["sha256"], tools[role]["version"]), f"proof {role} differs from machine")
    submitted, legacy, migrated = proof["submitted_identities"], proof["checks"], audit["body_checks"]
    roster = {"main", "plain"} | {f"f{i}" for i in range(size)}
    require(submitted.keys() == roster and submitted["plain"] == proof["provided_contract_hash"]
            and submitted["main"] == proof["entry_implementation"], "submitted proof fixture roster differs")
    expected = {digest(value) for local, value in submitted.items() if local != "plain"}
    require(len(expected) == size + 1 and legacy.keys() == expected,
            "missing or duplicate submitted/checked legacy implementations")
    require(len(migrated) == size + 1 and migrated[package["entry_impl_hash"]]["seeded_value"] == -1,
            "migrated entry or roster differs")
    require(Counter(row["legacy_implementation"] for row in migrated.values()) == Counter(expected),
            "migration is not a bijection over submitted proof implementations")
    require(Counter(row["seeded_value"] for row in migrated.values()) == Counter(range(-1, size)),
            "migrated literal workload differs")
    obligations, runs, tools_used = set(), set(), set()
    for new, row in migrated.items():
        digest(new)
        digest(row["body_hash"])
        digest(row["verification_context_hash"])
        value = row["seeded_value"]
        old = submitted["main" if value == -1 else f"f{value}"]
        require(old == row["legacy_implementation"], "mapped implementation has a different literal")
        outcome = legacy[old]
        identity = outcome["identity"]
        require(identity["implementation_hash"] == old and
                identity["provided_contract_hash"] == identity["required_or_public_contract_hash"] == submitted["plain"],
                "legacy proof identity differs")
        require((outcome["body"], outcome["refinement"]) == ("verified", "verified") and
                all(outcome["domains"][role]["status"] == "inhabited" for role in ("provided", "public")) and
                all(isinstance(outcome[f"{part}_procedure"], str) and outcome[f"{part}_procedure"]
                    for part in ("body", "refinement")), "legacy backend check unresolved")
        run = row["run"]
        obligation = digest(row["obligation_hash"])
        require(run["status"] == "VERIFIED" and run["obligation_hash"] == obligation,
                "migrated body obligation has no verified run")
        obligations.add(obligation)
        runs.add(digest(run["run_id"]))
        tools_used.add(digest(run["toolchain_digest"]))
    require(len(obligations) == len(runs) == size + 1 and len(tools_used) == 1,
            "migrated proof references are not one-to-one under one tool digest")


def pair_projection(row):
    """Ignore only per-run clock/history identities, checked separately in each arm."""
    package = {key: value for key, value in row["package"].items() if key != "proof_audit"}
    audit = row["package"]["proof_audit"]
    package["proof_audit"] = {key: value for key, value in audit.items()
                              if key not in PAIR_EXCLUSIONS["proof_audit"] and key != "body_checks"}
    package["proof_audit"]["body_checks"] = {
        key: value | {"run": {key: field for key, field in value["run"].items()
                              if key not in PAIR_EXCLUSIONS["migrated_run"]}}
        for key, value in audit["body_checks"].items()
    }
    proof = {key: value for key, value in row["timings"]["functional_proof"].items()
             if key not in PAIR_EXCLUSIONS["functional_proof"]}
    return package, proof
