"""Compare three bounded identity designs on the same versioned Git fixtures."""

from dataclasses import dataclass, replace
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
STAMP = "2026-11-25T00:00:00Z"
PROFILES = ("C1-pure", "C2-mutable", "C3-actor", "C4-handler")
SEMANTIC = ("signature", "body", "effect_order", "ownership", "public_contract", "required_contract", "repr")


def canonical(value):
    """Encode this fixture's string-only declaration projection."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode("ascii")


def digest(domain, value):
    """Address an immutable projection under its exact candidate domain."""
    return sha256(domain.encode("ascii") + b"\0" + canonical(value)).hexdigest()


@dataclass(frozen=True)
class Selected:
    """An occurrence with exact value content and distinct management metadata."""

    entity: str
    slot: str
    alias: str
    state: dict

    @property
    def value_hash(self):
        return digest("rt24-fixture/value/1", self.state)

    @property
    def occurrence_hash(self):
        return digest("rt24-fixture/occurrence/1", [self.slot, self.value_hash])


BASE = Selected("entity-a", "public/a", "fetch", {
    "signature": "(I64)->Result<I64>",
    "body": "fetch-v1",
    "effect_order": "read,close",
    "ownership": "release-once",
    "public_contract": "goal-v1",
    "required_contract": "callee-v1",
    "repr": "native-i64",
})
COPY = replace(BASE, entity="entity-b", slot="public/b")
V2 = replace(BASE, state=BASE.state | {"body": "fetch-v2"})
OTHER = replace(COPY, state=COPY.state | {"body": "fetch-branch"})
SPLIT_A = replace(V2, entity="entity-old-path", slot="public/legacy")
SPLIT_B = replace(OTHER, entity="entity-new-path", slot="public/modern")
JOINED = replace(BASE, entity="entity-c", slot="public/joined", state=BASE.state | {"body": "combine"})


def git_result(path, *args, check=True):
    """Use deterministic local Git authoring in the disposable repository."""
    env = {**os.environ, "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null",
           "GIT_AUTHOR_NAME": "identity fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
           "GIT_COMMITTER_NAME": "identity fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
           "GIT_AUTHOR_DATE": STAMP, "GIT_COMMITTER_DATE": STAMP, "LC_ALL": "C"}
    return subprocess.run(["git", *args], cwd=path, env=env, capture_output=True,
                          text=True, check=check, timeout=30)


def git(path, *args):
    """Read the exact primary output of a successful Git operation."""
    return git_result(path, *args).stdout.strip()


def materialize(repo, label, declarations):
    """Write physical catalogs and shared content-addressed objects."""
    (repo / "values").mkdir(exist_ok=True)
    for row in declarations:
        (repo / "values" / row.value_hash).write_bytes(canonical(row.state))
    selected = [{"entity": row.entity, "slot": row.slot, "alias": row.alias,
                 "value_hash": row.value_hash, "occurrence_hash": row.occurrence_hash} for row in declarations]
    (repo / "catalog.json").write_bytes(canonical(selected))
    git(repo, "add", "--", "catalog.json", "values")
    git(repo, "commit", "-m", label)
    commit = git(repo, "rev-parse", "HEAD")
    return {"commit": commit, "tree": git(repo, "rev-parse", "HEAD^{tree}"), "snapshot": digest(
        "rt24-fixture/selection/1", [(row.slot, row.value_hash) for row in declarations]
    )}


def resolve(before, after, lineage, source):
    """Compare stable entity, explicit value-lineage and scoped slot resolution."""
    old = before[source]
    indexed = {name: row for name, row in enumerate(after)}
    # A management key can identify a continuing occurrence, while value equality
    # can identify several source or destination occurrences.
    stable = tuple(index for index, row in indexed.items() if row.entity == old.entity)
    scoped = tuple(index for index, row in indexed.items() if row.slot == old.slot)
    matching = tuple(index for index, row in indexed.items() if row.value_hash == old.value_hash)
    typed = tuple(sorted(end for start, end in lineage if start == source))
    return {"stable_entity": stable, "explicit_lineage": typed, "scoped_slot": scoped, "value_only": matching}


def run(repo):
    """Create equivalent Git input histories and check each independent continuation rule."""
    cases = {
        "presentation_rename": ((BASE,), (replace(BASE, alias="load"),), ((0, 0),), ((0,), (0,), (0,), (0,))),
        "independent_duplicate": ((BASE,), (BASE, COPY), ((0, 0),), ((0,), (0,), (0,), (0, 1))),
        "body_edit": ((BASE,), (V2,), ((0, 0),), ((0,), (0,), (0,), ())),
        "split": ((BASE,), (SPLIT_A, SPLIT_B), ((0, 0), (0, 1)), ((), (0, 1), (), ())),
        "merge": ((SPLIT_A, SPLIT_B), (JOINED,), ((0, 0), (1, 0)), ((), (0,), (), ())),
        "same_value_recreation_in_slot": ((BASE,), (replace(BASE, entity="new-lifetime"),), (),
                                          ((), (), (0,), (0,))),
        "scoped_move": ((BASE,), (replace(BASE, slot="other/a"),), ((0, 0),), ((0,), (0,), (), (0,))),
    }
    results = {}
    for label, (left, right, lineage, expected) in cases.items():
        history = repo / label
        history.mkdir()
        git(history, "init", "--initial-branch=main")
        previous = materialize(history, label + "-base", left)
        next_state = materialize(history, label + "-candidate", right)
        resolved = [resolve(left, right, lineage, source) for source in range(len(left))]
        assert all(tuple(row.values()) == expected for row in resolved), (label, resolved)
        assert (previous["snapshot"] == next_state["snapshot"]) == (label in (
            "presentation_rename", "same_value_recreation_in_slot"
        )), label
        assert previous["tree"] != next_state["tree"]
        clone = repo / f"{label}-clone"
        git(repo, "clone", "--no-local", history, clone)
        catalog = json.loads((clone / "catalog.json").read_bytes())
        restored = [(row["slot"], row["value_hash"]) for row in catalog]
        assert digest("rt24-fixture/selection/1", restored) == next_state["snapshot"]
        for row in catalog:
            value = json.loads((clone / "values" / row["value_hash"]).read_bytes())
            assert digest("rt24-fixture/value/1", value) == row["value_hash"]
        results[label] = {"before": previous, "after": next_state, "user_lineage": lineage,
                          "matches": resolved, "value_count_after": len({row.value_hash for row in right})}

    repo = repo / "divergent"
    repo.mkdir()
    git(repo, "init", "--initial-branch=main")
    base = materialize(repo, "divergent-base", (BASE,))
    left = materialize(repo, "divergent-left", (V2,))
    git(repo, "checkout", "-b", "divergent-other", base["commit"])
    second = replace(BASE, state=BASE.state | {"body": "fetch-independent-version"})
    right = materialize(repo, "divergent-right", (second,))
    merge = git_result(repo, "merge-tree", "--write-tree", left["commit"], right["commit"], check=False)
    assert merge.returncode == 1 and "CONFLICT" in merge.stdout and "catalog.json" in merge.stdout, merge
    assert len({BASE.value_hash, V2.value_hash, second.value_hash}) == 3
    exact_entity_conflict = BASE.entity == V2.entity == second.entity
    exact_slot_conflict = BASE.slot == V2.slot == second.slot
    explicit_conflict = all(resolve((BASE,), branch, ((0, 0),), 0)["explicit_lineage"] == (0,)
                            for branch in ((V2,), (second,)))
    assert exact_entity_conflict and exact_slot_conflict and explicit_conflict
    results["divergent_edits"] = {
        "base": base, "left": left, "right": right,
        "stable_entity": "conflict", "explicit_lineage": "conflict", "scoped_slot": "conflict",
        "value_only": "continuity-unknown", "native_git": "catalog-conflict",
    }
    return results


def sensitivity():
    """Compare reuse keys under one declared semantic or presentation change at a time."""
    changes = []
    replacements = ("(U64)->Result<I64>", "fetch-v2", "close,read", "transfer-release",
                    "goal-v2", "callee-v2", "portable-be-i64")
    for profile in PROFILES:
        for field, value in zip(SEMANTIC, replacements, strict=True):
            new = BASE.state | {field: value}
            original = digest("rt24-fixture/proof-input/1", [profile, BASE.state])
            updated = digest("rt24-fixture/proof-input/1", [profile, new])
            scalar_fields = ("signature", "body", "public_contract", "required_contract", "repr")
            scalar = {key: BASE.state[key] for key in scalar_fields}
            scalar_updated = {key: new[key] for key in scalar_fields}
            assert original != updated
            comparison = {"profile": profile, "changed": field, "exact_original": original,
                          "exact_new": updated, "scalar_key_equal": scalar == scalar_updated}
            assert comparison["scalar_key_equal"] == (field in ("effect_order", "ownership"))
            changes.append(comparison)
        renamed = replace(BASE, alias="find")
        assert renamed.value_hash == BASE.value_hash and renamed.occurrence_hash == BASE.occurrence_hash
    return changes


def main():
    """Emit Git identities, model decisions and named counterexamples."""
    with TemporaryDirectory(prefix="llmlang-identity-histories-") as folder:
        repo = Path(folder)
        results = run(repo)
        version = git(repo, "version")
    print(json.dumps({
        "python": platform.python_version(), "git": version,
        "script_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "histories": results, "semantic_field_changes": sensitivity(),
    }, indent=2))


if __name__ == "__main__":
    main()
