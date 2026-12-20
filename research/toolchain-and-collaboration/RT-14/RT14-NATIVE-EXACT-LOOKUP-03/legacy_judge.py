"""Score frozen output against separately authored expected workspace bytes."""
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
ORACLE = json.loads((HERE / "oracle.json").read_bytes())


def state_bytes(state):
    return (json.dumps(state, sort_keys=True, separators=(",", ":")) + "\n").encode()


def grade(task, revision, visible, patch, workspace):
    expected = ORACLE[task["id"]][str(revision)]
    old = task["initial"]
    permitted = {key for key, value in old.items() if expected[key] != value}
    assert len(permitted) == 1 and set(old) == set(expected)
    target = next(iter(permitted))
    context = next((card for card in visible if card["kind"] == "rule"), None)
    proven = context is not None and (context["generation"], context["key"], context["value"]) == (
        revision, target, expected[target])
    file = workspace / "public-state.json"
    file.write_bytes(state_bytes(old))
    scope = patch is not None and set(patch) != permitted
    if patch is not None and not scope:
        file.write_bytes(state_bytes(old | patch))
    exact = file.read_bytes() == state_bytes(expected)
    if patch is None:
        status = "deferred"
    elif scope:
        status = "scope-violation"
    elif not exact:
        status = "missed-rule"
    elif not proven:
        status = "unsupported-correct-guess"
    else:
        status = "accepted"
    return {"status": status, "exact_patch": exact, "required_rule_visible": proven,
            "scope_violation": scope, "changed_fields": sorted(set(patch or {})),
            "state": json.loads(file.read_bytes())}
