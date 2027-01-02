"""Bind common identity histories to local Git snapshot and mapping recovery."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
COMMON = HERE.parent / "COMMON-IDENTITY-HISTORIES-01"
STAMP = "2026-11-25T00:00:00Z"
POLICIES = ("stable_entity", "explicit_lineage", "scoped_slot")
CUTS = ("partial_export", "prepared", "published", "finalized")
BRANCH = "refs/heads/publish"
MAP_REF = "refs/llmlang/map"
GENERATION = "refs/llmlang/generation"
RECEIPT = "refs/llmlang/operation/current"
RETAINED_FILE = "selected.txt"
MAPPING_FILE = "candidate-mapping.json"
REQUIRED_CONTRACT = "fixture consumer expects goal-v1"
EXPECTED = {
    "presentation_rename": ((0,), (0,), (0,)),
    "independent_duplicate": ((0,), (0,), (0,)),
    "body_edit": ((0,), (0,), (0,)),
    "split": ((), (0, 1), ()),
    "merge": ((), (0,), ()),
    "same_value_recreation_in_slot": ((), (), (0,)),
    "scoped_move": ((0,), (0,), ()),
}
# Each source of merge has the same type of continuity outcome.
ROUTES = {
    "presentation_rename": ("unchanged_pin",) * 3,
    "independent_duplicate": ("unchanged_pin",) * 3,
    "body_edit": ("compatibility_required",) * 3,
    "split": ("unresolved", "multiple_successors", "unresolved"),
    "merge": ("unresolved", "compatibility_required", "unresolved"),
    "same_value_recreation_in_slot": ("unresolved", "unresolved", "lifetime_changed"),
    "scoped_move": ("authority_required", "authority_required", "unresolved"),
}


def encode(item):
    """Serialize only the bounded canonical fixture projection."""
    return json.dumps(item, sort_keys=True, separators=(",", ":")).encode("ascii")


def semantic_id(domain, value):
    """Return the content identity in the named fixture domain."""
    return sha256(domain.encode() + b"\0" + encode(value)).hexdigest()


def shell_git(repo, *args, data=None, index=None, check=True):
    """Run Git only in a disposable fixture repository."""
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    env.update(
        GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null", LC_ALL="C",
        GIT_AUTHOR_NAME="snapshot mapping fixture", GIT_AUTHOR_EMAIL="fixture@example.invalid",
        GIT_COMMITTER_NAME="snapshot mapping fixture", GIT_COMMITTER_EMAIL="fixture@example.invalid",
        GIT_AUTHOR_DATE=STAMP, GIT_COMMITTER_DATE=STAMP,
    )
    if index:
        env["GIT_INDEX_FILE"] = str(index)
    result = subprocess.run(["git", "-C", str(repo), *args], input=data, capture_output=True,
                            env=env, timeout=20)
    if check and result.returncode:
        raise AssertionError((args, result.stderr))
    return result


def output(repo, *args, **options):
    """Return one textual Git result with its final newline removed."""
    return shell_git(repo, *args, **options).stdout.decode().rstrip("\n")


def file_at(repo, ref, path):
    """Read one immutable Git tree member exactly."""
    return shell_git(repo, "show", f"{ref}:{path}").stdout


def ref_at(repo, name):
    """Return the exact Git object ID, or None for a missing ref."""
    reply = shell_git(repo, "rev-parse", "--verify", "--quiet", name, check=False)
    return reply.stdout.decode().strip() if reply.returncode == 0 else None


def write_json(path, data):
    """Replace one fixture journal file without presenting partial JSON to readers."""
    pending = path.with_suffix(".new")
    pending.write_bytes(encode(data))
    pending.replace(path)


def read_json(path):
    """Read a bounded local fixture record."""
    return json.loads(path.read_bytes())


def immutable_catalog(repo, revision):
    """Independently verify every selected occurrence and selected immutable value."""
    catalog = json.loads(file_at(repo, revision, "catalog.json"))
    pairs = []
    for row in catalog:
        key = row["value_hash"]
        raw = file_at(repo, revision, f"values/{key}")
        value = json.loads(raw)
        assert raw == encode(value), (revision, key)
        assert key == semantic_id("rt24-fixture/value/1", value)
        assert row["occurrence_hash"] == semantic_id("rt24-fixture/occurrence/1", [row["slot"], key])
        pairs.append([row["slot"], key])
    return catalog, semantic_id("rt24-fixture/selection/1", pairs)


def caller_views(name, policy, before, after, explicit):
    """Distinguish a proposed continuation from the call edge's actual immutable pin."""
    views = []
    position = POLICIES.index(policy)
    for number, old in enumerate(before):
        if policy == "explicit_lineage":
            matches = tuple(end for start, end in explicit if start == number)
        else:
            field = {"stable_entity": "entity", "scoped_slot": "slot"}[policy]
            matches = tuple(index for index, row in enumerate(after) if row[field] == old[field])
        if not matches:
            proposal = "unresolved"
        elif len(matches) > 1:
            proposal = "multiple_successors"
        else:
            next_row = after[matches[0]]
            if name == "same_value_recreation_in_slot" and old["entity"] != next_row["entity"]:
                proposal = "lifetime_changed"
            elif old["slot"].split("/", 1)[0] != next_row["slot"].split("/", 1)[0]:
                proposal = "authority_required"
            elif old["value_hash"] != next_row["value_hash"]:
                proposal = "compatibility_required"
            else:
                proposal = "unchanged_pin"
        assert matches == EXPECTED[name][position], (name, policy, matches)
        assert proposal == ROUTES[name][position], (name, policy, proposal)
        call_site = f"consumer-{number}:invoke"
        target = f"consumer-{number}:direct-target"
        required = semantic_id("rt24/fixture-caller-required/1", REQUIRED_CONTRACT)
        caller = semantic_id("rt24/fixture-caller/1", [call_site, target, old["value_hash"], required])
        views.append({
            "call_site": call_site, "target": target, "required_contract_hash": required,
            "old_caller_hash": caller, "selected_caller_hash": caller, "old_pin": old["value_hash"],
            "preserved_pin": old["value_hash"], "continuations": list(matches), "retarget_proposal": proposal,
        })
    return views


def initial_records(source, name, policy, history):
    """Bind a preserved-caller operation to exact archived preimages and one named mapping."""
    old, base_snapshot = immutable_catalog(source, history["before"]["commit"])
    new, next_snapshot = immutable_catalog(source, history["after"]["commit"])
    assert (base_snapshot, next_snapshot) == (history["before"]["snapshot"], history["after"]["snapshot"])
    views = caller_views(name, policy, old, new, history["user_lineage"])
    assert [view["continuations"] for view in views] == [row[policy] for row in history["matches"]]
    for view in views:
        pin = view["old_pin"]
        assert file_at(source, history["before"]["commit"], f"values/{pin}") == file_at(
            source, history["after"]["commit"], f"values/{pin}"
        )
    base_map = {"snapshot": base_snapshot, "catalog_commit": history["before"]["commit"], "policy": policy}
    map_revision = semantic_id("rt24/recovery-map/1", base_map)
    selection = {
        "before": history["before"], "candidate": history["after"], "policy": policy,
        "previous_mapping_revision": map_revision, "callers": views, "history": name,
        "operation": f"preserve:{name}:{policy}", "intent": "preserve_existing_callers",
    }
    result = selection | {"mapping_revision": semantic_id("rt24/recovery-map/1", selection)}
    return base_map, result, (f"selected ordinary bytes for {name}\n").encode()


def store_blob(repo, data):
    """Store exact frozen bytes in the fixture object database."""
    return output(repo, "hash-object", "-w", "--stdin", data=data)


def commit_tree(repo, tree, parent, message):
    """Create just one deterministic candidate object for a frozen tree and parent."""
    return output(repo, "commit-tree", tree, "-p", parent, data=(message + "\n").encode())


def set_refs(repo, operations):
    """Submit one Git transaction and check its actual process outcome."""
    return shell_git(repo, "update-ref", "--stdin",
                     data=("start\n" + "\n".join(operations) + "\nprepare\ncommit\n").encode(), check=False)


def inspect_tree(repo, repository_object, intent):
    """Validate the exact snapshot projection, full mapping and frozen ordinary bytes."""
    mapping = intent["mapping"]
    observed_map = json.loads(file_at(repo, repository_object, MAPPING_FILE))
    assert observed_map == mapping
    assert observed_map["mapping_revision"] == semantic_id(
        "rt24/recovery-map/1", {key: value for key, value in observed_map.items() if key != "mapping_revision"}
    )
    _, snapshot = immutable_catalog(repo, repository_object)
    assert snapshot == mapping["candidate"]["snapshot"]
    names = output(repo, "ls-tree", "-r", "--name-only", repository_object).splitlines()
    archive_names = output(repo, "ls-tree", "-r", "--name-only", mapping["candidate"]["commit"]).splitlines()
    assert file_at(repo, repository_object, RETAINED_FILE).hex() == intent["selected_bytes_hex"]
    for view in mapping["callers"]:
        assert view["preserved_pin"] == view["old_pin"], "unapproved retarget"
        expected = semantic_id("rt24/fixture-caller/1", [
            view["call_site"], view["target"], view["old_pin"], view["required_contract_hash"],
        ])
        assert view["required_contract_hash"] == semantic_id("rt24/fixture-caller-required/1", REQUIRED_CONTRACT)
        assert view["old_caller_hash"] == view["selected_caller_hash"] == expected
        path = f"values/{view['old_pin']}"
        actual = shell_git(repo, "show", f"{repository_object}:{path}", check=False)
        assert actual.returncode == 0, "missing pinned caller object"
        assert semantic_id("rt24-fixture/value/1", json.loads(actual.stdout)) == view["old_pin"]
    assert set(names) == set(archive_names) | {MAPPING_FILE, RETAINED_FILE}
    return snapshot


def process_exit(requested, here):
    """Exit without returning the coordination reply at the named process boundary."""
    if requested == here:
        os._exit(37)


def publish_prepared(repo, intent, prepared):
    """Check the expected generation, branch and mapping in the actual Git transaction."""
    return set_refs(repo, [
        f"verify {GENERATION} {intent['generation_blob']}",
        f"update {BRANCH} {prepared['commit']} {intent['mapping']['before']['commit']}",
        f"update {MAP_REF} {prepared['map_blob']} {intent['previous_mapping_blob']}",
        f"create {RECEIPT} {prepared['commit']}",
    ])


def run_worker(repo, journal, cut):
    """Recover or publish a single frozen local operation without touching the live index."""
    intent = read_json(journal / "accepted.json")
    prepared_path = journal / "prepared.json"
    result_path = journal / "result.json"
    expected_parent = intent["mapping"]["before"]["commit"]
    expected_mapping = intent["previous_mapping_blob"]
    expected_generation = intent["generation_blob"]
    current = ref_at(repo, BRANCH)
    receipt = ref_at(repo, RECEIPT)
    if receipt:
        prepared = read_json(prepared_path)
        if not (receipt == prepared["commit"] == current and ref_at(repo, MAP_REF) == prepared["map_blob"]):
            return {"status": "receipt_conflict"}
    else:
        if current != expected_parent or ref_at(repo, MAP_REF) != expected_mapping or ref_at(repo, GENERATION) != expected_generation:
            return {"status": "stale"}
        if not prepared_path.exists():
            index = journal / "export.index"
            index.unlink(missing_ok=True)
            shell_git(repo, "read-tree", intent["mapping"]["candidate"]["commit"], index=index)
            map_blob = store_blob(repo, encode(intent["mapping"]))
            shell_git(repo, "update-index", "--add", "--cacheinfo", f"100644,{map_blob},{MAPPING_FILE}", index=index)
            process_exit(cut, "partial_export")
            ordinary = store_blob(repo, bytes.fromhex(intent["selected_bytes_hex"]))
            shell_git(repo, "update-index", "--add", "--cacheinfo", f"100644,{ordinary},{RETAINED_FILE}", index=index)
            tree = output(repo, "write-tree", index=index)
            inspect_tree(repo, tree, intent)
            candidate = commit_tree(repo, tree, expected_parent, intent["mapping"]["operation"])
            write_json(prepared_path, {"tree": tree, "commit": candidate, "map_blob": map_blob})
        prepared = read_json(prepared_path)
        assert output(repo, "rev-parse", f"{prepared['commit']}^{{tree}}") == prepared["tree"]
        assert output(repo, "rev-parse", f"{prepared['commit']}^") == expected_parent
        inspect_tree(repo, prepared["tree"], intent)
        process_exit(cut, "prepared")
        update = publish_prepared(repo, intent, prepared)
        if update.returncode:
            return {"status": "compare_and_swap_refused"}
        process_exit(cut, "published")
    snapshot = inspect_tree(repo, prepared["commit"], intent)
    assert file_at(repo, prepared["commit"], MAPPING_FILE) == shell_git(repo, "cat-file", "blob", ref_at(repo, MAP_REF)).stdout
    final = {"status": "committed", "commit": prepared["commit"],
             "tree": prepared["tree"], "snapshot": snapshot,
             "mapping_revision": intent["mapping"]["mapping_revision"]}
    if result_path.exists():
        assert read_json(result_path) == final
    else:
        write_json(result_path, final)
    process_exit(cut, "finalized")
    return final


def call_worker(repo, journal, cut="-"):
    """Execute coordinator in a throwaway process and collect the actual reply."""
    reply = subprocess.run([sys.executable, "-B", Path(__file__).resolve(), "--worker", repo, journal, cut],
                           capture_output=True, text=True, timeout=40)
    if cut != "-":
        assert reply.returncode == 37 and not (reply.stdout or reply.stderr), reply
        return reply.returncode
    assert reply.returncode == 0 and not reply.stderr, reply
    return json.loads(reply.stdout)


def setup(repo, root, common_repo, base_map, mapping, ordinary):
    """Create an independent throwaway Git catalog and preserve unrelated live changes."""
    shell_git(root, "clone", "--no-local", "--quiet", str(common_repo), str(repo))
    journal = repo / ".git" / "operation"
    journal.mkdir()
    previous = store_blob(repo, encode(base_map))
    generation = store_blob(repo, b"generation one\n")
    result = set_refs(repo, [
        f"create {BRANCH} {mapping['before']['commit']}",
        f"create {MAP_REF} {previous}", f"create {GENERATION} {generation}",
    ])
    assert result.returncode == 0, result
    path = repo / "unrelated.txt"
    path.write_bytes(b"staged unrelated bytes\n")
    shell_git(repo, "add", "--", "unrelated.txt")
    path.write_bytes(b"unstaged unrelated bytes\n")
    intent = {"mapping": mapping, "previous_mapping_blob": previous, "generation_blob": generation,
              "selected_bytes_hex": ordinary.hex()}
    write_json(journal / "accepted.json", intent)
    return journal, intent


def independent_checkpoint(repo, journal, intent, cut):
    """Look at refs and durable records independently of the worker's returned state."""
    prepared_file = journal / "prepared.json"
    final_file = journal / "result.json"
    moved = cut in ("published", "finalized")
    prepared = cut != "partial_export"
    assert prepared_file.exists() is prepared
    assert final_file.exists() == (cut == "finalized")
    if cut == "partial_export":
        staged = output(repo, "ls-files", "--", MAPPING_FILE, RETAINED_FILE, index=journal / "export.index")
        assert staged == MAPPING_FILE
    if moved:
        published = read_json(prepared_file)
        assert ref_at(repo, BRANCH) == ref_at(repo, RECEIPT) == published["commit"]
        assert ref_at(repo, MAP_REF) == published["map_blob"]
    else:
        assert ref_at(repo, BRANCH) == intent["mapping"]["before"]["commit"]
        assert ref_at(repo, MAP_REF) == intent["previous_mapping_blob"]
        assert ref_at(repo, RECEIPT) is None
    assert ref_at(repo, GENERATION) == intent["generation_blob"]
    return {"prepared": prepared, "git_published": moved, "result_recorded": final_file.exists()}


def one_crash(scratch, common_repo, base_map, mapping, ordinary, cut, clone):
    """Run one interruption, two fresh retries and the independent Git inspection."""
    with TemporaryDirectory(dir=scratch) as directory:
        root = Path(directory)
        repo = root / "replica"
        journal, intent = setup(repo, root, common_repo, base_map, mapping, ordinary)
        code = call_worker(repo, journal, cut)
        after_exit = independent_checkpoint(repo, journal, intent, cut)
        first = call_worker(repo, journal)
        repeat = call_worker(repo, journal)
        assert first == repeat and first["status"] == "committed"
        assert output(repo, "rev-list", "--count", f"{mapping['before']['commit']}..{BRANCH}") == "1"
        assert file_at(repo, first["commit"], MAPPING_FILE) == encode(mapping)
        assert (repo / "unrelated.txt").read_bytes() == b"unstaged unrelated bytes\n"
        assert shell_git(repo, "show", ":unrelated.txt").stdout == b"staged unrelated bytes\n"
        assert "unrelated.txt" not in output(repo, "ls-tree", "--name-only", first["commit"]).splitlines()
        if clone:
            fresh = root / "fresh"
            shell_git(root, "clone", "--no-local", "--single-branch", "--branch", "publish",
                      "--quiet", repo, fresh)
            _, restored = immutable_catalog(fresh, "HEAD")
            assert restored == mapping["candidate"]["snapshot"]
            assert file_at(fresh, "HEAD", MAPPING_FILE) == encode(mapping)
            assert file_at(fresh, "HEAD", RETAINED_FILE) == ordinary
            for view in mapping["callers"]:
                assert file_at(fresh, "HEAD", f"values/{view['old_pin']}") == file_at(
                    repo, mapping["before"]["commit"], f"values/{view['old_pin']}"
                )
        return {"process_exit": code, "checkpoint": after_exit, "recovered": first,
                "repeat_identical": True, "fresh_clone": clone}


def refusals(scratch, reference, body_edit, change_mapping):
    """Exercise wrong-scope and missing-reference controls entirely in separate test repos."""
    result = {}
    for control in ("stale_mapping_same_snapshot", "mapping_race_at_transaction", "generation_changed",
                    "foreign_same_tree_commit", "missing_referenced_object", "unapproved_retarget"):
        common_repo, base_map, mapping, ordinary = (
            body_edit if control in ("missing_referenced_object", "unapproved_retarget") else reference
        )
        with TemporaryDirectory(dir=scratch) as directory:
            root = Path(directory)
            repo = root / "replica"
            journal, intent = setup(repo, root, common_repo, base_map, mapping, ordinary)
            call_worker(repo, journal, "prepared")
            prepared = read_json(journal / "prepared.json")
            if control in ("stale_mapping_same_snapshot", "mapping_race_at_transaction"):
                assert change_mapping["snapshot"] == base_map["snapshot"]
                other = store_blob(repo, encode(change_mapping))
                assert other != intent["previous_mapping_blob"]
                shell_git(repo, "update-ref", MAP_REF, other)
                if control == "mapping_race_at_transaction":
                    attempted = publish_prepared(repo, intent, prepared)
                    assert attempted.returncode != 0
                    assert ref_at(repo, BRANCH) == mapping["before"]["commit"] and ref_at(repo, MAP_REF) == other
                    result[control] = "transaction_refused_no_partial_write"
            elif control == "generation_changed":
                shell_git(repo, "update-ref", GENERATION, store_blob(repo, b"generation two\n"))
            elif control == "foreign_same_tree_commit":
                rival = commit_tree(repo, prepared["tree"], mapping["before"]["commit"], "different operation")
                assert rival != prepared["commit"]
                shell_git(repo, "update-ref", BRANCH, rival)
            elif control == "missing_referenced_object":
                index = journal / "broken.index"
                shell_git(repo, "read-tree", prepared["tree"], index=index)
                pin = mapping["callers"][0]["old_pin"]
                shell_git(repo, "update-index", "--force-remove", f"values/{pin}", index=index)
                broken_tree = output(repo, "write-tree", index=index)
                try:
                    inspect_tree(repo, broken_tree, intent)
                except AssertionError as failure:
                    assert str(failure) == "missing pinned caller object"
                    result[control] = str(failure)
                else:
                    raise AssertionError("missing object admitted")
            else:
                changed_rows, _ = immutable_catalog(repo, mapping["candidate"]["commit"])
                changed_source = changed_rows[0]["value_hash"]
                assert changed_source != mapping["callers"][0]["old_pin"]
                unsafe = json.loads(encode(intent))
                revised_map = unsafe["mapping"]
                revised_map["callers"][0]["preserved_pin"] = changed_source
                revised_map.pop("mapping_revision")
                revised_map["mapping_revision"] = semantic_id("rt24/recovery-map/1", revised_map)
                map_blob = store_blob(repo, encode(revised_map))
                edit_index = journal / "changed.index"
                shell_git(repo, "read-tree", prepared["tree"], index=edit_index)
                shell_git(repo, "update-index", "--add", "--cacheinfo",
                          f"100644,{map_blob},{MAPPING_FILE}", index=edit_index)
                changed_tree = output(repo, "write-tree", index=edit_index)
                try:
                    inspect_tree(repo, changed_tree, unsafe)
                except AssertionError as failure:
                    assert str(failure) == "unapproved retarget"
                    result[control] = str(failure)
                else:
                    raise AssertionError("unapproved caller retarget admitted")
            if control not in result:
                result[control] = call_worker(repo, journal)["status"]
                assert result[control] == "stale"
            assert ref_at(repo, RECEIPT) is None
            assert not (journal / "result.json").exists()
    return result


def main():
    """Replay the existing Git histories and verify bounded mapping publication."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", nargs=3)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.worker:
        work, state, cut = args.worker
        print(json.dumps(run_worker(Path(work), Path(state), cut), sort_keys=True))
        return
    assert args.output
    case_source = COMMON / "run.py"
    archived = read_json(COMMON / "evidence.json")
    assert sha256(case_source.read_bytes()).hexdigest() == archived["script_sha256"]
    cases, controls, rerun_divergent = {}, {}, {}
    with TemporaryDirectory(prefix="snapshot-map-cohort-") as folder:
        scratch = Path(folder)
        source = scratch / "frozen"
        source.mkdir()
        maintained = runpy.run_path(str(case_source))
        histories = json.loads(encode(maintained["run"](source)))
        assert histories == archived["histories"]
        for clone in source.glob("*-clone"):
            shutil.rmtree(clone)
        for name in EXPECTED:
            branch = source / name
            cases[name] = {}
            for policy in POLICIES:
                base_map, mapping, ordinary = initial_records(branch, name, policy, histories[name])
                cases[name][policy] = {"mapping": mapping, "exits": {
                    cut: one_crash(scratch, branch, base_map, mapping, ordinary, cut, cut == CUTS[0])
                    for cut in CUTS
                }}
                assert len({row["recovered"]["commit"] for row in cases[name][policy]["exits"].values()}) == 1
        reference = "presentation_rename"
        policy = "stable_entity"
        base_map, mapping, ordinary = initial_records(source / reference, reference, policy, histories[reference])
        alternate_map = base_map | {"catalog_commit": histories[reference]["after"]["commit"]}
        edit_root = source / "body_edit"
        control_subject = (edit_root, *initial_records(edit_root, "body_edit", policy, histories["body_edit"]))
        controls = refusals(scratch, (source / reference, base_map, mapping, ordinary),
                            control_subject, alternate_map)
        conflict = histories["divergent_edits"]
        refs = output(source / "divergent", "show-ref")
        divergence = shell_git(source / "divergent", "merge-tree", "--write-tree",
                               conflict["left"]["commit"], conflict["right"]["commit"], check=False)
        assert divergence.returncode == 1 and b"catalog.json" in divergence.stdout
        assert output(source / "divergent", "show-ref") == refs
        assert all(conflict[policy] == "conflict" for policy in POLICIES)
        rerun_divergent = {"merge_tree_exit": divergence.returncode, "policies": {
            policy: "unresolved_conflict_no_publication" for policy in POLICIES
        }}
    result = {
        "git": subprocess.check_output(["git", "--version"], text=True).strip(), "python": platform.python_version(),
        "baseline": "f65b79c82e9399439205ff004d5fdf6b956442cc",
        "archived_historical_evidence_sha256": sha256((COMMON / "evidence.json").read_bytes()).hexdigest(),
        "scope_sha256": sha256((HERE / "scope.md").read_bytes()).hexdigest(),
        "archived_history_outcomes": histories, "recovery_cases": cases,
        "negative_controls": controls, "divergent_control": rerun_divergent,
    }
    args.output.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
