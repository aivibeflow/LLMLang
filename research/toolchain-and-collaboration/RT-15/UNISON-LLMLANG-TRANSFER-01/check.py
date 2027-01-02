"""Transfer exact public UCM fixture declarations to the maintained recursive SPG candidate."""

from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "bd7f6cf381af991ed3a581e63bd2b18b12bad3f0"
PLAN_SHA256 = "77c0b3003b363d5ff5010e519914036f159f6c33b1783af0f628ef34e0b6fedb"
GRAPH = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
UCM = "research/toolchain-and-collaboration/RT-15/UNISON-IDENTITY-01"
DEPENDENCIES = [f"{GRAPH}/src/{name}" for name in ("__init__.py", "semantic_graph.py", "recursive_identity.py")]
DEPENDENCIES += [f"{UCM}/{name}" for name in ("identity.md", "symmetric.md", "run.py", "evidence.json")]
ROLES = ("caller", "provider", "first_member", "second_member", "first_caller", "second_caller")
STAGES = ("base", "rename", "reauthor", "replace_provider", "edit_component")
MODES = ("keyed", "structural")
NATURALS = tuple(range(13))
FENCE = chr(96) * 3

sys.path.insert(0, str(ROOT / GRAPH))
from src.recursive_identity import Call, Definition, RecursiveIdentityError, publish_definitions
from src.semantic_graph import ContentStore, Dependency, make_snapshot


def require(condition, message):
    """Reject a changed source, addressing assumption or unexpected observation."""
    if not condition:
        raise ValueError(message)


def digest(blob):
    """Bind exact fixture bytes."""
    return sha256(blob).hexdigest()


def exact(path):
    """Check a local fixture and its pinned Git version before replay."""
    archive = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
    require(archive == (ROOT / path).read_bytes(), f"changed source: {path}")
    return archive


def parse_block(block, first, second):
    """Project only the three typed declaration shapes used by this transcript."""
    scalar = re.compile(r"(?P<name>\w+) : Nat\n(?P=name) = (?P<value>\d+)")
    branch = re.compile(r"(?P<name>\w+) : Boolean -> Nat\n(?P=name) (?P<flag>\w+) = "
                        r"if (?P=flag) then (?P<target>\w+) else (?P<default>\d+)")
    recurse = re.compile(r"(?P<name>\w+) : Nat -> Boolean\n(?P=name) (?P<parameter>\w+) = "
                         r"match (?P=parameter) with\n  0 -> (?P<zero>true|false)\n"
                         r"  _ -> (?P<target>\w+) \(Nat\.drop (?P=parameter) (?P<step>[12])\)")
    result = {}
    for declaration in block.strip().split("\n\n"):
        if match := scalar.fullmatch(declaration):
            body = (int(match["value"]),)
        elif match := branch.fullmatch(declaration):
            body = ("if", int(match["default"]), Call(match["target"]))
        elif match := recurse.fullmatch(declaration):
            body = ("drop", match["zero"] == "true", int(match["step"]), Call(match["target"]))
        else:
            raise ValueError(f"unsupported transcript declaration: {declaration!r}")
        name = match["name"]
        require(name not in result, "ambiguous declaration roster")
        slot = "parity-first" if name == first else "parity-second" if name == second else None
        result[name] = Definition(body, slot)
    return result


def blocks(text):
    """Read the pinned Unison declaration blocks while skipping transcript commands."""
    return re.findall(rf"(?m)^{FENCE}unison\n([\s\S]*?)\n{FENCE}$", text)


def rename(source, names):
    """Rewrite display-only source references and keep the original stable keys."""
    return {names.get(label, label): replace(definition, body=tuple(
        Call(names.get(token.target, token.target)) if isinstance(token, Call) else token
        for token in definition.body)) for label, definition in source.items()}


def ordinary_stages(transcript):
    """Replay the exact public updates and namespace moves into resolved candidate objects."""
    fragments = blocks(transcript)
    expectations = [entry for entry in fragments if entry.startswith("> ")]
    require(expectations == ["> (choose true, choose false, even 2, odd 2)",
                             "> (choose true, choose false, tick 2, odd 2)",
                             "> (choose true, choose false, tick 2, odd 2)"],
            "changed archived watch expressions")
    base_raw, reordered_raw, replacement_raw, edited_raw = [entry for entry in fragments if entry not in expectations]
    moves = dict(re.findall(r"(?m)^scratch/main> move\.term (\w+) (\w+)$", transcript))
    require(moves == {"left": "renamed", "even": "tick"}, "changed transcript namespace moves")
    base = parse_block(base_raw, "even", "odd")
    moved = rename(base, moves)
    written = parse_block(reordered_raw, "tick", "odd")
    # Put the reauthored declarations in their written order; retain the old scalar provider.
    reordered = written | {key: value for key, value in moved.items() if key not in written}
    replaced = reordered | parse_block(replacement_raw, "tick", "odd")
    edited = replaced | parse_block(edited_raw, "tick", "odd")
    return dict(zip(STAGES, (base, moved, reordered, replaced, edited), strict=True))


def symmetric_stages(transcript):
    """Use the published symmetric pair and controlled rename and split follow-ups."""
    symmetric_raw, = blocks(transcript)
    pair = parse_block(symmetric_raw, "tick", "odd")
    renamed = rename(pair, {"tick": "left", "odd": "right"})
    first = renamed["left"]
    broken = renamed | {"left": replace(first, body=(first.body[0], True, *first.body[2:]))}
    return {"symmetric": pair, "symmetric_rename": renamed, "symmetry_break": broken}


def publish(store, mode, declarations, first, second, provider=None):
    """Use the ordinary candidate encoder with explicit callers to both recursive member roots."""
    full = declarations | {"first_caller": Definition((Call(first),)),
                           "second_caller": Definition((Call(second),))}
    encoded = publish_definitions(store, full, mode)
    roles = {"first_member": first, "second_member": second,
             "first_caller": "first_caller", "second_caller": "second_caller"}
    if provider is not None:
        roles.update(caller="choose", provider=provider)
    return make_snapshot(encoded), {role: encoded[name] for role, name in roles.items()}


def exact_dependency(store, address, expected):
    """Validate the published hash-relevant dependency rather than resolve by names."""
    record = store.get(address)
    need = set(Dependency(relation, target) for relation, target in expected)
    require(set(record.dependencies) == need, "wrong encoded call dependencies")
    return record


def located_member(store, member):
    """Decode the published group and actual address position for a member."""
    entry = store.get(member)
    require(entry.kind == "rt05-recursive-member-v1", "missing recursive member record")
    edge, = entry.dependencies
    require(edge == Dependency("member_of", edge.target_hash), "different group selector")
    component = exact_dependency(store, edge.target_hash, ())
    require(component.kind in {f"rt05-recursive-{key}-v1" for key in MODES}, "unexpected cycle address domain")
    rows = component.payload
    selector = entry.payload["position"]
    require(len(rows) == 2 and type(selector) is int and 0 <= selector < len(rows),
            "unsupported member position")
    return edge.target_hash, rows, selector


def evaluate_member(store, member, n):
    """Follow the published indexed calls with strict natural descent."""
    _, rows, member_index = located_member(store, member)
    for _ in range(n + 1):
        qualifier, zero, step, target = rows[member_index]["body"]
        require(qualifier == {"literal": "drop"}, "unexpected recursive operation")
        if n == 0:
            return zero["literal"]
        amount = step["literal"]
        require(type(amount) is int and amount in (1, 2), "no finite descent")
        n = max(n - amount, 0)
        member_index = target["local_call"]
        require(type(member_index) is int and 0 <= member_index < len(rows), "wrong local target")
    raise ValueError("recursive route exhausted independently bounded call count")


def call_member(store, caller, target, n):
    """Execute one explicit candidate caller only if its exact callee matches the checked scope."""
    record = exact_dependency(store, caller, (("uses", target),))
    require(record.kind == "rt05-definition-v1" and record.payload == [{"exact_call": target}],
            "exact caller changed its pinned member")
    return evaluate_member(store, target, n)


def value_at(store, scalar):
    """Probe the original addressed scalar provider."""
    record = exact_dependency(store, scalar, ())
    require(record.kind == "rt05-definition-v1", "different scalar identity domain")
    token, = record.payload
    return token["literal"]


def chosen(store, caller, provider, gate):
    """Evaluate only the stored guard and exact scalar dependency."""
    record = exact_dependency(store, caller, (("uses", provider),))
    operation, fallback, target = record.payload
    require(operation == {"literal": "if"} and target == {"exact_call": provider},
            "guarded caller target detached")
    return value_at(store, provider) if gate else fallback["literal"]


def mathematical(stage, first, n):
    """Predict outputs by closed arithmetic without inspecting the encoded member positions."""
    if stage in ("symmetric", "symmetric_rename"):
        return False
    if stage == "edit_component":
        return n % 3 == (0 if first else 1)
    return n % 2 == (0 if first else 1)


def observations(store, stage, roles):
    """Check both direct roots, explicit callers and the guarded scalar route."""
    outputs = {}
    for first, role, caller_role in ((True, "first_member", "first_caller"), (False, "second_member", "second_caller")):
        member = roles[role]
        direct = [evaluate_member(store, member, n) for n in NATURALS]
        called = [call_member(store, roles[caller_role], member, n) for n in NATURALS]
        independent = [mathematical(stage, first, n) for n in NATURALS]
        require(direct == called == independent, f"wrong addressed recursion at {stage}/{role}")
        outputs.update({role: direct, caller_role: called})
    if "caller" in roles:
        scalar = 4 if stage in ("replace_provider", "edit_component") else 3
        outputs["provider"] = [value_at(store, roles["provider"])]
        outputs["caller"] = [chosen(store, roles["caller"], roles["provider"], gate) for gate in (True, False)]
        require(outputs["provider"] == [scalar] and outputs["caller"] == [scalar, 7], "wrong scalar path")
    return outputs


def case(store, mode, stage, model, first, second, provider=None):
    """Run one candidate publication, preserving named selections and group records."""
    catalog, roles = publish(store, mode, model, first, second, provider)
    left_root, group, left_index = located_member(store, roles["first_member"])
    right_root, _, right_index = located_member(store, roles["second_member"])
    require(left_root == right_root, "recursive members did not share one component")
    shared = mode == "structural" and stage in ("symmetric", "symmetric_rename")
    require((roles["first_member"] == roles["second_member"]) == shared and
            (roles["first_caller"] == roles["second_caller"]) == shared and
            (left_index == right_index) == shared, "wrong symmetric-member disposition")
    return {"catalog": catalog.root_hash, "selections": catalog.mapping, "roles": roles,
            "component": left_root, "selectors": [left_index, right_index], "canonical_group": group,
            "observations": observations(store, stage, roles)}


def transitions(cases, expected):
    """Compare exact changed role sets against an independent transition roster."""
    observed = {}
    for (before, after), changed in zip(zip(cases, list(cases)[1:]), expected, strict=True):
        previous, current = cases[before]["roles"], cases[after]["roles"]
        actual = sorted(role for role in previous if previous[role] != current[role])
        require(actual == sorted(changed), f"incorrect identity invalidation: {before}/{after}")
        observed[f"{before}/{after}"] = actual
    return observed


def compare_archive(rows, prior):
    """Check matched UCM watch outputs and handle equalities without comparing unlike hashes."""
    historic = prior["observations"]
    watch = [row["observations"]["caller"] + [row["observations"][f"{side}_member"][2]
                                             for side in ("first", "second")]
             for stage, row in rows.items() if stage in ("base", "replace_provider", "edit_component")]
    require(watch == historic["observed_values"], "candidate watch differs from published UCM observation")
    pairs = 0
    for left in STAGES:
        for right in STAGES:
            for role in ROLES[:4]:
                expected = historic["term_references"][left][role] == historic["term_references"][right][role]
                same = rows[left]["roles"][role] == rows[right]["roles"][role]
                require(same == expected, f"mismatched UCM identity equality: {left}/{right}/{role}")
                pairs += 1
    return watch, pairs


def archived_checks(store, normal, symmetric):
    """Run retained concrete callers after later source updates."""
    old = normal["base"]["roles"]
    newest = normal["edit_component"]["roles"]
    shared = symmetric["symmetric"]["roles"]
    split = symmetric["symmetry_break"]["roles"]
    values = [
        chosen(store, old["caller"], old["provider"], True),
        chosen(store, newest["caller"], newest["provider"], True),
        call_member(store, old["first_caller"], old["first_member"], 2),
        call_member(store, newest["first_caller"], newest["first_member"], 2),
        call_member(store, shared["first_caller"], shared["first_member"], 0),
        call_member(store, split["first_caller"], split["first_member"], 0),
    ]
    require(values == [3, 4, True, False, False, True], "old exact caller silently retargeted")
    return values


def trials(ordinary, symmetric, prior):
    """Compare both candidate schemes and the explicit refusal of cycles in DAG-only mode."""
    store = ContentStore()
    output = {}
    for mode in MODES:
        normal = {
            stage: case(store, mode, stage, model, "even" if stage == "base" else "tick", "odd",
                        "left" if stage == "base" else "renamed")
            for stage, model in ordinary.items()
        }
        other = {
            stage: case(store, mode, stage, model, "tick" if stage == "symmetric" else "left",
                        "odd" if stage == "symmetric" else "right")
            for stage, model in symmetric.items()
        }
        watch, equality_count = compare_archive(normal, prior)
        members_and_callers = ("first_member", "second_member", "first_caller", "second_caller")
        output[mode] = {
            "ordinary_stages": normal, "symmetric_stages": other,
            "ordinary_transitions": transitions(normal, ((), (), ("caller", "provider"), members_and_callers)),
            "symmetric_transitions": transitions(other, ((), members_and_callers)),
            "matching_ucm_watch": watch, "matching_ucm_role_equality_comparisons": equality_count,
            "retained_exact_caller_checks": archived_checks(store, normal, other),
        }
    dag = {}
    for name, graph in (("ordinary", ordinary["base"]), ("symmetric", symmetric["symmetric"])):
        try:
            publish_definitions(ContentStore(), graph, "dag-only")
        except RecursiveIdentityError as error:
            require(str(error) == "recursive component is unsupported by dag-only policy", "wrong refusal")
            dag[name] = str(error)
        else:
            raise ValueError("DAG-only admitted recursion")
    count = sum(len(sequence) for route in output.values() for collection in ("ordinary_stages", "symmetric_stages")
                for row in route[collection].values() for sequence in row["observations"].values())
    require(count == 862, "incomplete observation matrix")
    return {"candidate_modes": output, "dag_refusals": dag, "candidate_observation_count": count}


def main():
    """Verify exact public inputs and emit the complete cross-system categorical receipt."""
    plan = digest((HERE / "preregister.json").read_bytes())
    require(plan == PLAN_SHA256, "changed preregistration")
    sources = {path: exact(path) for path in DEPENDENCIES}
    prior = json.loads(sources[f"{UCM}/evidence.json"])
    require(all(digest(sources[f"{UCM}/{name}"]) == pin for name, pin in prior["inputs_sha256"].items()),
            "different source archive behind the UCM receipt")
    require(prior["symmetric_control"]["exit"] == 1 and
            prior["symmetric_control"]["bug_reference"] == "E253299", "different UCM symmetry disposition")
    normal = ordinary_stages(sources[f"{UCM}/identity.md"].decode())
    symmetric = symmetric_stages(sources[f"{UCM}/symmetric.md"].decode())
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "preregister_sha256": plan,
        "runner_sha256": digest(Path(__file__).read_bytes()), "input_naturals": NATURALS,
        "source_sha256": {path: digest(blob) for path, blob in sources.items()},
        "archived_ucm_version": prior["ucm_version"], "archived_ucm_sha256": prior["ucm_sha256"],
        "archived_ucm_symmetry": prior["symmetric_control"], **trials(normal, symmetric, prior),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
