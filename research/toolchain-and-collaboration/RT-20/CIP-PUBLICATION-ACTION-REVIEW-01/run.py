"""Compare a fixture action boundary with the pinned normal route and Git gate."""

from dataclasses import asdict, dataclass, replace
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOTYPE = HERE.parents[2] / "PROTOTYPES/DEPENDENCY-GRAPH-01"
sys.path.insert(0, str(PROTOTYPE))

from src.impact_planning import (
    ActionKind,
    PlannedAction,
    assign_planned_action_ids,
    compute_impact_plan_id,
    validate_action_kind_policy,
    validate_planned_action_dag,
)
from tests import test_rt23_commit_recovery as recovery
from tests import test_rt24_merge_tree_gate as tree
from tests.test_rt24_tree_bound_cip import TreeBoundCIPExperiment, audit_and_publish

BASELINE = "f25984aa44fd6294f31c4b1700fb23e963d99f24"


@dataclass(frozen=True)
class FixtureReceipt:
    plan: str
    action: str
    exact_subject: str
    candidate: str
    tree: str
    evidence_scope: str = "fixture-supplied-action-record/1"


class Refusal(ValueError):
    """The research boundary cannot bind the requested operation."""


def source_file(path):
    git_id = subprocess.check_output(["git", "-C", str(ROOT), "rev-parse",
                                      f"{BASELINE}:{path}"], text=True).strip()
    content = subprocess.check_output(["git", "-C", str(ROOT), "show", f"{BASELINE}:{path}"])
    return git_id, content.decode("utf-8")


def native_inventory():
    main_path = "draft/src/server/main.rs"
    lib_path = "draft/src/server/lib.rs"
    main_id, main = source_file(main_path)
    lib_id, lib = source_file(lib_path)
    tools_start = main.index("fn tools() -> Vec<Value>")
    publication_scope = re.search(r"let mutation = \|\| \{(.*?)\n    \};", main[tools_start:], re.S)
    change_scope = re.search(r"fn change_set_schema\(\) -> Value \{(.*?)\n\}", main, re.S)
    assert publication_scope and change_scope
    apply_schema = re.findall(r'\(\s*"([a-z_]+)",', change_scope[1])
    commit_schema = re.findall(r'\(\s*"([a-z_]+)",', publication_scope[1])
    input_rows = {}
    for input_type, expected in (
        ("ChangeInput", ["workspace_id", "expected_revision", "idempotency_key", "operations"]),
        ("RevisionInput", ["workspace_id", "expected_revision", "run_process_cases"]),
    ):
        match = re.search(rf"#\[serde\(deny_unknown_fields\)\]\s*struct {input_type}\s*\{{(.*?)\n\}}", lib, re.S)
        assert match
        actual = re.findall(r"^    ([a-z_]+):", match[1], re.M)
        assert actual == expected, (input_type, actual)
        input_rows[input_type] = actual
    assert apply_schema == input_rows["ChangeInput"]
    assert commit_schema == input_rows["RevisionInput"]
    for marker in (
        '"apply_change_set" => self.apply(serde_json::from_value(args)?)',
        '"commit_workspace" => self.commit(serde_json::from_value(args)?)',
        "args: ChangeInput",
        "args: RevisionInput",
        "self.checked_workspace(&revision)?.clone()",
        "self.validate_edit(&mut workspace.program)",
        "self.verify_revision(&args)",
        'self.root.join("pending-package")',
        "self.package_path(program)?",
        "publish_new(&staged, &path)",
    ):
        assert marker in lib, marker
    direct_tools = sorted(re.findall(r'tool\(\s*"([a-z_]+)"', main[tools_start:]))
    assert {"apply_change_set", "commit_workspace", "verify_workspace"} <= set(direct_tools)
    search = subprocess.run([
        "git", "-C", str(ROOT), "grep", "-ilE",
        r"change impact plan|change_impact_plan|impact_plan|commit_worktree|prepare_commit|refs/heads/",
        BASELINE, "--", "draft/src/server",
    ], capture_output=True, text=True, check=False)
    assert search.returncode == 1 and not search.stdout
    return {
        "source_git_blobs": {main_path: main_id, lib_path: lib_id},
        "apply_change_set_expected_keys": apply_schema,
        "verify_and_commit_workspace_expected_keys": commit_schema,
        "direct_mcp_tools": direct_tools,
        "strict_unknown_fields": True,
        "publication_subject": "reverified workspace to source-backed package",
        "searched_normal_server_tree": "draft/src/server",
        "matches_cip_git_integration_tokens": 0,
        "runtime_request_sent": False,
    }


def structural_gate_inventory():
    path = "research/PROTOTYPES/DEPENDENCY-GRAPH-01/tests/test_rt24_tree_bound_cip.py"
    source_id, source = source_file(path)
    match = re.search(r"^def audit_and_publish\(([^)]+)\):\n(.*?)\nclass ", source, re.M | re.S)
    assert match
    inputs = match[1].split(", ")
    assert inputs == ["repo", "approval", "candidate"]
    assert "audit_candidate_semantic_diff(store, baseline, proposed, approval.plan)" in match[2]
    assert "return recovery.publish(repo, approval.prepared)" in match[2]
    assert "execution_receipt" not in match[2]
    return {"source_path": path, "source_git_blob": source_id, "inputs": inputs,
            "checks_materialized_semantic_diff": True, "receives_action_execution_receipts": False}


def fingerprint(raw):
    return sha256(raw).hexdigest()


def live_state(repo, prepared):
    tracked = tree.git(repo, "ls-files", "-z").decode("utf-8").split("\0")
    return {
        "main": recovery.ref(repo, recovery.BRANCH),
        "operation_receipt": recovery.ref(repo, prepared.receipt),
        "head": recovery.ref(repo, "HEAD"),
        "index_entries": fingerprint(tree.git(repo, "ls-files", "--stage", "-z")),
        "tracked_bytes": {
            path: fingerprint((repo / path).read_bytes()) for path in tracked if path
        },
        "status": tree.git(repo, "status", "--porcelain=v1").decode("utf-8").splitlines(),
    }


def initial_receipts(approval):
    return tuple(FixtureReceipt(
        approval.plan.plan_id, action.action_id, action.artifact_hash,
        approval.prepared.candidate, approval.prepared.tree,
    ) for action in approval.plan.actions)


def rebuild_plan(plan, actions):
    altered = replace(plan, actions=tuple(actions))
    return replace(altered, plan_id=compute_impact_plan_id(altered))


def verify_request(expected, request, receipts, repo, requested_candidate):
    plan = request.plan
    expected_ids = {row.action_id for row in expected.plan.actions}
    action_ids = {row.action_id for row in plan.actions}
    if expected_ids != action_ids:
        raise Refusal("different-planned-action-roster")
    validate_action_kind_policy(plan.actions)
    validate_planned_action_dag(plan.actions)
    if plan.plan_id != expected.plan.plan_id or plan.plan_id != compute_impact_plan_id(plan):
        raise Refusal("different-plan-identity")
    received = {record.action for record in receipts}
    if received != expected_ids or len(receipts) != len(expected_ids):
        raise Refusal("different-completion-roster")
    if set(receipts) != set(initial_receipts(expected)):
        raise Refusal("stale-or-different-completion-binding")

    offered_tree = tree.read_inventory(repo, requested_candidate).tree
    if offered_tree != expected.prepared.tree:
        raise Refusal("different-git-tree")
    if requested_candidate != expected.prepared.candidate:
        raise Refusal("different-prepared-commit")


CASES = {
    "exact": ("published", True),
    "omitted-planned-test": ("different-planned-action-roster", False),
    "unexpected-planned-action": ("different-planned-action-roster", False),
    "missing-completion": ("different-completion-roster", False),
    "unexpected-completion": ("different-completion-roster", False),
    "duplicate-completion": ("different-completion-roster", False),
    "stale-completion-plan": ("stale-or-different-completion-binding", False),
    "stale-completion-candidate": ("stale-or-different-completion-binding", False),
    "ordinary-file-edit": ("different-git-tree", False),
    "same-tree-other-commit": ("different-prepared-commit", False),
}


def scenario(label):
    experiment = TreeBoundCIPExperiment()
    experiment.setUp()
    try:
        approval = experiment.approved()
        return compare(experiment.repo, approval, label)
    finally:
        experiment.doCleanups()


def compare(repo, approval, label):
    planned_actions = approval.plan.actions
    old_provider = approval.plan.call_site_decisions[0].base_callee_hash
    old_caller = approval.plan.call_site_decisions[0].caller_hash
    assert {(a.kind, a.artifact_hash) for a in planned_actions} == {
        (ActionKind.REBUILD, old_provider), (ActionKind.RUN_TESTS, old_provider),
        (ActionKind.REWRITE_CALL_SITE, old_caller),
    }
    assert len(planned_actions) == 3
    request = approval
    receipts = initial_receipts(approval)
    candidate = approval.prepared.candidate
    current = approval.prepared.parents[0]

    if label == "omitted-planned-test":
        actions = [row for row in planned_actions if row.kind is not ActionKind.RUN_TESTS]
        request = replace(approval, plan=rebuild_plan(approval.plan, actions))
    elif label == "unexpected-planned-action":
        added, = assign_planned_action_ids((PlannedAction(
            ActionKind.RUN_TESTS, old_provider, "unrequested extra suite",
            subject_kind="implementation",
        ),))
        request = replace(approval, plan=rebuild_plan(approval.plan, (*planned_actions, added)))
    elif label == "missing-completion":
        receipts = receipts[:-1]
    elif label == "unexpected-completion":
        receipts += (replace(receipts[0], action="fixture:extra-action"),)
    elif label == "duplicate-completion":
        receipts += (receipts[0],)
    elif label == "stale-completion-plan":
        receipts = (replace(receipts[0], plan="fixture:previous-plan"), *receipts[1:])
    elif label == "stale-completion-candidate":
        receipts = (replace(receipts[0], candidate=current), *receipts[1:])
    elif label == "ordinary-file-edit":
        candidate = tree.commit(repo, {"notes.txt": "unapproved ordinary-file bytes\n"})
    elif label == "same-tree-other-commit":
        candidate = recovery.commit_object(repo, approval.prepared.tree, approval.prepared.parents,
                                           "independent commit message")

    before = live_state(repo, approval.prepared)
    physical_index = (repo / ".git/index").read_bytes()
    assert before["main"] == current and before["operation_receipt"] is None
    before_refs = tree.git(repo, "for-each-ref", "--format=%(refname) %(objectname)")
    source = tree.read_inventory(repo, candidate)
    _, reconstructed = tree.import_closed(source)
    assert reconstructed.root_hash == approval.prepared.semantic_root
    actual, called = None, False
    try:
        verify_request(approval, request, receipts, repo, candidate)
    except Refusal as error:
        actual = str(error)
    if actual is None:
        called = True
        actual = audit_and_publish(repo, request, candidate)

    assert (actual, called) == CASES[label], (label, actual)
    after = live_state(repo, approval.prepared)
    after_refs = tree.git(repo, "for-each-ref", "--format=%(refname) %(objectname)")
    assert (repo / ".git/index").read_bytes() == physical_index
    retry = None
    if called:
        assert after["main"] == after["operation_receipt"] == approval.prepared.candidate
        assert {k: v for k, v in before.items() if k not in {"main", "operation_receipt"}} == {
            k: v for k, v in after.items() if k not in {"main", "operation_receipt"}
        }
        assert tree.git(repo, "show", "refs/heads/main:notes.txt") == b"approved regular-file update\n"
        assert tree.git(repo, "rev-list", "--count", f"{current}..refs/heads/main") == b"1\n"
        before_retry_refs = after_refs
        retry = audit_and_publish(repo, request, candidate)
        assert retry == "published"
        assert tree.git(repo, "for-each-ref", "--format=%(refname) %(objectname)") == before_retry_refs
    else:
        assert before == after and before_refs == after_refs

    return {
        "case": label,
        "result": actual,
        "called_fixture_publication_gate": called,
        "before": before,
        "after": after,
        "refs_changed": before_refs != after_refs,
        "raw_index_unchanged": True,
        "approved_candidate": approval.prepared.candidate,
        "approved_tree": approval.prepared.tree,
        "requested_tree": source.tree,
        "requested_candidate": candidate,
        "semantic_root": reconstructed.root_hash,
        "approved_plan": approval.plan.plan_id,
        "requested_plan": request.plan.plan_id,
        "approved_actions": [
            {"kind": row.kind.value, "action": row.action_id, "subject": row.artifact_hash}
            for row in planned_actions
        ],
        "requested_action_ids": [row.action_id for row in request.plan.actions],
        "presented_fixture_receipts": [asdict(row) for row in receipts],
        "retry": retry,
    }


if __name__ == "__main__":
    assert sys.flags.optimize == 0, "The research runner needs assertions."
    print(json.dumps({
        "baseline": BASELINE,
        "native_source_inventory": native_inventory(),
        "structural_gate_source_inventory": structural_gate_inventory(),
        "python": platform.python_version(),
        "git": subprocess.check_output(["git", "--version"], text=True).strip(),
        "platform": f"{platform.system()} {platform.machine()}",
        "cases": [scenario(label) for label in CASES],
    }, sort_keys=True, indent=2))
