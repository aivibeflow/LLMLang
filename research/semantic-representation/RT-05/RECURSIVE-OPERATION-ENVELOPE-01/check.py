"""Cross exact recursive implementation pins with public aliases and interpretation profiles."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "24ba4ca6322aafd5c279ce49121eb0be12edcd33"
PREREGISTERED = "6bc45ecc58e8b35f93c48348e4167e38b448bf5e9ac7ef5d4d7e3311b2ceb476"
PROTOTYPE = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
FILES = ("src/__init__.py", "src/semantic_graph.py", "src/recursive_identity.py")
MODES = ("keyed", "structural")
ALIASES = ("meter.next", "meter.step")
PROFILES = ("wrap-five", "saturate-four")
PROVIDERS = ("base", "tuned")
INPUTS = tuple(product(range(6), range(5)))
FIELDS = ("operation", "current_member", "exact_member", "exact_caller", "binding", "snapshot")

sys.path.insert(0, str(ROOT / PROTOTYPE))
from src.recursive_identity import Call, Definition, External, publish_definitions
from src.semantic_graph import ContentStore, Dependency


class Refused(ValueError):
    """Represent an inadmissible candidate binding rather than a provider fallback."""


def require(condition, message):
    """Check an exact experimental premise."""
    if not condition:
        raise ValueError(message)


def payload_hash(data):
    """Identify the actual public fixture bytes."""
    return sha256(data).hexdigest()


def pinned_sources():
    """Check maintained prototype inputs against the preregistered revision."""
    digests = {}
    for relative in FILES:
        path = f"{PROTOTYPE}/{relative}"
        prior = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
        require(prior == (ROOT / path).read_bytes(), f"changed source: {path}")
        digests[path] = payload_hash(prior)
    return digests


def relation(store, digest, role):
    """Read exactly one recorded dependency of the requested kind."""
    targets = [edge.target_hash for edge in store.get(digest).dependencies if edge.relation == role]
    require(len(targets) == 1, f"wanted one {role} edge")
    return targets[0]


def operation(store, profile):
    """Build a candidate operation from immutable interface, contract and arithmetic interpretation."""
    interface = store.put("rt05-envelope-interface-v1", {"parameters": ["fuel 0..5", "word 0..4"],
                                                        "result": "word 0..4", "entry": "A"})
    contract = store.put("rt05-envelope-public-contract-v1", {
        "contract": "alternate A and B from A; emit each entry through fuel zero",
        "result": "apply one advance at base A, either one or two at base B",
    })
    return store.put("rt05-envelope-operation-v1", {}, (
        Dependency("interface", interface), Dependency("public_contract", contract),
        Dependency("profile", profile),
    ))


def provider(store, mode, profile, contract, revision, renamed=False):
    """Publish one addressed recursive pair and a retained exact caller."""
    left, right, top = ("first", "second", "caller") if renamed else ("left", "right", "entry")
    entries = {
        left: Definition(("A", 1, External(profile), External(contract), Call(right)), "member-a"),
        right: Definition(("B", 1 if revision == "base" else 2, External(profile),
                           External(contract), Call(left)), "member-b"),
        top: Definition((External(contract), Call(left))),
    }
    if renamed:
        entries = dict(reversed(list(entries.items())))
    exact = publish_definitions(store, entries, mode)
    return {key: exact[name] for key, name in (("entry", left), ("other_member", right), ("caller", top))}


def member_group(store, entry):
    """Recover the exact recursive member position in its immutable group."""
    member = store.get(entry)
    require(member.kind == "rt05-recursive-member-v1", "not an exact recursive member")
    root = relation(store, entry, "member_of")
    group = store.get(root)
    require(group.kind in {f"rt05-recursive-{mode}-v1" for mode in MODES}, "mismatched recursive scheme")
    position = member.payload["position"]
    rows = group.payload
    require(type(position) is int and 0 <= position < len(rows) == 2, "unsupported member position")
    return root, rows, position


def addressed_scope(store, entry):
    """Read the profile and provided contract in the exact addressed recursive closure."""
    root, rows, _ = member_group(store, entry)
    profile, = {row["body"][2]["external"] for row in rows}
    contract, = {row["body"][3]["external"] for row in rows}
    require(set(store.get(root).dependencies) == {Dependency("uses", profile), Dependency("uses", contract)},
            "wrong exact recursive profile and contract dependencies")
    require(store.get(profile).kind == "rt05-envelope-profile-v1", "wrong profile kind")
    require(store.get(contract).kind == "rt05-envelope-public-contract-v1", "wrong provided-contract kind")
    return profile, contract


def bind(store, op, member):
    """Select an exact member under the operation's same admitted interpretation."""
    profile, contract = addressed_scope(store, member)
    if profile != relation(store, op, "profile"):
        raise Refused("different interpretation profile")
    if contract != relation(store, op, "public_contract"):
        raise Refused("unmatched exact provided contract")
    _, rows, index = member_group(store, member)
    if rows[index]["body"][0] != {"literal": "A"}:
        raise Refused("different operation entry role")
    return store.put("rt05-envelope-binding-v1", {}, (
        Dependency("operation", op), Dependency("implementation", member),
    ))


def snapshot(store, alias, binding):
    """Put one qualified name and its selected binding in a discoverability snapshot."""
    return store.put("rt05-envelope-catalog-v1", {"qualified_name": alias},
                     [Dependency("selected_binding", binding)])


def select(store, catalog, alias):
    """Resolve a current public alias to exactly the recorded implementation."""
    if store.get(catalog).payload["qualified_name"] != alias:
        raise Refused("unknown qualified name in catalog")
    binding = relation(store, catalog, "selected_binding")
    return relation(store, binding, "implementation")


def explicit(store, caller):
    """Follow the ordered body and dependency of an actual prototype exact call."""
    if caller not in store:
        raise Refused("missing exact caller object")
    record = store.get(caller)
    require(record.kind == "rt05-definition-v1", "exact nonrecursive call wrapper required")
    required, target = record.payload
    exact = target["exact_call"]
    obligation = required["external"]
    require(set(record.dependencies) == {Dependency("uses", exact), Dependency("uses", obligation)},
            "inconsistent exact call or required contract")
    require(addressed_scope(store, exact)[1] == obligation, "wrong required contract")
    return exact


def claim_selected(store, catalog, name, claimed_exact):
    """Check a purported current target without reinterpreting an old exact call."""
    if select(store, catalog, name) != claimed_exact:
        raise Refused("stale exact selected member")


def run_member(store, member, fuel, value):
    """Interpret the addressed literal/recursion tokens in the bounded public fixture."""
    _, rows, position = member_group(store, member)
    profile_pin, contract_pin = addressed_scope(store, member)
    profile = store.get(profile_pin).payload["arithmetic"]
    trace = []
    for depth in range(fuel + 1):
        tag, delta, interpretation, contract, nxt = rows[position]["body"]
        trace.append(tag["literal"])
        require((interpretation["external"], contract["external"]) == (profile_pin, contract_pin),
                "nested call changed interpretation or provided contract")
        if depth == fuel:
            total = value + delta["literal"]
            if total >= 5:
                total = total - 5 if profile == "wrap-five" else 4
            return [total, "".join(trace)]
        position = nxt["local_call"]
        require(type(position) is int and 0 <= position < len(rows), "incorrect local call selector")


def expected(profile, provider_revision, fuel, value):
    """Use parity and closed arithmetic to predict one exact implementation outcome."""
    repeats, odd = divmod(fuel, 2)
    trace = "AB" * repeats + ("AB" if odd else "A")
    step = 2 if odd and provider_revision == "tuned" else 1
    raw = value + step
    return [raw % 5 if profile == "wrap-five" else min(raw, 4), trace]


def observations(store, member, profile, provider_revision):
    """Compare every addressed run with exact independent and public relation expectations."""
    received = [run_member(store, member, *pair) for pair in INPUTS]
    direct = [expected(profile, provider_revision, *pair) for pair in INPUTS]
    require(received == direct, "addressed execution disagrees with closed oracle")
    for outcome, pair in zip(received, INPUTS, strict=True):
        allowed = [expected(profile, revision, *pair) for revision in PROVIDERS]
        require(outcome in allowed, "exact implementation outside complete public relation")
    return received


def axes_check(rows):
    """Check every adjacent factor flip against its preregistered identity mask."""
    expected_changes = (
        {"binding", "snapshot", "current_member"},
        {"exact_caller", "exact_member"},
        {"snapshot"},
        set(FIELDS),
    )
    totals = Counter()
    for key, observations in rows.items():
        mode, *choices = key
        for index, axis in enumerate(("selection", "exact_pin", "public_alias", "profile")):
            if choices[index]:
                continue
            changed = choices.copy()
            changed[index] = 1
            other = rows[(mode, *changed)]
            observed = {field for field in FIELDS if observations[field] != other[field]}
            require(observed == expected_changes[index], f"scope invalidation mismatch: {axis}/{key}")
            totals[axis] += 1
    return dict(totals)


def controls(store, data, operations):
    """Refuse stale selected targets, old aliases, crossed profiles and absent exact pins."""
    outcomes = {}

    def refuse(label, thunk, reason):
        """Check the exact admission class, then retain it in the evidence."""
        try:
            thunk()
        except Refused as exc:
            require(str(exc) == reason, f"wrong refusal for {label}")
            outcomes[label] = reason
        else:
            raise ValueError(f"wrongly admitted {label}")

    for mode in MODES:
        old = data[(mode, 0, 0, 0, 0)]
        replaced = data[(mode, 1, 0, 0, 0)]
        renamed = data[(mode, 0, 0, 1, 0)]
        refuse(mode + "/stale-current", lambda: claim_selected(
            store, replaced["snapshot"], ALIASES[0], old["current_member"]), "stale exact selected member")
        refuse(mode + "/old-alias", lambda: select(store, renamed["snapshot"], ALIASES[0]),
               "unknown qualified name in catalog")
        refuse(mode + "/different-profile", lambda: bind(store, operations[1], old["current_member"]),
               "different interpretation profile")
        refuse(mode + "/absent-exact", lambda: explicit(store, "f" * 64), "missing exact caller object")
        require(explicit(store, old["exact_caller"]) == old["exact_member"] == replaced["exact_member"],
                "old exact pin failed after alias binding change")
    return outcomes


def trials(store):
    """Build the complete factor cube and evaluate both call-resolution routes."""
    profiles = [store.put("rt05-envelope-profile-v1", {"arithmetic": name}) for name in PROFILES]
    operations = [operation(store, profile) for profile in profiles]
    archives = {}
    for mode, profile, version in product(MODES, range(2), range(2)):
        contract = relation(store, operations[profile], "public_contract")
        route = provider(store, mode, profiles[profile], contract, PROVIDERS[version])
        renamed = provider(store, mode, profiles[profile], contract, PROVIDERS[version], renamed=True)
        require(route == renamed, "equivalent member-name rewrite changed addresses")
        archives[mode, profile, version] = route
    rows = {}
    for mode, selected, pinned, alias, profile in product(MODES, *(range(2) for _ in range(4))):
        selected_release = archives[mode, profile, selected]
        pinned_release = archives[mode, profile, pinned]
        binding = bind(store, operations[profile], selected_release["entry"])
        catalog = snapshot(store, ALIASES[alias], binding)
        selected_impl = select(store, catalog, ALIASES[alias])
        direct_impl = explicit(store, pinned_release["caller"])
        require(selected_impl == selected_release["entry"], "selected exact provider changed")
        require(direct_impl == pinned_release["entry"], "direct caller resolved by alias")
        rows[mode, selected, pinned, alias, profile] = {
            "operation": operations[profile], "current_member": selected_impl, "exact_member": direct_impl,
            "exact_caller": pinned_release["caller"], "binding": binding, "snapshot": catalog,
            "selected_outputs": observations(store, selected_impl, PROFILES[profile], PROVIDERS[selected]),
            "exact_outputs": observations(store, direct_impl, PROFILES[profile], PROVIDERS[pinned]),
        }
    for key, row in rows.items():
        if key[0] == "keyed":
            other = rows[("structural", *key[1:])]
            require(row["selected_outputs"] == other["selected_outputs"] and
                    row["exact_outputs"] == other["exact_outputs"], "address scheme changed execution")
    matrix = axes_check(rows)
    require(len(rows) == 32 and sum(matrix.values()) == 64, "factor cube was incomplete")
    exact_archives = []
    for (mode, profile, revision), entry in archives.items():
        root, rows_in_group, selector = member_group(store, entry["entry"])
        profile_hash, contract_hash = addressed_scope(store, entry["entry"])
        exact_archives.append({"scheme": mode, "profile": PROFILES[profile], "provider": PROVIDERS[revision],
                               "group_hash": root, "group_members": rows_in_group, "entry_selector": selector,
                               "profile_hash": profile_hash, "provided_contract": contract_hash,
                               "exact_caller_tokens": store.get(entry["caller"]).payload, **entry})
    return {
        "settings": [{"axes": [mode, PROVIDERS[s], PROVIDERS[p], ALIASES[a], PROFILES[i]], **value}
                     for (mode, s, p, a, i), value in rows.items()],
        "adjacent_factor_comparisons": matrix, "controls": controls(store, rows, operations),
        "operation_scopes": [{kind: relation(store, op, kind) for kind in
                              ("interface", "public_contract", "profile")} | {"operation": op}
                             for op in operations],
        "archives": exact_archives, "addressed_execution_count": 2 * len(rows) * len(INPUTS),
    }


def main():
    """Record checked inputs, exact candidate identities and the complete result matrix."""
    raw = (HERE / "preregister.json").read_bytes()
    require(payload_hash(raw) == PREREGISTERED, "changed preregistered scope")
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "inputs": INPUTS,
        "preregister_sha256": payload_hash(raw), "source_sha256": pinned_sources(),
        "runner_sha256": payload_hash(Path(__file__).read_bytes()), **trials(ContentStore()),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
