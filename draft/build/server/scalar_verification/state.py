"""State-contract verification: lower the server's state program to Boogie.

The server (draft/src/server/state_obligations.rs) derives exact write
footprints, the due rules per callable, and a body IR for every callable in
the state proof scope. This module emits the Boogie obligations and checks
them with Boogie and Z3 under the same evidence policy as the scalar route:

- one ``body_state_*`` procedure per scoped callable with entry premises,
  per-write boundary assertions, and exit ensures (the observable return);
- one ``required_state_*`` spec procedure per callable for modular callers;
- one compatibility probe per contract with invariant rules, expected to
  error with a replayable model (a compatible contract); a probe that
  verifies is a proven contradiction; an unknown probe follows the
  contract's declared compatibility mode with the fail-closed static
  default.

Symbols: an instance's field symbol is ``<prefix>_<field>``; an exclusive
receiver parameter additionally carries the out symbol ``<prefix>_<field>_o``
(the current state; the plain symbol is the entry value). Field names may be
dotted component paths (``inner.lower``), and the instance's tracked fields
(its ``tracked`` program entry) already carry them flattened
(``inner_lower``), so every symbol is an identifier: the resolver flattens
requested paths the same way. A nested place ``p.inner`` resolves to a
component *view* — a slot that shares the owner's prefix and adds the member
path — whose flat symbols coincide with the owner's flattened fields.

Exposure checks (C06): every call boundary that hands instance state to a
callee — a shared, exclusive, or owning borrow argument, an owned value
argument, or a dot-call receiver (the same borrow form) — asserts the
invariant rules whose affected paths the callee's exact footprint can
observe over the exposed instance, tagged ``state exposure:`` with the
observation boundary. A proven disjoint footprint (no read or write of the
affected paths) runs without the assert: an unrelated effect may execute
during private staging. Whole-instance writes observe every affected path;
native or builtin callees never reach this program (the server rejects them
as unsupported), which is the conservative treatment of a missing foreign
effect declaration.

Managed regions (C07): a domain contract admitted by a region resolves each
role to the same-named member of the region aggregate (the server derives
the mapping and sends it as ``regions`` plus per-role ``member`` pins), so
the domain's rules bind to the member places of any admitted instance. The
update protocol lowers as follows: ``region_admit`` is a construction (the
staged candidate of a scope, or the admitted handle of a factory),
``region_lock``/``region_unlock`` are discipline-only statements (the
scoped mutex is the runtime boundary; the proof needs no state), and
``region_publish`` is the commit point: every rule due at
``transaction_commit`` is asserted over the staged candidate against the
stage-to-publish interval (``before`` = the published entry state,
``after`` = the candidate), then the candidate is swapped into the
published place in one parallel assignment — the indivisible publication
that makes readers observe exactly one whole version. A scope that fails
publishes nothing, so the prior version (and its rules) survive untouched.
"""

from hashlib import sha256
from pathlib import Path
import json
import os
import re
import shutil
import signal
import subprocess
from tempfile import TemporaryDirectory

from .contract import ContractError
from .frontend import INTEGER_TYPES
from .verify import bounded


ARITHMETIC = frozenset({"+", "-", "*"})
COMPARISONS = frozenset({"==", "!=", "<", "<=", ">", ">="})
INT_TYPES = frozenset(INTEGER_TYPES)
INVARIANT_REQUIREMENT = "state invariant: "
TRANSITION_REQUIREMENT = "state transition: "
EXPOSURE_REQUIREMENT = "state exposure: "
CONTRADICTION_REQUIREMENT = "state contradiction: "
CALLEE_REQUIREMENT = "state callee precondition: "
SLOT_REQUIREMENT = "state dispatch precondition: "
ARITHMETIC_REQUIREMENT = "state arithmetic: "
STATUS_ORDER = ("REJECTED", "ERROR", "UNKNOWN", "UNSUPPORTED", "VERIFIED")

SUPPORT = """\
function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}
"""


class UnsupportedState(ValueError):
    """A callable or contract outside the supported state profile."""


def scalar_type(kind):
    """The Boogie type of one verifier scalar kind."""
    if kind == "bool":
        return "bool"
    if kind in INT_TYPES:
        return "int"
    raise UnsupportedState(f"unsupported scalar kind {kind!r}")


def flatten(field):
    """The flat symbol spelling of one canonical field path."""
    return str(field).replace(".", "_")


def field_symbol(prefix, field):
    return f"{prefix}_{flatten(field)}"


def out_symbol(prefix, field):
    return f"{prefix}_{flatten(field)}_o"


def view_symbol(prefix, path, field):
    """The symbol of one field of an instance viewed through ``path`` — the
    same flat name the owning instance declares for the component leaf."""
    parts = list(path) + [flatten(field)]
    return "_".join([prefix] + parts)


def predicate(ir, names):
    """Lower one Contract-IR term to Boogie text.

    ``names`` resolves one dotted state path to its Boogie symbol. Terms
    mirror the shared scalar Contract IR.
    """
    op = ir["op"]
    if op == "literal":
        value = ir["value"]
        return str(value).lower() if ir["type"] == "Bool" else value
    if op == "variable":
        return names(ir["name"])
    args = [predicate(arg, names) for arg in ir["args"]]
    if op in {"not", "negate"}:
        return f"({'!' if op == 'not' else '-'}{args[0]})"
    if op in {"and", "or"}:
        return "(" + (" && " if op == "and" else " || ").join(args) + ")"
    if op in ARITHMETIC or op in COMPARISONS:
        return f"({args[0]} {op} {args[1]})"
    if op == "quotient":
        return f"quotient({', '.join(args)})"
    raise UnsupportedState(f"unsupported predicate operator {op!r}")


def term_paths(term):
    """The dotted state paths one predicate reads."""
    found = set()

    def walk(node):
        if node["op"] == "variable":
            found.add(node["name"])
        for arg in node.get("args", ()):
            walk(arg)

    walk(term)
    return found


class Program:
    """The state program: contracts, callables, and stable aliases."""

    def __init__(self, program):
        if program.get("semantics") != "llmlang-state-verifier/v5":
            raise UnsupportedState("unsupported state program semantics")
        self.contracts = program["contracts"]
        self.functions = program["functions"]
        self.by_hash = {function["impl_hash"]: function for function in self.functions}
        self.aliases = {
            impl: f"state_{index}"
            for index, impl in enumerate(sorted(self.by_hash))
        }
        # The tracked leaf surface per revision (C06): flat field entries and
        # the contracted component chains under its embedded members.
        self.tracked = program.get("tracked") or {}
        # The admitted regions (C07): revision -> {"contract", "members"}.
        self.regions = program.get("regions") or {}

    def region_of(self, struct):
        """The admitted region of one aggregate revision, or None."""
        return self.regions.get(struct)

    def probe_fields(self, role):
        """The shape fields one probe role ranges over: a declared field
        view, or the pinned revision's tracked surface."""
        if role.get("fields"):
            return role["fields"]
        return self.shape_of(role.get("struct"))

    def surface_of(self, struct):
        return self.tracked.get(struct) or {}

    def shape_of(self, struct):
        """The tracked flat leaf fields of one revision."""
        return [
            (field["name"], field["type"])
            for field in self.surface_of(struct).get("fields", ())
        ]

    def components(self, struct):
        """The contracted component chains of one revision, one entry per
        prefix level: ``{"path": [...], "struct": revision}``."""
        return self.surface_of(struct).get("components", ())

    def contracts_of(self, struct):
        """Every contract whose roles bind this revision."""
        return [
            contract for contract in self.contracts
            if any(role.get("struct") == struct for role in contract["roles"])
        ]

    def instances_of(self, slots):
        """Every contract-bound top-level instance of the program keyed by
        revision."""
        found = {}
        for slot in slots.values():
            if slot["form"] == "record":
                found.setdefault(slot["struct"], slot)
        return found

    def views_of(self, slot):
        """The instance and every component view under it (C06): the owner
        first, then one view per contracted component chain level. Component
        entries carry paths relative to their own revision, so a nested view
        composes them with the slot's own path (C08 parent chains of depth
        two and more)."""
        views = [slot]
        base = tuple(slot.get("path", ()))
        for entry in self.components(slot["struct"]):
            views.append({
                "form": "record", "prefix": slot["prefix"],
                "path": base + tuple(entry["path"]), "struct": entry["struct"],
                "mode": slot.get("mode", "owned"),
                "fields": self.shape_of(entry["struct"]),
            })
        return views

    def scope_pairs(self, slots, view, instances):
        """The contract/roles pairs bound around one view (top-level slot or
        component view): every role resolves to the first matching view of
        the instance, or to a top-level instance of the role's revision. A
        C07 domain role with a ``member`` pin resolves to the same-named
        member place of the admitted region instance, which is what lets
        two roles share one revision (source and destination accounts)."""
        candidates = self.views_of(view)
        pairs = []
        for contract in self.contracts:
            roles = {}
            complete = True
            for role in contract["roles"]:
                member = role.get("member")
                if member:
                    target = next(
                        (candidate for candidate in candidates
                         if tuple(candidate.get("path", ())) == (member,)
                         and candidate["struct"] == role.get("struct")),
                        None,
                    )
                else:
                    struct = role.get("struct")
                    target = next(
                        (candidate for candidate in candidates
                         if candidate["struct"] == struct),
                        None,
                    )
                    # The revision fallback binds a top-level instance of the
                    # role's revision around its own (root) view only. A
                    # component view binds the contracts of its own subtree:
                    # the enclosing contracts of the owners assert at the
                    # owners' views, never over the result sink symbols
                    # (C08 parent chains).
                    if target is None and not view.get("path"):
                        target = instances.get(struct)
                if target is None:
                    complete = False
                    break
                roles[role["name"]] = target
            if complete:
                pairs.append((contract, roles))
        return pairs


class Emitter:
    """Emit one callable's body and required procedures."""

    def __init__(self, program, function):
        self.program = program
        self.function = function
        self.alias = program.aliases[function["impl_hash"]]
        self.locals = []
        self.statements = []
        self.assertions = 0
        self.operation_index = 0
        self.exit_captures = 0
        # Call-site counter: temporaries of two calls to one callee must
        # not collide (a callable may call the same reader twice).
        self.call_index = 0

    # -- symbol table -------------------------------------------------------

    def build_slots(self):
        """The entry symbol table (parameters only; locals join during the
        body walk) with the Boogie in and out declarations."""
        slots = {}
        ins, outs = [], []
        for index, param in enumerate(self.function["params"]):
            kind = param["type"]
            name = param["name"]
            if "kind" in kind:
                slots[name] = {"form": "scalar", "symbol": name, "type": kind["kind"]}
                ins.append((name, kind["kind"]))
                continue
            record, mode = kind["record"], kind.get("mode", "owned")
            fields = self.program.shape_of(record)
            slots[name] = {"form": "record", "prefix": name, "struct": record,
                           "mode": mode, "fields": fields,
                           "writable": mode == "owned" and bool(param.get("param"))}
            for field, field_type in fields:
                ins.append((field_symbol(name, field), field_type))
                # Exclusive borrows and owned parameters mutate through
                # their out symbols: an exclusive receiver writes its
                # receiver, and an owned parameter hands its value to a C10
                # owning handle whose dispatch mutates it.
                if mode == "exclusive" or (mode == "owned" and param.get("param")):
                    outs.append((out_symbol(name, field), field_type))
        result = self.function["result"]
        if "record" in result:
            for field, field_type in self.program.shape_of(result["record"]):
                outs.append((field_symbol("res", field), field_type))
        elif result.get("kind") not in (None, "never"):
            outs.append(("result_value", result["kind"]))
        return slots, ins, outs

    def current_symbol(self, slot, field):
        if slot["form"] != "record":
            return slot["symbol"]
        symbol = view_symbol(slot["prefix"], slot.get("path", ()), field)
        # Exclusive borrows and owned parameters mutate through their out
        # symbols (the prelude flows the entry values into them).
        if slot.get("mode") == "exclusive" or slot.get("writable"):
            return f"{symbol}_o"
        return symbol

    def entry_symbol(self, slot, field):
        if slot["form"] != "record":
            return slot["symbol"]
        return view_symbol(slot["prefix"], slot.get("path", ()), field)

    def instances(self, slots):
        """Every live instance keyed by revision: the top-level slots plus
        this callable's record result."""
        instances = self.program.instances_of(slots)
        result = self.function["result"]
        if "record" in result and result["record"] not in instances:
            instances[result["record"]] = {
                "form": "record", "prefix": "res", "struct": result["record"],
                "mode": "owned", "fields": self.program.shape_of(result["record"]),
            }
        return instances

    def resolver(self, roles, before, current=True):
        """The state-path resolver for one predicate over bound roles."""
        def resolve(path):
            segments = path.split(".")
            view = None
            if segments[0] in ("before", "after"):
                view = segments.pop(0)
            role, field = segments[0], ".".join(segments[1:])
            slot = roles[role]
            if view == "before":
                return before.get((slot["prefix"], field),
                                  self.entry_symbol(slot, field))
            return self.current_symbol(slot, field) if current else \
                self.entry_symbol(slot, field)

        return resolve

    # -- nested places ------------------------------------------------------

    def component_view(self, slot, path, struct):
        """One component view of a slot: the owner's prefix, the member path,
        and the component's own tracked fields."""
        return {
            "form": "record", "prefix": slot["prefix"], "path": tuple(path),
            "struct": struct, "mode": slot.get("mode", "owned"),
            "fields": self.program.shape_of(struct),
        }

    def place_tuple(self, place):
        """The normalized place tuple: a whole-instance place may spell its
        root as a bare symbol string (``["place", ir]``), a component place
        nests the member path."""
        if isinstance(place, str):
            return (place,)
        return tuple(place)

    def walk_place(self, place, slots):
        """Resolve a place path through embedded values. Returns the owner
        chain (the root slot first, then one view per descended component
        level), the member path consumed, the revision at the deepest
        component level, and the leaf member name — None when the place
        addresses a whole instance (the root record or a component).
        Component entries carry paths relative to their own revision, so the
        walk matches them per level and composes the full view path with the
        slot's own path (C08 parent chains of depth two and more)."""
        slot = slots.get(place[0])
        if slot is None:
            raise UnsupportedState(f"unbound place root {place[0]!r}")
        members = list(place[1:])
        if slot["form"] != "record" and members:
            raise UnsupportedState("projection through a scalar slot")
        if slot["form"] != "record":
            return [slot], (), None, None
        base = tuple(slot.get("path", ()))
        full = []
        struct = slot["struct"]
        views = [slot]
        leaf = None
        for member in members:
            # Component entries are relative to their own revision, so every
            # level matches the one member against the current struct's own
            # entries and accumulates the full view path.
            entry = next(
                (item for item in self.program.components(struct)
                 if list(item["path"]) == [member]),
                None,
            )
            if entry is None:
                leaf = member
                break
            full = full + [member]
            struct = entry["struct"]
            views.append(self.component_view(slot, base + tuple(full), struct))
        return views, base + tuple(full), struct, leaf

    # -- procedure emission -------------------------------------------------

    def observable_views(self, slots):
        """The instance views an operation exit exposes: exclusive
        receivers, writable owned parameters (C10 owning-handle receivers),
        and the record result, each with its component views."""
        found = []
        for slot in slots.values():
            if slot["form"] == "record" and (
                slot.get("mode") == "exclusive" or slot.get("writable")
            ):
                found.extend(self.program.views_of(slot))
        result = self.function["result"]
        if "record" in result:
            found.extend(self.program.views_of({
                "form": "record", "prefix": "res", "struct": result["record"],
                "mode": "owned", "fields": self.program.shape_of(result["record"]),
            }))
        return found

    def signature_clauses(self, slots, ins, with_body):
        """Requires and ensures shared by the body and required procedures."""
        ranges = [bounded(symbol, kind) for symbol, kind in ins
                  if kind in INT_TYPES]
        requires = ["(" + " && ".join(ranges) + ")"]
        provided = self.function.get("provided")

        def provided_names(path):
            if path == "result":
                return "result_value"
            for param in self.function["params"]:
                if param.get("source") == path and "kind" in param["type"]:
                    return param["name"]
            return path

        if provided:
            for rule in provided["requires"]:
                requires.append(predicate(rule, provided_names))
        ensures = []
        result = self.function["result"]
        if "record" in result:
            for field, kind in self.program.shape_of(result["record"]):
                ensures.append(bounded(field_symbol("res", field), kind))
        elif result.get("kind") not in (None, "never"):
            ensures.append(bounded("result_value", result["kind"]))
        if provided:
            for rule in provided["ensures"]:
                ensures.append(predicate(rule, provided_names))
        # Exit duties: invariants at every observable return, plus the
        # operation-interval transitions of later boundaries, per observable
        # instance and its component views (C06: an observable aggregate
        # exposes its embedded values too). Each clause carries a report
        # message so a failed postcondition names the exact function,
        # contract, rule, and boundary.
        instances = self.instances(slots)
        for view in self.observable_views(slots):
            for contract, roles in self.program.scope_pairs(slots, view, instances):
                for rule in contract["rules"]:
                    if rule["kind"] == "invariant":
                        names = self.resolver(roles, {})
                        message = (f"{INVARIANT_REQUIREMENT}{self.alias}|"
                                   f"{contract['contract_hash']}|{rule['rule_hash']}|"
                                   f"{rule['boundary']}")
                        ensures.append('  ensures {:msg "' + message + '"} '
                                       + predicate(rule["predicate"], names) + ";")
                    elif rule["kind"] == "transition" and rule["boundary"] == "operation_exit":
                        # C07: a transition at `transaction_commit` reads the
                        # stage-to-publish interval and discharges at the
                        # managed publication only; the exit is not its
                        # boundary. A staged-and-failed update completes no
                        # publication interval, so its exit keeps the prior
                        # version without a transition duty.
                        before = {}
                        for path in sorted(term_paths(rule["predicate"])):
                            if not path.startswith("before."):
                                continue
                            segments = path.split(".", 2)
                            role, field = segments[1], segments[2]
                            slot = roles[role]
                            before[(slot["prefix"], field)] = \
                                self.entry_symbol(slot, field)
                        names = self.resolver(roles, before)
                        message = (f"{TRANSITION_REQUIREMENT}{self.alias}|"
                                   f"{contract['contract_hash']}|{rule['rule_hash']}|"
                                   f"{rule['boundary']}")
                        ensures.append('  ensures {:msg "' + message + '"} '
                                       + predicate(rule["predicate"], names) + ";")
        _ = with_body
        return requires, ensures

    def body(self):
        slots, ins, outs = self.build_slots()
        requires, ensures = self.signature_clauses(slots, ins, with_body=True)
        header = [
            f"procedure body_{self.alias}("
            + ", ".join(f"{symbol}: {scalar_type(kind)}" for symbol, kind in ins)
            + ") returns ("
            + ", ".join(f"{symbol}: {scalar_type(kind)}" for symbol, kind in outs)
            + ")",
            "  requires " + requires[0] + ";",
            *(f"  requires {clause};" for clause in requires[1:]),
            *(clause if clause.endswith(";") else f"  ensures {clause};"
              for clause in ensures),
        ]
        # Body prelude: flow the exclusive out symbols from their entry
        # values, then assume the entry premises. A parameter of a
        # contracted revision was published valid — its whole aggregate,
        # embedded values included (C06) — so every view of a record
        # parameter gets its invariant premise; fresh instances get none.
        for slot in slots.values():
            if slot["form"] == "record" and (
                slot.get("mode") == "exclusive" or slot.get("writable")
            ):
                for field, _ in slot["fields"]:
                    self.statements.append(
                        f"{out_symbol(slot['prefix'], field)} := "
                        f"{field_symbol(slot['prefix'], field)};"
                    )
        instances = self.instances(slots)
        for slot in slots.values():
            if slot["form"] != "record":
                continue
            for view in self.program.views_of(slot):
                for contract, roles in self.program.scope_pairs(slots, view, instances):
                    for rule in contract["rules"]:
                        if rule["kind"] != "invariant":
                            continue
                        names = self.resolver(roles, {}, current=False)
                        self.statements.append(
                            f"assume {predicate(rule['predicate'], names)};"
                        )
        self.walk(self.function["body"], slots)
        header.append("{")
        header.extend(self.locals)
        header.extend(f"  {line}" for line in self.statements)
        header.append("}")
        return "\n".join(header)

    def required(self):
        """The caller-facing spec: the same signature clauses, no body."""
        slots, ins, outs = self.build_slots()
        requires, ensures = self.signature_clauses(slots, ins, with_body=False)
        return "\n".join([
            f"procedure required_{self.alias}("
            + ", ".join(f"{symbol}: {scalar_type(kind)}" for symbol, kind in ins)
            + ") returns ("
            + ", ".join(f"{symbol}: {scalar_type(kind)}" for symbol, kind in outs)
            + ");",
            "  requires " + requires[0] + ";",
            *(f"  requires {clause};" for clause in requires[1:]),
            *(clause if clause.endswith(";") else f"  ensures {clause};"
              for clause in ensures),
        ])

    # -- body walk ----------------------------------------------------------

    def walk(self, statements, slots):
        for statement in statements:
            self.statement(statement, slots)

    def statement(self, statement, slots):
        kind, *parts = statement
        if kind == "let":
            self.bind(parts[0], parts[1], slots)
        elif kind == "assign":
            self.scalar_assign(parts[0], parts[1], slots)
        elif kind == "assign_record":
            self.record_assign(parts[0], parts[1], slots)
        elif kind == "return":
            self.return_statement(parts[0], slots)
        elif kind == "if":
            condition, yes, no = parts
            cond = self.value_expression(condition, slots)
            self.statements.append(f"if ({cond}) {{")
            self.walk(yes, slots)
            self.statements.append("} else {")
            self.walk(no, slots)
            self.statements.append("}")
        elif kind == "trap":
            self.statements.append("assume false;")
        elif kind in ("region_lock", "region_unlock"):
            # C07: the scoped mutex is the runtime boundary; the proof needs
            # no state for the discipline itself.
            pass
        elif kind == "region_publish":
            self.region_publish(parts[0], parts[1], slots)
        else:
            raise UnsupportedState(f"unsupported statement {kind!r}")

    def region_publish(self, region_place, candidate_place, slots):
        """The managed commit point (C07): assert every rule due at
        ``transaction_commit`` over the staged candidate against the
        stage-to-publish interval, then swap the candidate into the
        published place in ONE parallel assignment. The domain's roles
        resolve to the region's member places for ``before`` (the entry
        state of the published version) and to the candidate's member places
        for ``after`` and the invariant reads."""
        views, _path, region_struct, leaf = self.walk_place(self.place_tuple(region_place), slots)
        if leaf is not None or views[-1].get("path", ()):
            raise UnsupportedState("the publication targets the whole region place")
        region = views[-1]
        candidate = slots.get(candidate_place[0])
        if candidate is None or candidate["form"] != "record" \
                or candidate["struct"] != region["struct"]:
            raise UnsupportedState("the publication stages a candidate of the region's revision")
        entry = self.program.region_of(region_struct)
        if entry is None:
            raise UnsupportedState("the publication targets a revision that admits no region")
        contract_hash = entry["contract"]
        contract = next(
            (row for row in self.program.contracts
             if row["contract_hash"] == contract_hash),
            None,
        )
        if contract is None:
            raise UnsupportedState("the region's domain contract is outside the state program")
        members = {
            role["name"]: role.get("member")
            for role in contract["roles"]
            if role.get("member")
        }

        def resolve(path):
            segments = path.split(".")
            view = None
            if segments[0] in ("before", "after"):
                view = segments.pop(0)
            role, field = segments[0], ".".join(segments[1:])
            member = members.get(role)
            if member is None:
                raise UnsupportedState(
                    f"the publication reads role {role!r} outside the region's member mapping")
            if view == "before":
                # The published entry state: the region's plain (entry)
                # symbols carry it through the whole scope.
                return view_symbol(region["prefix"], (member,), field)
            # The invariant reads and the ``after`` view read the candidate.
            return view_symbol(candidate["prefix"], (member,), field)

        for rule in contract["rules"]:
            if rule["boundary"] != "transaction_commit":
                continue
            self.assertions += 1
            tag = f"commit_{self.alias}_{self.assertions}"
            requirement = INVARIANT_REQUIREMENT if rule["kind"] == "invariant" \
                else TRANSITION_REQUIREMENT
            message = (f"{requirement}{self.alias}|"
                       f"{contract['contract_hash']}|{rule['rule_hash']}|"
                       "transaction_commit")
            # The capture state rides an assume BEFORE the assert: a
            # counterexample trace reaches the assume on its way to the
            # failing assertion, so the replay reads the staged state.
            self.statements.append(
                f'assume {{:captureState "{tag}"}} true;')
            self.statements.append(
                'assert {:msg "' + message + '"} '
                + predicate(rule["predicate"], resolve) + ";"
            )
        # One parallel assignment: the candidate becomes the published
        # version indivisibly, and the candidate is consumed.
        targets = [self.current_symbol(region, field) for field, _ in region["fields"]]
        values = [field_symbol(candidate["prefix"], field) for field, _ in candidate["fields"]]
        if not targets:
            raise UnsupportedState("the publication swaps a region without tracked fields")
        self.statements.append(
            ", ".join(targets) + " := " + ", ".join(values) + ";"
        )

    def place_slot(self, place, slots):
        """Compatibility wrapper: the deepest view of a whole place."""
        views, _path, _struct, leaf = self.walk_place(place, slots)
        if leaf is not None:
            raise UnsupportedState("the place names a scalar member")
        return views[-1], list(_path)

    def value_expression(self, expression, slots):
        """Lower a scalar IR expression."""
        kind, *parts = expression
        if kind in INT_TYPES:
            return str(parts[0])
        if kind == "bool":
            return str(parts[0]).lower()
        if kind == "var":
            slot = slots.get(parts[0])
            if slot is None or slot["form"] != "scalar":
                raise UnsupportedState(f"unbound scalar {parts[0]!r}")
            return slot["symbol"]
        if kind == "field":
            views, _path, _struct, leaf = self.walk_place(self.place_tuple(parts[0]), slots)
            if leaf is None or views[-1]["form"] != "record":
                raise UnsupportedState("field reads name a scalar leaf of a record place")
            return self.current_symbol(views[-1], leaf)
        if kind == "un":
            operator, operand = parts
            return f"({operator}{self.value_expression(operand, slots)})"
        if kind == "bin":
            operator, left, right = parts
            l = self.value_expression(left, slots)
            r = self.value_expression(right, slots)
            if operator in ARITHMETIC or operator == "/":
                return self.operation_value(operator, l, r)
            return f"({l} {operator} {r})"
        raise UnsupportedState(f"unsupported expression {kind!r}")

    def fresh_local(self, name, boogie_type):
        self.locals.append(f"  var {name}: {boogie_type};")

    def operation_value(self, operator, left, right):
        """One arithmetic operation with the fragment's overflow discipline:
        the runtime panics on i64 overflow and on a zero divisor, so the
        proof asserts the bounds (and the divisor) at the operation."""
        index = self.operation_index
        self.operation_index += 1
        temp = f"op_{self.alias}_{index}"
        self.fresh_local(temp, "int")
        if operator == "/":
            self.statements.append(
                'assert {:msg "' + ARITHMETIC_REQUIREMENT + self.alias + "|" + str(index)
                + '"} (' + right + " != 0);"
            )
            self.statements.append(f"{temp} := quotient({left}, {right});")
        else:
            self.statements.append(f"{temp} := ({left} {operator} {right});")
        self.statements.append(
            'assert {:msg "' + ARITHMETIC_REQUIREMENT + self.alias + "|" + str(index)
            + '"} ' + bounded(temp, "i64") + ";"
        )
        return temp

    # -- write boundaries ---------------------------------------------------

    def snapshot_before(self, slots, view, instances):
        """Capture the write-boundary transition reads BEFORE one write.
        Returns the before map for the assertion phase."""
        before = {}
        for contract, roles in self.program.scope_pairs(slots, view, instances):
            for rule in contract["rules"]:
                if rule["boundary"] != "write" or rule["kind"] != "transition":
                    continue
                for path in sorted(term_paths(rule["predicate"])):
                    if not path.startswith("before."):
                        continue
                    segments = path.split(".", 2)
                    role, field = segments[1], segments[2]
                    slot = roles[role]
                    if (slot["prefix"], field) in before:
                        continue
                    temp = (f"snap_{self.alias}_{len(before)}_"
                            f"{slot['prefix']}_{flatten(field)}")
                    before[(slot["prefix"], field)] = temp
                    field_type = dict(slot["fields"])[field]
                    self.fresh_local(temp, scalar_type(field_type))
                    self.statements.append(
                        f"{temp} := {self.current_symbol(slot, field)};"
                    )
        return before

    def boundary_asserts(self, slots, view, instances, before=None,
                         construction=False):
        """The write-boundary assertions AFTER one write (call
        [`Emitter.snapshot_before`] before the write)."""
        before = before or {}
        for contract, roles in self.program.scope_pairs(slots, view, instances):
            for rule in contract["rules"]:
                if rule["boundary"] != "write":
                    continue
                if rule["kind"] == "transition" and construction:
                    # A fresh instance has no before-state; only its
                    # invariant is due over the construction write.
                    continue
                names = self.resolver(roles, before)
                if rule["kind"] == "invariant":
                    self.assertions += 1
                    tag = f"inv_{self.alias}_{self.assertions}"
                    message = (f"{INVARIANT_REQUIREMENT}{self.alias}|"
                               f"{contract['contract_hash']}|{rule['rule_hash']}|"
                               f"{rule['boundary']}")
                    self.statements.append(
                        'assert {:msg "' + message + '"}{:captureState "' + tag + '"} '
                        + predicate(rule["predicate"], names) + ";"
                    )
                elif rule["kind"] == "transition":
                    self.assertions += 1
                    tag = f"trans_{self.alias}_{self.assertions}"
                    message = (f"{TRANSITION_REQUIREMENT}{self.alias}|"
                               f"{contract['contract_hash']}|{rule['rule_hash']}|"
                               f"{rule['boundary']}")
                    self.statements.append(
                        'assert {:msg "' + message + '"}{:captureState "' + tag + '"} '
                        + predicate(rule["predicate"], names) + ";"
                    )

    def write_chain(self, place, slots, instances):
        """Snapshot and assert the whole owner chain of one write site: the
        write below may touch any view in the chain, so every enclosing
        obligation re-establishes over its own state (C06)."""
        views, _path, _struct, leaf = self.walk_place(place, slots)
        befores = [self.snapshot_before(slots, view, instances) for view in views]
        return views, befores, leaf

    def write_chain_asserts(self, views, slots, instances, befores):
        for view, before in zip(views, befores):
            self.boundary_asserts(slots, view, instances, before)

    # -- statements ---------------------------------------------------------

    def bind(self, name, expression, slots):
        kind, *parts = expression
        if kind == "region_admit":
            # C07: admission constructs the aggregate (the staged candidate
            # of an open scope, or the admitted handle of a factory) and
            # establishes validity over it at the construction.
            inner, *inner_parts = parts[0]
            if inner != "construct":
                raise UnsupportedState("region_admit stages a record literal")
            kind, parts = inner, inner_parts
        if kind in INT_TYPES or kind == "bool" or kind in {"var", "field", "un", "bin"}:
            value = self.value_expression(expression, slots)
            boogie_type = "bool" if kind == "bool" else "int"
            self.fresh_local(name, boogie_type)
            self.statements.append(f"{name} := {value};")
            slots[name] = {"form": "scalar", "symbol": name, "type": "i64"}
            return
        if kind == "construct":
            record, fields = parts
            values = self.construct_values(record, fields, slots)
            shape = self.program.shape_of(record)
            for field, field_type in shape:
                self.fresh_local(field_symbol(name, field), scalar_type(field_type))
                self.statements.append(f"{field_symbol(name, field)} := {values[field]};")
            slot = {"form": "record", "prefix": name, "struct": record,
                    "mode": "owned", "fields": shape}
            slots[name] = slot
            instances = self.instances(slots)
            self.boundary_asserts(slots, slot, instances, construction=True)
            self.component_construction_asserts(slots, slot, instances)
            return
        if kind == "place":
            views, _path, struct, leaf = self.walk_place(self.place_tuple(parts[0]), slots)
            if leaf is not None:
                raise UnsupportedState("a scalar member is not a record value")
            source = views[-1]
            for field, field_type in source["fields"]:
                self.fresh_local(field_symbol(name, field), scalar_type(field_type))
                self.statements.append(
                    f"{field_symbol(name, field)} := {self.current_symbol(source, field)};"
                )
            slot = {"form": "record", "prefix": name, "struct": struct,
                    "mode": "owned", "fields": source["fields"]}
            slots[name] = slot
            instances = self.instances(slots)
            self.boundary_asserts(slots, slot, instances, construction=True)
            self.component_construction_asserts(slots, slot, instances)
            return
        if kind == "call":
            self.bind_call(name, expression, slots)
            return
        raise UnsupportedState(f"unsupported binding expression {kind!r}")

    def construct_values(self, record, fields, slots):
        """The flat field values of one record literal: scalar initializers
        lower to Boogie expressions, embedded values (a component place, a
        nested literal, or a factory call) copy their whole tracked surface
        under the member path. Only depth-one component entries map direct
        members; deeper entries belong to nested chains and are reached
        through the embedded value's own surface (C08: parent trees register
        chains of length two and more)."""
        lowered = {}
        components = {entry["path"][0]: entry
                      for entry in self.program.components(record)
                      if len(entry["path"]) == 1}
        for field, value in fields:
            if field in components:
                path = components[field]["path"]
                for name, symbol in self.record_value(value, slots).items():
                    lowered[f"{'_'.join(path)}_{name}"] = symbol
            else:
                lowered[field] = self.value_expression(value, slots)
        missing = [field for field, _ in self.program.shape_of(record)
                   if field not in lowered]
        if missing:
            raise UnsupportedState(
                f"the record literal lacks values for {sorted(missing)}")
        return lowered

    def record_value(self, expression, slots):
        """Lower a record-valued expression to its flat field values."""
        kind, *parts = expression
        if kind == "place":
            views, _path, struct, leaf = self.walk_place(self.place_tuple(parts[0]), slots)
            if leaf is not None:
                raise UnsupportedState("owned record arguments move a whole record value")
            source = views[-1]
            return {field: self.current_symbol(source, field)
                    for field, _ in source["fields"]}
        if kind == "construct":
            record, fields = parts
            return self.construct_values(record, fields, slots)
        if kind == "call":
            function = self.program.by_hash.get(expression[1])
            if function is None:
                raise UnsupportedState("the callee is outside the state program")
            record = function["result"].get("record")
            if record is None:
                raise UnsupportedState("the callee result is not a record value")
            outs = self.emit_call(expression, slots, destination=None)
            return {field: outs[field_symbol("res", field)]
                    for field, _ in self.program.shape_of(record)}
        raise UnsupportedState(f"unsupported record value {kind!r}")

    def component_construction_asserts(self, slots, slot, instances):
        """Construction establishes validity: every contracted component of
        a freshly constructed value carries its invariant at the
        construction (C06; the owner's own exit-boundary rules are due at
        the observable exit, and write-boundary rules fired above)."""
        for entry in self.program.components(slot["struct"]):
            view = self.component_view(slot, entry["path"], entry["struct"])
            for contract, roles in self.program.scope_pairs(slots, view, instances):
                for rule in contract["rules"]:
                    if rule["kind"] != "invariant":
                        continue
                    self.assertions += 1
                    tag = f"inv_{self.alias}_{self.assertions}"
                    message = (f"{INVARIANT_REQUIREMENT}{self.alias}|"
                               f"{contract['contract_hash']}|{rule['rule_hash']}|"
                               f"{rule['boundary']}")
                    names = self.resolver(roles, {})
                    self.statements.append(
                        'assert {:msg "' + message + '"}{:captureState "' + tag + '"} '
                        + predicate(rule["predicate"], names) + ";"
                    )

    def scalar_assign(self, place, expression, slots):
        root = place[0]
        slot = slots.get(root)
        if slot is None:
            raise UnsupportedState(f"unbound place root {root!r}")
        value = self.value_expression(expression, slots)
        if slot["form"] == "scalar":
            if len(place) != 1:
                raise UnsupportedState("projection through a scalar slot")
            self.statements.append(f"{slot['symbol']} := {value};")
            return
        instances = self.instances(slots)
        views, befores, leaf = self.write_chain(place, slots, instances)
        if leaf is None:
            raise UnsupportedState("a whole-component write targets a record place")
        target = views[-1]
        self.statements.append(
            f"{self.current_symbol(target, leaf)} := {value};")
        self.write_chain_asserts(views, slots, instances, befores)

    def record_assign(self, place, expression, slots):
        instances = self.instances(slots)
        views, _path, struct, leaf = self.walk_place(self.place_tuple(place), slots)
        if leaf is not None or views[-1]["form"] != "record":
            raise UnsupportedState("whole-record writes target a record place")
        target = views[-1]
        kind, *parts = expression
        befores = [self.snapshot_before(slots, view, instances) for view in views]
        if kind == "place":
            source_views, _source_path, source_struct, source_leaf = \
                self.walk_place(self.place_tuple(parts[0]), slots)
            if source_leaf is not None or source_struct != struct:
                raise UnsupportedState("the assigned value has another structure revision")
            source = source_views[-1]
            for field, _ in target["fields"]:
                self.statements.append(
                    f"{self.current_symbol(target, field)} := "
                    f"{self.current_symbol(source, field)};"
                )
        elif kind == "construct":
            record_literal, fields = parts
            if record_literal != struct:
                raise UnsupportedState("the assigned value has another structure revision")
            lowered = self.construct_values(record_literal, fields, slots)
            for field, _ in target["fields"]:
                self.statements.append(
                    f"{self.current_symbol(target, field)} := {lowered[field]};"
                )
        else:
            raise UnsupportedState("whole-record writes copy a record value")
        for view, before in zip(views, befores):
            self.boundary_asserts(slots, view, instances, before)

    def return_statement(self, expression, slots):
        result = self.function["result"]
        kind, *parts = expression
        if kind == "region_admit":
            # C07: a tail admission returns the admitted handle; the
            # construction establishes validity as usual.
            inner, *inner_parts = parts[0]
            if inner != "construct":
                raise UnsupportedState("region_admit stages a record literal")
            kind, parts = inner, inner_parts
        if "record" in result:
            lowered = None
            if kind == "construct":
                record, init = parts
                if record != result["record"]:
                    raise UnsupportedState("the result has another structure revision")
                lowered = self.construct_values(record, init, slots)
            elif kind == "place":
                views, _path, struct, leaf = self.walk_place(self.place_tuple(parts[0]), slots)
                if leaf is not None or struct != result["record"]:
                    raise UnsupportedState("the result has another structure revision")
                source = views[-1]
                lowered = {field: self.current_symbol(source, field)
                           for field, _ in source["fields"]}
            elif kind == "call":
                lowered = self.call_expressions(parts[0], slots, result["record"])
            else:
                raise UnsupportedState("unsupported result expression")
            for field, _ in self.program.shape_of(result["record"]):
                self.statements.append(
                    f"{field_symbol('res', field)} := {lowered[field]};"
                )
        elif kind in INT_TYPES or kind == "bool" or kind in {"var", "field", "un", "bin"}:
            self.statements.append(
                f"result_value := {self.value_expression(expression, slots)};"
            )
        elif kind == "call":
            # The whole call expression travels to emit_call: its callee,
            # required contract, arguments, and any C10 slot attributes.
            self.emit_call(expression, slots, destination="result_value")
        else:
            raise UnsupportedState(f"unsupported result expression {kind!r}")
        # Capture the exit state so a failed postcondition replays with the
        # concrete observable symbols.
        self.exit_captures += 1
        self.statements.append(
            f'assume {{:captureState "exit_{self.alias}_{self.exit_captures}"}} true;'
        )
        self.statements.append("return;")

    # -- calls --------------------------------------------------------------

    def bind_call(self, name, expression, slots):
        callee = expression[1]
        function = self.program.by_hash.get(callee)
        if function is None:
            raise UnsupportedState("the callee is outside the state program")
        result = function["result"]
        if "record" in result:
            outs = self.emit_call(expression, slots, destination=None)
            shape = self.program.shape_of(result["record"])
            for field, field_type in shape:
                self.fresh_local(field_symbol(name, field), scalar_type(field_type))
                self.statements.append(
                    f"{field_symbol(name, field)} := {outs[field_symbol('res', field)]};"
                )
            slots[name] = {"form": "record", "prefix": name,
                           "struct": result["record"], "mode": "owned", "fields": shape}
        elif result.get("kind") not in (None, "never"):
            self.fresh_local(name, scalar_type(result["kind"]))
            self.emit_call(expression, slots, destination=name)
            slots[name] = {"form": "scalar", "symbol": name, "type": result["kind"]}
        else:
            raise UnsupportedState("the callee has no value to bind")

    def call_expressions(self, expression, slots, record=None):
        """Evaluate a call whose value is consumed as a whole; returns the
        value expressions per result field (or the scalar value)."""
        callee = expression[1]
        function = self.program.by_hash.get(callee)
        if function is None:
            raise UnsupportedState("the callee is outside the state program")
        result = function["result"]
        outs = self.emit_call(expression, slots, destination=None)
        if record is not None:
            return {field: outs[field_symbol("res", field)]
                    for field, _ in self.program.shape_of(record)}
        return {"value": outs["result_value"]}

    def emit_call(self, expression, slots, destination):
        """Emit one modular call: the exposure asserts of every instance
        argument (C06), the precondition assert, the required_ call, and the
        write-back into mutated exclusive receivers. ``destination``
        receives the scalar result symbol."""
        callee, _, args = expression[1], expression[2], expression[3]
        function = self.program.by_hash[callee]
        callee_alias = self.program.aliases[callee]
        provided = function.get("provided")
        params = function["params"]
        if len(params) != len(args):
            raise UnsupportedState("the call arity disagrees with the callee")
        bindings = []
        mutated = []
        exposed = []
        for param, arg in zip(params, args):
            kind = param["type"]
            if "kind" in kind:
                if arg[0] != "arg_expr":
                    raise UnsupportedState("the parameter expects a scalar value")
                bindings.append(self.value_expression(arg[1], slots))
                continue
            record, mode = kind["record"], kind.get("mode", "owned")
            if arg[0] == "arg_borrow":
                place, spelled = arg[1], arg[2]
                views, _path, _struct, leaf = self.walk_place(self.place_tuple(place), slots)
                if leaf is not None:
                    raise UnsupportedState(
                        "a borrowed record argument passes a whole record place")
                view = views[-1]
                # Any borrow hands the instance to the callee for the call:
                # shared and exclusive reads observe it, owning consumes it.
                if mode == "exclusive":
                    mutated.append((param, view))
                exposed.append((param, view, views))
                bindings.extend(
                    self.current_symbol(view, field) for field, _ in view["fields"]
                )
                continue
            if arg[0] == "arg_value":
                sub_kind = arg[1][0]
                if sub_kind == "place":
                    views, _path, _struct, leaf = \
                        self.walk_place(self.place_tuple(arg[1][1]), slots)
                    if leaf is not None:
                        raise UnsupportedState(
                            "owned record arguments move a whole record value")
                    view = views[-1]
                    exposed.append((param, view, views))
                    bindings.extend(
                        self.current_symbol(view, field)
                        for field, _ in view["fields"]
                    )
                elif sub_kind == "construct":
                    record_literal, fields = arg[1][1], arg[1][2]
                    lowered = self.construct_values(record_literal, fields, slots)
                    for field, _ in self.program.shape_of(record_literal):
                        bindings.append(lowered[field])
                else:
                    raise UnsupportedState("owned record arguments move a record value")
                continue
            raise UnsupportedState(f"unsupported argument form {arg[0]!r}")
        # C06 exposure: the caller must establish every invariant the callee
        # can observe over the handed instance before the call, unless its
        # exact footprint is disjoint from the rule's affected paths.
        instances = self.instances(slots)
        for param, view, chain in exposed:
            self.exposure_asserts(view, function, param["source"], slots, instances,
                                  chain)
        # The caller must meet the callee's declared precondition, and a
        # C10 dynamic slot call carries the slot public contract's requires
        # clause on top (the provider's provided precondition is weaker by
        # the C09 refinement and follows from it). The rules name the
        # callee's scalar parameter source spellings, resolved against the
        # caller-side argument expressions; a rule over a record operand
        # stays unmapped and fails name resolution loudly (fail-closed).
        def scalar_bindings():
            mapping = {}
            for param, arg in zip(params, args):
                if "kind" in param["type"] and arg[0] == "arg_expr":
                    mapping[param.get("source")] = \
                        self.value_expression(arg[1], slots)
            return mapping

        if provided:
            name_map = scalar_bindings()
            for rule in provided["requires"]:
                self.statements.append(
                    f'assert {{:msg "{CALLEE_REQUIREMENT}{callee_alias}"}} '
                    f"{predicate(rule, lambda path: name_map.get(path, path))};"
                )
        attrs = expression[4] if len(expression) > 4 else None
        if attrs and "slot_requires" in attrs:
            name_map = scalar_bindings()
            for rule in attrs["slot_requires"]:
                self.statements.append(
                    f'assert {{:msg "{SLOT_REQUIREMENT}{callee_alias}"}} '
                    f"{predicate(rule, lambda path: name_map.get(path, path))};"
                )
        # The callee's out symbols, in declaration order. The temporaries
        # carry a call-site index, so two calls to one callee in one body
        # do not collide.
        self.call_index += 1
        call_site = self.call_index
        out_symbols = []
        for param in params:
            kind = param["type"]
            # The writable receivers mirror build_slots: an exclusive
            # receiver, and an owned parameter whose value a C10 owning
            # handle mutated through the call.
            if "record" in kind and (
                kind.get("mode") == "exclusive"
                or (kind.get("mode") == "owned" and param.get("param"))
            ):
                for field, field_type in self.program.shape_of(kind["record"]):
                    out_symbols.append((out_symbol(param["name"], field), field_type))
        result = function["result"]
        received = {}
        for index, (symbol, field_type) in enumerate(out_symbols):
            temp = f"t{call_site}_{index}_{callee_alias}"
            self.fresh_local(temp, scalar_type(field_type))
            received[symbol] = temp
        scalar_out = None
        if "record" in result:
            for field, _ in self.program.shape_of(result["record"]):
                temp = f"t{call_site}_{len(received)}_{callee_alias}"
                self.fresh_local(temp, "int")
                received[field_symbol("res", field)] = temp
        elif result.get("kind") not in (None, "never"):
            temp = f"t{call_site}_{len(received)}_{callee_alias}"
            self.fresh_local(temp, "int")
            received["result_value"] = temp
            scalar_out = temp
        targets = [received[symbol] for symbol, _ in out_symbols]
        if scalar_out is not None:
            targets.append(scalar_out)
        self.statements.append(
            f"call {', '.join(targets)}"
            + f" := required_{callee_alias}({', '.join(bindings)});"
        )
        for param, slot in mutated:
            for field, _ in slot["fields"]:
                self.statements.append(
                    f"{self.current_symbol(slot, field)} := "
                    f"{received[out_symbol(param['name'], field)]};"
                )
        if destination is not None and scalar_out is not None:
            self.statements.append(f"{destination} := {scalar_out};")
        return received

    def exposure_asserts(self, view, callee, param_source, slots, instances,
                         chain=None):
        """The observation boundary of one exposure (C06): the invariant
        rules whose affected paths the callee's exact footprint can observe
        over the exposed instance must hold before the call. A callee that
        never reads or writes the exposed parameter is a proven disjoint
        effect and runs during private staging; a whole-instance write in
        the footprint observes every affected path. This assert also
        establishes the callee's entry premises over the handed state, which
        its body procedure assumes.

        C08: an exposed component view (an explicit parent or component
        borrow) also binds the enclosing contracts of the owner chain above
        it — a rule of an ancestor whose affected paths lie under the
        exposed subpath stays subject to the observation, so a mutation
        through the borrowed subobject cannot break an enclosing invariant
        unobserved."""
        observable = set()
        for path in callee.get("reads") or []:
            source = path if isinstance(path, str) else path.get("path", "")
            if source.startswith(param_source + "."):
                observable.add(tuple(source[len(param_source) + 1:].split(".")))
        for entry in callee.get("writes") or []:
            source = entry["path"] if isinstance(entry, dict) else str(entry)
            if source == param_source:
                observable.add(())
            elif source.startswith(param_source + "."):
                observable.add(tuple(source[len(param_source) + 1:].split(".")))
        if not observable:
            return
        exposed_path = tuple(view.get("path", ()))
        asserted = set()
        # Every owner-chain level whose subtree covers the exposure: the
        # exposed view itself first, then each enclosing view below the root.
        levels = [view] + list((chain or [view])[:-1][::-1])
        for level in levels:
            for contract, roles in self.program.scope_pairs(slots, level, instances):
                for rule in contract["rules"]:
                    if rule["kind"] != "invariant":
                        continue
                    marker = (contract["contract_hash"], rule["rule_hash"])
                    if marker in asserted:
                        continue
                    affected = []
                    for state_path in sorted(term_paths(rule["predicate"])):
                        segments = state_path.split(".")
                        role = segments[1] if segments[0] in ("before", "after") \
                            else segments[0]
                        bound = roles.get(role)
                        if bound is None:
                            continue
                        field = ".".join(segments[2:] if segments[0] in ("before", "after")
                                         else segments[1:])
                        # C07: a domain role binds a member place under the
                        # exposed region instance; the affected path is
                        # view-relative (the member prefix composed with the
                        # field), so a callee reading through the member
                        # observes the rule. A role bound to the view itself
                        # keeps the bare field path. C08: a rule bound above
                        # the exposure joins when its affected path lies
                        # under the exposed subpath.
                        if bound["prefix"] != view["prefix"]:
                            continue
                        rule_path = tuple(bound.get("path", ())) \
                            + tuple(field.split("."))
                        if rule_path[:len(exposed_path)] != exposed_path:
                            continue
                        affected.append(rule_path[len(exposed_path):])
                    if not affected:
                        continue
                    if not any(candidate == () or affected_entry[:len(candidate)] == candidate
                               or candidate[:len(affected_entry)] == affected_entry
                               for affected_entry in affected
                               for candidate in observable):
                        continue
                    asserted.add(marker)
                    self.assertions += 1
                    tag = f"exp_{self.alias}_{self.assertions}"
                    message = (f"{EXPOSURE_REQUIREMENT}{self.alias}|"
                               f"{contract['contract_hash']}|{rule['rule_hash']}|"
                               "observation")
                    names = self.resolver(roles, {})
                    # The capture state rides an assume BEFORE the assert: a
                    # counterexample trace reaches the assume on its way to
                    # the failing assertion, so the replay reads the observed
                    # state.
                    self.statements.append(
                        f'assume {{:captureState "{tag}"}} true;')
                    self.statements.append(
                        'assert {:msg "' + message + '"} '
                        + predicate(rule["predicate"], names) + ";"
                    )


def build_obligations(program, due_functions=None, due_contracts=None):
    """Return the Boogie source and the expected check list.

    ``due_functions`` (a set of implementation hashes) restricts which
    callables emit a ``body_`` procedure: cached callables contribute only
    their ``required_`` spec, which callers still verify against. None (the
    default) emits every body, preserving the full-batch behavior.
    ``due_contracts`` restricts the compatibility probes the same way; the
    caller-facing specs of skipped contracts are unaffected.
    """
    batch = Program(program)
    declarations = [SUPPORT]
    checks = []
    for impl in sorted(batch.by_hash):
        function = batch.by_hash[impl]
        emitter = Emitter(batch, function)
        if due_functions is None or impl in due_functions:
            declarations.append(emitter.body())
            checks.append({
                "function": emitter.alias,
                "impl_hash": impl,
                "body_procedure": f"body_{emitter.alias}",
            })
        declarations.append(emitter.required())
    probe_index = 0
    for contract in batch.contracts:
        if contract["compatibility"] == "disabled":
            # The explicitly disabled alternative: no compatibility
            # analysis at all; the individual rules remain due.
            continue
        invariants = [rule for rule in contract["rules"] if rule["kind"] == "invariant"]
        if not invariants:
            continue
        if due_contracts is not None and contract["contract_hash"] not in due_contracts:
            continue
        name = f"compat_{probe_index}"
        probe_index += 1
        variables = []
        for role in contract["roles"]:
            for field in batch.probe_fields(role):
                variables.append(
                    (f"{role['name']}_{flatten(field['name'])}",
                     scalar_type(field["type"]))
                )
        conjunction = " && ".join(
            "(" + predicate(rule["predicate"],
                            lambda path: path.replace(".", "_")) + ")"
            for rule in invariants
        )
        declarations.append("\n".join([
            f"procedure {name}() {{",
            *(f"  var {symbol}: {kind};" for symbol, kind in variables),
            '  assume (' + conjunction + ");",
            '  assert {:msg "' + CONTRADICTION_REQUIREMENT + contract["contract_hash"]
            + '"}{:captureState "' + name + '_state"} false;',
            "}",
        ]))
        checks.append({
            "compatibility": contract["contract_hash"],
            "mode": contract["compatibility"],
            "probe": name,
        })
    return "\n\n".join(declarations) + "\n", checks


_PROCEDURE_OUTPUT = re.compile(
    r"(?ms)^Verifying (\w+) \.\.\.\n(.*?)(?=^Verifying |\Z)"
)
_MODEL = re.compile(r"(?ms)^\*\*\* MODEL\n(.*?)^\*\*\* END_MODEL\n?")
_DISPOSITION = re.compile(r"(?m)^  \[[^\n]*\]  (\w+)$")


def _state(section, name):
    start = f"*** STATE {name}\n"
    body = section.partition(start)[2]
    if not body:
        return {}
    state, end, _ = body.partition("*** END_STATE\n")
    if not end:
        raise ValueError(f"incomplete model state {name}")
    assignments = {}
    for line in state.splitlines():
        binding = re.fullmatch(r"  ([a-zA-Z0-9_]+) ->[ \t]*(.*)", line)
        if not binding or binding[1] in assignments:
            raise ValueError(f"invalid model state {name}")
        assignments[binding[1]] = binding[2].strip()
    return assignments


def _scalar(state, name, completed):
    value = state.get(name)
    if value == "" or value is None:
        completed.append(name)
        return 0
    negative = re.fullmatch(r"\(- ([0-9]+)\)", value)
    if negative or re.fullmatch(r"-?[0-9]+", value):
        return -int(negative[1]) if negative else int(value)
    if value == "true":
        return True
    if value == "false":
        return False
    raise ValueError(f"invalid model value for {name}")


def _evaluate(term, names):
    """Evaluate a Contract-IR term over concrete model values (the same
    semantics as the scalar contract profile)."""
    op = term["op"]
    if op == "literal":
        if term["type"] == "Bool":
            return bool(term["value"])
        return int(term["value"])
    if op == "variable":
        return names[term["name"]]
    args = [_evaluate(arg, names) for arg in term["args"]]
    if op == "not":
        return not args[0]
    if op == "negate":
        return -args[0]
    if op == "and":
        return all(args)
    if op == "or":
        return any(args)
    if op == "quotient":
        numerator, denominator = args
        if denominator == 0:
            return 0
        magnitude = abs(numerator) // abs(denominator)
        return -magnitude if (numerator < 0) != (denominator < 0) else magnitude
    operators = {
        "+": lambda a, b: a + b, "-": lambda a, b: a - b, "*": lambda a, b: a * b,
        "==": lambda a, b: a == b, "!=": lambda a, b: a != b,
        "<": lambda a, b: a < b, "<=": lambda a, b: a <= b,
        ">": lambda a, b: a > b, ">=": lambda a, b: a >= b,
    }
    if op in operators:
        return operators[op](args[0], args[1])
    raise ContractError(f"unsupported term operator {op!r}")


def _parse_assertion(messages, requirement):
    """The alias|contract|rule|boundary payload of the first matching
    assertion message."""
    for line in messages:
        if line.startswith(requirement):
            alias, contract, rule, boundary = line[len(requirement):].split("|")
            return {
                "function": alias, "contract_hash": contract,
                "rule_hash": rule, "boundary": boundary,
            }
    return None


def _last_capture(model):
    """The last named capture state of one model; the exit captures appear
    as model states after ``<initial>``."""
    states = re.findall(r"\*\*\* STATE ([^\n]+)\n", model[1])
    named = [name for name in states if name != "<initial>"]
    return named[-1] if named else None


def _resolve_state_term(term, program, function, contract, entry_state,
                        captured, completed):
    """Evaluate a rule term over the model: entry symbols from the initial
    state, current symbols from the captured assertion state."""
    bindings = _role_bindings(program, function, contract)
    values = {}

    def resolve(path):
        segments = path.split(".")
        view = None
        if segments[0] in ("before", "after"):
            view = segments.pop(0)
        role = segments[0]
        field = ".".join(segments[1:])
        prefix, suffix, cpath = bindings[role]
        current = view_symbol(prefix, cpath, field) + suffix
        plain = view_symbol(prefix, cpath, field)
        if view == "before":
            return _scalar(entry_state, plain, completed)
        if current in captured:
            return _scalar(captured, current, completed)
        return _scalar(entry_state, current, completed)

    def walk(node):
        if node["op"] == "variable":
            values[node["name"]] = resolve(node["name"])
        for arg in node.get("args", ()):
            walk(arg)

    walk(term)
    return _evaluate(term, values)


def _role_bindings(program, function, contract):
    """Role name to the binding it resolves to in one function: a tuple of
    the instance prefix, the current-state suffix (exclusive receivers carry
    their current values in the ``_o`` out symbols), and the component path
    from the instance to the role's embedded value (empty for a whole
    instance). A role may bind a component view of a record parameter or the
    result (C06): the flat symbols are the owning instance's flattened
    component fields. A C07 domain role with a ``member`` pin binds the
    same-named member of an admitted region instance, which resolves two
    same-revision roles (source and destination) to their distinct places."""
    bindings = {}
    for role in contract["roles"]:
        member = role.get("member")
        struct = role.get("struct")
        if member:
            for param in function["params"]:
                if "record" not in param["type"]:
                    continue
                region = program.region_of(param["type"]["record"])
                if region is None or region.get("contract") != contract["contract_hash"]:
                    continue
                suffix = "_o" if param["type"].get("mode") == "exclusive" else ""
                bindings[role["name"]] = (param["name"], suffix, (member,))
                break
            else:
                if "record" in function.get("result", {}) \
                        and program.region_of(function["result"]["record"]) is not None \
                        and program.region_of(function["result"]["record"]).get("contract") \
                        == contract["contract_hash"]:
                    bindings[role["name"]] = ("res", "", (member,))
                    continue
            if role["name"] not in bindings:
                # Fail-closed: the region instance is not in this callable's
                # surface; the witness names the diagnostic instead of
                # binding a wrong place.
                bindings[role["name"]] = ("unbound", "", (member,))
            continue
        for param in function["params"]:
            if "record" in param["type"] and param["type"]["record"] == struct:
                suffix = "_o" if param["type"].get("mode") == "exclusive" else ""
                bindings[role["name"]] = (param["name"], suffix, ())
                break
        else:
            if "record" in function.get("result", {}) \
                    and function["result"]["record"] == struct:
                bindings[role["name"]] = ("res", "", ())
                continue
            bound = None
            for param in function["params"]:
                if "record" not in param["type"]:
                    continue
                path = _component_path(program, param["type"]["record"], struct)
                if path is not None:
                    suffix = "_o" if param["type"].get("mode") == "exclusive" else ""
                    bound = (param["name"], suffix, tuple(path))
                    break
            if bound is None and "record" in function.get("result", {}):
                path = _component_path(program, function["result"]["record"], struct)
                if path is not None:
                    bound = ("res", "", tuple(path))
            if bound is not None:
                bindings[role["name"]] = bound
    return bindings


def _component_path(program, holder, struct):
    """One member path from ``holder`` to an embedded ``struct`` value, or
    None when the holder embeds none."""
    for entry in program.components(holder):
        if entry["struct"] == struct:
            return list(entry["path"])
    return None


def _publication_prefixes(program, function):
    """The (region, candidate) symbol prefixes of one callable's managed
    publication: the locked region's prefix comes from the parameter that
    carries the region revision, the candidate's from the last
    ``region_publish`` statement in the body. (None, None) when the body
    publishes nothing."""
    candidate_root = None
    region_root = None

    def scan(statements):
        nonlocal candidate_root, region_root
        for statement in statements:
            if not isinstance(statement, list):
                continue
            if statement[:1] == ["region_publish"]:
                region_place, candidate_place = statement[1], statement[2]
                region_root = region_place[0]
                candidate_root = candidate_place[0]
                continue
            for part in statement[1:]:
                if isinstance(part, list) and part and isinstance(part[0], list):
                    # A branch body: a list of statements.
                    scan(part)

    scan(function.get("body", ()))
    if candidate_root is None or region_root is None:
        return None, None
    region_prefix = None
    for param in function["params"]:
        if param["name"] == region_root:
            region_prefix = param["name"]
            break
        if param.get("source") == region_root:
            region_prefix = param["name"]
            break
    if region_prefix is None:
        region_prefix = region_root
    return region_prefix, candidate_root


def _resolve_publication_term(term, program, function, contract, entry_state,
                              captured, completed):
    """Evaluate a ``transaction_commit`` rule over the publication model:
    ``before`` reads the published entry state through the region's member
    symbols; the invariant reads and ``after`` read the staged candidate's
    member symbols at the captured assertion state."""
    region_prefix, candidate_prefix = _publication_prefixes(program, function)
    if region_prefix is None:
        raise ValueError("the witness names a publication the body does not spell")
    members = {
        role["name"]: role.get("member")
        for role in contract["roles"]
        if role.get("member")
    }

    def resolve(path):
        segments = path.split(".")
        view = None
        if segments[0] in ("before", "after"):
            view = segments.pop(0)
        role, field = segments[0], ".".join(segments[1:])
        member = members.get(role)
        if member is None:
            raise ValueError(f"the role {role!r} has no region member pin")
        if view == "before":
            return _scalar(entry_state,
                           view_symbol(region_prefix, (member,), field), completed)
        return _scalar(captured,
                       view_symbol(candidate_prefix, (member,), field), completed)

    values = {}

    def walk(node):
        if node["op"] == "variable":
            values[node["name"]] = resolve(node["name"])
        for arg in node.get("args", ()):
            walk(arg)

    walk(term)
    return _evaluate(term, values)


def _instance_symbol(prefix, suffix, field):
    """The flat Boogie symbol of one canonical field path."""
    return f"{prefix}_{flatten(field)}{suffix}"


def _record_witness(section, model, entry_state, assertion, program, kind):
    """Replay one counterexample: the model inputs must satisfy the entry
    premises (the proof carried them as assumptions), and the asserted rule
    must fail over the captured state."""
    completed = []
    witness = {"kind": kind, "status": "unconfirmed", **assertion}
    try:
        function = next(
            row for row in program.functions
            if program.aliases[row["impl_hash"]] == assertion["function"]
        )
        contract = next(
            row for row in program.contracts
            if row["contract_hash"] == assertion["contract_hash"]
        )
        rule = next(
            row for row in contract["rules"]
            if row["rule_hash"] == assertion["rule_hash"]
        )
        bindings = _role_bindings(program, function, contract)
        if len(bindings) < len([r for r in contract["roles"] if r.get("struct")]):
            raise ValueError("the counterexample binds no instance for a role")
        witness["arguments"] = {
            param["source"]: _scalar(entry_state, param["name"], completed)
            for param in function["params"] if "kind" in param["type"]
        }
        witness["paths"] = sorted(term_paths(rule["predicate"]))
        captured = _state(section, _last_capture(model)) or _state(model[1], "<initial>")
        if rule.get("boundary") == "transaction_commit":
            holds = _resolve_publication_term(
                rule["predicate"], program, function, contract,
                entry_state, captured, completed,
            )
        else:
            holds = _resolve_state_term(
                rule["predicate"], program, function, contract,
                entry_state, captured, completed,
            )
        witness["holds"] = bool(holds)
        if holds is False:
            witness["status"] = "confirmed-contract"
            if kind == "transition":
                witness["before"] = {}
                witness["after"] = {}
                publication = rule.get("boundary") == "transaction_commit"
                region_prefix, candidate_prefix = _publication_prefixes(program, function)
                for name in sorted(term_paths(rule["predicate"])):
                    segments = name.split(".")
                    if segments[0] not in ("before", "after"):
                        continue
                    role = segments[1]
                    field = ".".join(segments[2:])
                    if publication:
                        member = next(
                            (entry.get("member")
                             for entry in contract["roles"]
                             if entry["name"] == role and entry.get("member")),
                            None,
                        )
                        if member is None or candidate_prefix is None:
                            continue
                        before_symbol = view_symbol(region_prefix, (member,), field)
                        after_symbol = view_symbol(candidate_prefix, (member,), field)
                        witness["before"][f"{role}.{field}"] = _scalar(
                            captured if before_symbol in captured else entry_state,
                            before_symbol, completed,
                        )
                        witness["after"][f"{role}.{field}"] = _scalar(
                            captured if after_symbol in captured else entry_state,
                            after_symbol, completed,
                        )
                        continue
                    bindings = _role_bindings(program, function, contract)
                    prefix, suffix, cpath = bindings.get(role, ("res", "", ()))
                    current = view_symbol(prefix, cpath, field) + suffix
                    plain = view_symbol(prefix, cpath, field)
                    if segments[0] == "before":
                        witness["before"][f"{role}.{field}"] = _scalar(
                            captured if plain in captured else entry_state,
                            plain, completed,
                        )
                    else:
                        witness["after"][f"{role}.{field}"] = _scalar(
                            captured if current in captured else entry_state,
                            current, completed,
                        )
        else:
            witness["diagnostic"] = "the model does not violate the asserted rule"
    except (ValueError, KeyError, StopIteration, ContractError) as error:
        witness["diagnostic"] = str(error)
    if completed:
        witness["completed_model_symbols"] = sorted(set(completed))
    return witness


def _parse_arithmetic(messages, requirement, program):
    """An arithmetic-bounds or zero-divisor failure names only the callable;
    the witness carries the model arguments once the entry premises hold."""
    for line in messages:
        if line.startswith(requirement):
            alias, _ = line[len(requirement):].split("|", 1)
            return {"function": alias}
    return None


def _confirm_premises(assertion, program, entry_state, completed):
    """Confirm an arithmetic witness: the model arguments must satisfy the
    entry premises (assumed at procedure entry)."""
    witness = {"kind": "arithmetic", "status": "unconfirmed", **assertion}
    try:
        function = next(
            row for row in program.functions
            if program.aliases[row["impl_hash"]] == assertion["function"]
        )
        arguments = {}
        for param in function["params"]:
            if "kind" in param["type"]:
                arguments[param["source"]] = _scalar(entry_state, param["name"], completed)
                continue
            for field, _ in program.shape_of(param["type"]["record"]):
                arguments[f"{param['source']}.{field}"] = _scalar(
                    entry_state, field_symbol(param["name"], field), completed
                )
        witness["arguments"] = dict(arguments)
        # The entry premises: provided requires over the scalar parameters,
        # and the invariant rules of every record parameter's contracts.
        holds = True
        provided = function.get("provided")
        if provided:
            for rule in provided["requires"]:
                holds = holds and _evaluate(rule, arguments)
        for param in function["params"]:
            if "kind" in param["type"]:
                continue
            names = {
                key: value for key, value in arguments.items()
                if key.startswith(param["source"] + ".")
            }
            for contract in program.contracts_of(param["type"]["record"]):
                if contract["kind"] != "structure":
                    continue
                for rule in contract["rules"]:
                    if rule["kind"] != "invariant":
                        continue
                    holds = holds and _evaluate(rule["predicate"], names)
        if holds:
            witness["status"] = "confirmed-contract"
        else:
            witness["diagnostic"] = "the model arguments violate the entry premises"
    except (ValueError, KeyError, StopIteration, ContractError) as error:
        witness["diagnostic"] = str(error)
    return witness


def _replay_contradiction(section, model, program, contract_hash):
    """Confirm the compatibility model satisfies the invariant conjunction."""
    completed = []
    try:
        contract = next(
            row for row in program.contracts
            if row["contract_hash"] == contract_hash
        )
        state = _state(section, _last_capture(model)) or _state(model[1], "<initial>")
        names = {}
        for role in contract["roles"]:
            for field in program.probe_fields(role):
                names[f"{role['name']}.{field['name']}"] = _scalar(
                    state, f"{role['name']}_{flatten(field['name'])}", completed
                )
        conjunction = all(
            _evaluate(rule["predicate"], names)
            for rule in contract["rules"]
            if rule["kind"] == "invariant"
        )
        return {
            "status": "compatible" if conjunction else "unconfirmed",
            "model": {key: names[key] for key in sorted(names)},
        }
    except (ValueError, KeyError, StopIteration, ContractError) as error:
        return {"status": "unconfirmed", "diagnostic": str(error)}


def _record_dispositions(output, checks, program):
    sections = dict(_PROCEDURE_OUTPUT.findall(output))
    for check in checks:
        if "compatibility" in check:
            section = sections.get(check["probe"], "")
            disposition = _DISPOSITION.search(section)
            if disposition is None:
                check.update(status="unreported")
                continue
            if disposition[1] == "verified":
                # The negation is provable: a proven contradiction.
                check.update(status="contradiction")
                continue
            if disposition[1] != "error":
                check.update(status="unknown")
                continue
            models = list(_MODEL.finditer(section))
            if not models:
                check.update(status="unknown",
                             diagnostic="Boogie did not report a complete model")
                continue
            check.update(_replay_contradiction(
                section, models[0], program, check["compatibility"]
            ))
            continue
        section = sections.get(check["body_procedure"], "")
        disposition = _DISPOSITION.search(section)
        # One procedure may fail several assertions at once; Boogie
        # spells the plural disposition then.
        check["body"] = disposition[1] if disposition else "unreported"
        witnesses = []
        if check["body"] in ("error", "errors"):
            previous = 0
            for model in _MODEL.finditer(section):
                messages = section[previous:model.start()].splitlines()
                assertion = _parse_assertion(messages, INVARIANT_REQUIREMENT)
                kind = "invariant"
                if assertion is None:
                    assertion = _parse_assertion(messages, TRANSITION_REQUIREMENT)
                    kind = "transition"
                if assertion is None:
                    assertion = _parse_assertion(messages, EXPOSURE_REQUIREMENT)
                    if assertion is not None:
                        kind = "invariant"
                        assertion["boundary"] = "observation"
                if assertion is None:
                    assertion = _parse_arithmetic(messages, ARITHMETIC_REQUIREMENT, program)
                    kind = "arithmetic"
                if assertion is not None:
                    entry = _state(model[1], "<initial>")
                    if kind == "arithmetic":
                        witnesses.append(_confirm_premises(
                            assertion, program, entry, completed := []
                        ))
                    else:
                        witnesses.append(_record_witness(
                            section, model, entry, assertion, program, kind
                        ))
                previous = model.end()
        check["witnesses"] = witnesses or (
            [{"status": "unconfirmed",
              "diagnostic": "Boogie did not report a complete model"}]
            if check["body"] == "error" else []
        )


def verify(program, *, boogie="boogie", z3=None, timeout=30,
           due_functions=None, due_contracts=None):
    """Verify the state program snapshot under the Boogie + Z3 policy.

    ``due_functions`` and ``due_contracts`` select the subset of obligations
    the run cache could not serve; see [`build_obligations`]."""
    if os.environ.get("LLMLANG_DEBUG_PROGRAM"):
        Path(os.environ["LLMLANG_DEBUG_PROGRAM"]).write_text(
            json.dumps(program, indent=1), encoding="utf-8")
    try:
        source, checks = build_obligations(
            program, due_functions=due_functions, due_contracts=due_contracts,
        )
    except (UnsupportedState, ContractError, ValueError, KeyError) as exc:
        return {"status": "UNSUPPORTED", "diagnostic": str(exc), "checks": []}
    batch = Program(program)
    boogie_path = shutil.which(boogie)
    z3_path = shutil.which(z3 or "z3")
    report = {
        # The admitted regions (C07): the domain contract each aggregate
        # admits, so failure resolution can name the region structure.
        "region_contracts": {
            entry["contract"]: revision
            for revision, entry in (program.get("regions") or {}).items()
        },
        "checks": checks,
        # The check entries double as the report sections; dispositions
        # mutate them in place, so a deadline still reports per-check
        # unknowns.
        "functions": [check for check in checks if "body_procedure" in check],
        "compatibility": [check for check in checks if "compatibility" in check],
        "boogie_source_sha256": sha256(source.encode()).hexdigest(),
        "timeout_seconds": timeout,
    }
    if not boogie_path or not z3_path:
        return dict(report, status="ERROR", diagnostic="Boogie and Z3 executables are required")
    if os.environ.get("LLMLANG_DEBUG_BPL"):
        Path(os.environ["LLMLANG_DEBUG_BPL"]).write_text(source, encoding="utf-8")
    try:
        tools = {}
        for label, executable, flag in (
            ("Boogie", boogie_path, "/version"), ("Z3", z3_path, "--version")
        ):
            version = subprocess.run(
                [executable, flag], capture_output=True, text=True, check=True, timeout=timeout,
            )
            tools[label] = {
                "version": version.stdout.strip(),
                "executable_sha256": sha256(Path(executable).read_bytes()).hexdigest(),
            }
        report["tools"] = tools
        with TemporaryDirectory(prefix="llmlang-state-proof-") as directory:
            p = Path(directory, "obligations.bpl")
            p.write_text(source, encoding="utf-8")
            with subprocess.Popen(
                [boogie_path, "/proverOpt:SOLVER=z3",
                 f"/proverOpt:PROVER_PATH={Path(z3_path).resolve()}",
                 "/proverWarnings:1", "/trace", "/printModel:1",
                 p.name],
                cwd=directory, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                text=True, start_new_session=True,
            ) as verifier:
                try:
                    stdout, stderr = verifier.communicate(timeout=timeout)
                except subprocess.TimeoutExpired:
                    try:
                        os.killpg(verifier.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                    verifier.communicate()
                    raise
    except subprocess.TimeoutExpired:
        for check in checks:
            if "compatibility" in check:
                check["status"] = "unknown"
            else:
                check["body"] = "unreported"
                check["witnesses"] = [{"status": "unconfirmed",
                                       "diagnostic": "verification deadline exceeded"}]
        return classify(report, checks, "verification deadline exceeded")
    except (OSError, subprocess.CalledProcessError) as exc:
        return dict(report, status="ERROR", diagnostic=str(exc))
    output = stdout + stderr
    _record_dispositions(output, checks, batch)
    functions = report["functions"]
    probes = report["compatibility"]
    report["boogie_summary"] = {}
    summary = re.search(r"finished with (\d+) verified, (\d+) errors?([^\n]*)", output)
    if summary:
        report["boogie_summary"] = {
            "verified": int(summary[1]), "errors": int(summary[2]),
        }
    diagnostic = "\n".join(
        line for line in _MODEL.sub("", output).splitlines()
        if not line.startswith(("  [", "[TRACE]", "Parsing "))
    ).strip()
    if re.search(r"timed out|out of (?:resources?|memory)|inconclusive", output, re.I):
        return dict(report, status="UNKNOWN", diagnostic=diagnostic)
    if re.search(r"prover (?:error|warning)|fatal error|internal error", output, re.I):
        return dict(report, status="ERROR", diagnostic=diagnostic)
    return classify(report, checks, diagnostic)


def classify(report, checks, diagnostic):
    """The evidence policy over the check dispositions: proven
    contradictions and confirmed witnesses reject; unresolved obligations
    are never silent successes; an unknown probe blocks under the
    fail-closed static default and is tolerated only when the contract
    explicitly requested the runtime alternative."""
    functions = [check for check in checks if "body_procedure" in check]
    probes = [check for check in checks if "compatibility" in check]
    if not functions and not probes:
        return dict(report, status="ERROR",
                    diagnostic="the state program carried no checks: " + diagnostic)
    confirmed = any(
        witness.get("status") == "confirmed-contract"
        for check in functions for witness in check.get("witnesses", ())
    ) or any(probe.get("status") == "contradiction" for probe in probes)
    if confirmed:
        return dict(report, status="REJECTED", diagnostic=diagnostic)
    if any(check.get("body") != "verified" for check in functions):
        return dict(report, status="UNKNOWN", diagnostic=diagnostic)
    for probe in probes:
        outcome = probe.get("status")
        tolerated = probe.get("mode") == "runtime" and outcome in ("unknown", "unreported")
        if outcome == "compatible" or tolerated:
            continue
        return dict(report, status="UNKNOWN",
                    diagnostic="a compatibility probe did not resolve: " + diagnostic)
    return dict(report, status="VERIFIED", diagnostic=diagnostic)
