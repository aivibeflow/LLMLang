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
(the current state; the plain symbol is the entry value). The result record
uses the ``res`` prefix and the scalar result ``result_value``. Entry
premises read plain symbols; boundary and exit assertions read the current
symbols.
"""

from hashlib import sha256
from pathlib import Path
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
CONTRADICTION_REQUIREMENT = "state contradiction: "
CALLEE_REQUIREMENT = "state callee precondition: "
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


def field_symbol(prefix, field):
    return f"{prefix}_{field}"


def out_symbol(prefix, field):
    return f"{prefix}_{field}_o"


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
        if program.get("semantics") != "llmlang-state-verifier/v1":
            raise UnsupportedState("unsupported state program semantics")
        self.contracts = program["contracts"]
        self.functions = program["functions"]
        self.by_hash = {function["impl_hash"]: function for function in self.functions}
        self.aliases = {
            impl: f"state_{index}"
            for index, impl in enumerate(sorted(self.by_hash))
        }

    def shape_of(self, struct):
        """The tracked scalar shape of one contracted revision, from the
        attached structure contract."""
        for contract in self.contracts:
            if contract["kind"] != "structure":
                continue
            for role in contract["roles"]:
                if role.get("struct") == struct:
                    return [(field["name"], field["type"]) for field in role["fields"]]
        return []

    def contracts_of(self, struct):
        """Every contract whose roles bind this revision."""
        return [
            contract for contract in self.contracts
            if any(role.get("struct") == struct for role in contract["roles"])
        ]

    def scoped_contracts(self, instances):
        """Contracts whose every role binds one of the given instances.
        ``instances`` maps struct revision to the bound instance."""
        scoped = []
        for contract in self.contracts:
            roles = {}
            complete = True
            for role in contract["roles"]:
                instance = instances.get(role.get("struct"))
                if instance is None:
                    complete = False
                    break
                roles[role["name"]] = instance
            if complete:
                scoped.append((contract, roles))
        return scoped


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
                           "mode": mode, "fields": fields}
            for field, field_type in fields:
                ins.append((field_symbol(name, field), field_type))
                if mode == "exclusive":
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
        if slot.get("mode") == "exclusive":
            return out_symbol(slot["prefix"], field)
        return field_symbol(slot["prefix"], field)

    def entry_symbol(self, slot, field):
        return field_symbol(slot["prefix"], field)

    def resolver(self, roles, before, current=True):
        """The state-path resolver for one predicate over bound roles."""
        def resolve(path):
            segments = path.split(".")
            view = None
            if segments[0] in ("before", "after"):
                view = segments.pop(0)
            role, field = segments[0], segments[1]
            slot = roles[role]
            if view == "before":
                return before.get((slot["prefix"], field),
                                  self.entry_symbol(slot, field))
            return self.current_symbol(slot, field) if current else \
                self.entry_symbol(slot, field)

        return resolve

    # -- procedure emission -------------------------------------------------

    def instances_and_scope(self, slots):
        """Every live instance keyed by revision, plus the fully scoped
        contract pairs over them."""
        instances = {}
        for slot in slots.values():
            if slot["form"] == "record":
                instances.setdefault(slot["struct"], slot)
        result = self.function["result"]
        if "record" in result and result["record"] not in instances:
            instances[result["record"]] = {
                "form": "record", "prefix": "res", "struct": result["record"],
                "mode": "owned", "fields": self.program.shape_of(result["record"]),
            }
        return instances, self.program.scoped_contracts(instances)

    def observable_instances(self, slots):
        """The instances an operation exit exposes: exclusive receivers and
        the record result."""
        found = []
        for slot in slots.values():
            if slot["form"] == "record" and slot.get("mode") == "exclusive":
                found.append(slot)
        result = self.function["result"]
        if "record" in result:
            found.append({
                "form": "record", "prefix": "res", "struct": result["record"],
                "mode": "owned", "fields": self.program.shape_of(result["record"]),
            })
        return found

    def instance_scope(self, slots, instance):
        """The scoped contract pairs with this instance bound to its role."""
        instances, _ = self.instances_and_scope(slots)
        pairs = []
        for contract in self.program.contracts_of(instance["struct"]):
            roles = {}
            complete = True
            for role in contract["roles"]:
                struct = role.get("struct")
                if struct == instance["struct"]:
                    roles[role["name"]] = instance
                elif struct in instances:
                    roles[role["name"]] = instances[struct]
                else:
                    complete = False
                    break
            if complete:
                pairs.append((contract, roles))
        return pairs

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
        # instance. Each clause carries a report message so a failed
        # postcondition names the exact function, contract, rule, and
        # boundary.
        for instance in self.observable_instances(slots):
            for contract, roles in self.instance_scope(slots, instance):
                for rule in contract["rules"]:
                    if rule["kind"] == "invariant":
                        names = self.resolver(roles, {})
                        message = (f"{INVARIANT_REQUIREMENT}{self.alias}|"
                                   f"{contract['contract_hash']}|{rule['rule_hash']}|"
                                   f"{rule['boundary']}")
                        ensures.append('  ensures {:msg "' + message + '"} '
                                       + predicate(rule["predicate"], names) + ";")
                    elif rule["kind"] == "transition" and rule["boundary"] in (
                        "operation_exit", "transaction_commit"
                    ):
                        before = {}
                        for path in sorted(term_paths(rule["predicate"])):
                            if not path.startswith("before."):
                                continue
                            _, role, field = path.split(".", 2)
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
        # contracted revision was published valid; fresh instances get no
        # premise.
        for slot in slots.values():
            if slot["form"] == "record" and slot.get("mode") == "exclusive":
                for field, _ in slot["fields"]:
                    self.statements.append(
                        f"{out_symbol(slot['prefix'], field)} := "
                        f"{field_symbol(slot['prefix'], field)};"
                    )
        for slot in slots.values():
            if slot["form"] != "record":
                continue
            for contract, roles in self.instance_scope(slots, slot):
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
        else:
            raise UnsupportedState(f"unsupported statement {kind!r}")

    def place_slot(self, place, slots):
        root, members = place[0], tuple(place[1:])
        slot = slots.get(root)
        if slot is None:
            raise UnsupportedState(f"unbound place root {root!r}")
        if slot["form"] != "record" and members:
            raise UnsupportedState("projection through a scalar slot")
        return slot, members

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
            slot, members = self.place_slot(tuple(parts[0]), slots)
            if slot["form"] != "record" or len(members) != 1:
                raise UnsupportedState("field reads name one member of a record place")
            return self.current_symbol(slot, members[0])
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

    def snapshot_before(self, slots, instance):
        """Capture the write-boundary transition reads BEFORE one write.
        Returns the before map for the assertion phase."""
        pairs = self.instance_scope(slots, instance)
        before = {}
        for contract, roles in pairs:
            for rule in contract["rules"]:
                if rule["boundary"] != "write" or rule["kind"] != "transition":
                    continue
                for path in sorted(term_paths(rule["predicate"])):
                    if not path.startswith("before."):
                        continue
                    _, role, field = path.split(".", 2)
                    slot = roles[role]
                    if (slot["prefix"], field) in before:
                        continue
                    temp = f"snap_{self.alias}_{len(before)}_{slot['prefix']}_{field}"
                    before[(slot["prefix"], field)] = temp
                    field_type = dict(slot["fields"])[field]
                    self.fresh_local(temp, scalar_type(field_type))
                    self.statements.append(
                        f"{temp} := {self.current_symbol(slot, field)};"
                    )
        return before

    def boundary_asserts(self, slots, instance, before=None, construction=False):
        """The write-boundary assertions AFTER one write (call
        [`Emitter.snapshot_before`] before the write)."""
        pairs = self.instance_scope(slots, instance)
        before = before or {}
        for contract, roles in pairs:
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

    # -- statements ---------------------------------------------------------

    def bind(self, name, expression, slots):
        kind, *parts = expression
        if kind in INT_TYPES or kind == "bool" or kind in {"var", "field", "un", "bin"}:
            value = self.value_expression(expression, slots)
            boogie_type = "bool" if kind == "bool" else "int"
            self.fresh_local(name, boogie_type)
            self.statements.append(f"{name} := {value};")
            slots[name] = {"form": "scalar", "symbol": name, "type": "i64"}
            return
        if kind == "construct":
            record, fields = parts
            shape = self.program.shape_of(record)
            lowered = {}
            for field, value in fields:
                lowered[field] = self.value_expression(value, slots)
            for field, field_type in shape:
                self.fresh_local(field_symbol(name, field), scalar_type(field_type))
                self.statements.append(f"{field_symbol(name, field)} := {lowered[field]};")
            slot = {"form": "record", "prefix": name, "struct": record,
                    "mode": "owned", "fields": shape}
            slots[name] = slot
            self.boundary_asserts(slots, slot, construction=True)
            return
        if kind == "place":
            source, _ = self.place_slot(tuple(parts[0]), slots)
            if source["form"] != "record":
                raise UnsupportedState("a scalar place is not a record value")
            for field, field_type in source["fields"]:
                self.fresh_local(field_symbol(name, field), scalar_type(field_type))
                self.statements.append(
                    f"{field_symbol(name, field)} := {self.current_symbol(source, field)};"
                )
            slot = {"form": "record", "prefix": name, "struct": source["struct"],
                    "mode": "owned", "fields": source["fields"]}
            slots[name] = slot
            self.boundary_asserts(slots, slot, construction=True)
            return
        if kind == "call":
            self.bind_call(name, expression, slots)
            return
        raise UnsupportedState(f"unsupported binding expression {kind!r}")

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
        if len(place) != 2:
            raise UnsupportedState("field paths deeper than one member are unsupported")
        field = place[1]
        before = self.snapshot_before(slots, slot)
        self.statements.append(f"{self.current_symbol(slot, field)} := {value};")
        self.boundary_asserts(slots, slot, before)

    def record_assign(self, place, expression, slots):
        slot, members = self.place_slot(tuple(place), slots)
        if slot["form"] != "record" or members:
            raise UnsupportedState("whole-record writes target a record place")
        kind, *parts = expression
        if kind == "place":
            source, _ = self.place_slot(tuple(parts[0]), slots)
            if source["struct"] != slot["struct"]:
                raise UnsupportedState("the assigned value has another structure revision")
            for field, _ in slot["fields"]:
                self.statements.append(
                    f"{self.current_symbol(slot, field)} := "
                    f"{self.current_symbol(source, field)};"
                )
        elif kind == "construct":
            record, fields = parts
            if record != slot["struct"]:
                raise UnsupportedState("the assigned value has another structure revision")
            lowered = {field: self.value_expression(value, slots)
                       for field, value in fields}
            for field, _ in slot["fields"]:
                self.statements.append(
                    f"{self.current_symbol(slot, field)} := {lowered[field]};"
                )
        else:
            raise UnsupportedState("whole-record writes copy a record value")
        before = self.snapshot_before(slots, slot)
        self.boundary_asserts(slots, slot, before)

    def return_statement(self, expression, slots):
        result = self.function["result"]
        kind, *parts = expression
        if "record" in result:
            lowered = None
            if kind == "construct":
                record, init = parts
                if record != result["record"]:
                    raise UnsupportedState("the result has another structure revision")
                lowered = {field: self.value_expression(value, slots)
                           for field, value in init}
            elif kind == "place":
                source, _ = self.place_slot(tuple(parts[0]), slots)
                if source["struct"] != result["record"]:
                    raise UnsupportedState("the result has another structure revision")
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
            self.emit_call(parts[0], slots, destination="result_value")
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
        """Emit one modular call: precondition assert, the required_ call,
        and the write-back into mutated exclusive receivers. ``destination``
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
                slot, members = self.place_slot(tuple(place), slots)
                if slot["form"] != "record":
                    raise UnsupportedState("borrow arguments borrow record places")
                if mode in ("shared", "exclusive"):
                    # The callee observes or mutates the whole instance.
                    if members:
                        raise UnsupportedState(
                            "a borrowed record argument passes a whole place"
                        )
                    bindings.extend(
                        self.current_symbol(slot, field) for field, _ in slot["fields"]
                    )
                    if mode == "exclusive":
                        mutated.append((param, slot))
                    continue
                if mode == "owning":
                    bindings.extend(
                        self.entry_symbol(slot, field) for field, _ in slot["fields"]
                    )
                    continue
                raise UnsupportedState(f"unknown borrow mode {spelled!r}")
            if arg[0] == "arg_value":
                sub_kind = arg[1][0]
                if sub_kind == "place":
                    source, _ = self.place_slot(tuple(arg[1][1]), slots)
                    bindings.extend(
                        self.current_symbol(source, field)
                        for field, _ in source["fields"]
                    )
                elif sub_kind == "construct":
                    record_literal, fields = arg[1][1], arg[1][2]
                    lowered = {field: self.value_expression(value, slots)
                               for field, value in fields}
                    for field, _ in self.program.shape_of(record_literal):
                        bindings.append(lowered[field])
                else:
                    raise UnsupportedState("owned record arguments move a record value")
                continue
            raise UnsupportedState(f"unsupported argument form {arg[0]!r}")
        # The caller must meet the callee's declared precondition.
        if provided:
            for rule in provided["requires"]:
                self.statements.append(
                    f'assert {{:msg "{CALLEE_REQUIREMENT}{callee_alias}"}} '
                    f"{predicate(rule, lambda path: path)};"
                )
        # The callee's out symbols, in declaration order.
        out_symbols = []
        for param in params:
            kind = param["type"]
            if "record" in kind and kind.get("mode") == "exclusive":
                for field, field_type in self.program.shape_of(kind["record"]):
                    out_symbols.append((out_symbol(param["name"], field), field_type))
        result = function["result"]
        received = {}
        for index, (symbol, field_type) in enumerate(out_symbols):
            temp = f"t{index}_{callee_alias}"
            self.fresh_local(temp, scalar_type(field_type))
            received[symbol] = temp
        scalar_out = None
        if "record" in result:
            for field, _ in self.program.shape_of(result["record"]):
                temp = f"t{len(received)}_{callee_alias}"
                self.fresh_local(temp, "int")
                received[field_symbol("res", field)] = temp
        elif result.get("kind") not in (None, "never"):
            temp = f"t{len(received)}_{callee_alias}"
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
            for field in role["fields"]:
                variables.append(
                    (f"{role['name']}_{field['name']}", scalar_type(field["type"]))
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
        role, field = segments[0], segments[1]
        prefix, suffix = bindings[role]
        current = f"{prefix}_{field}{suffix}"
        plain = f"{prefix}_{field}"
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
    """Role name to the instance prefix it binds in one function, with the
    current-state suffix of that instance (exclusive receivers carry their
    current values in the ``_o`` out symbols)."""
    bindings = {}
    for role in contract["roles"]:
        struct = role.get("struct")
        for param in function["params"]:
            if "record" in param["type"] and param["type"]["record"] == struct:
                suffix = "_o" if param["type"].get("mode") == "exclusive" else ""
                bindings[role["name"]] = (param["name"], suffix)
                break
        else:
            if "record" in function.get("result", {}) \
                    and function["result"]["record"] == struct:
                bindings[role["name"]] = ("res", "")
    return bindings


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
                for name in sorted(term_paths(rule["predicate"])):
                    segments = name.split(".")
                    if segments[0] not in ("before", "after"):
                        continue
                    role, field = segments[1], segments[2]
                    prefix, suffix = bindings.get(role, ("res", ""))
                    current = f"{prefix}_{field}{suffix}"
                    plain = f"{prefix}_{field}"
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
            for field in role["fields"]:
                names[f"{role['name']}.{field['name']}"] = _scalar(
                    state, f"{role['name']}_{field['name']}", completed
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
        check["body"] = disposition[1] if disposition else "unreported"
        witnesses = []
        if check["body"] == "error":
            previous = 0
            for model in _MODEL.finditer(section):
                messages = section[previous:model.start()].splitlines()
                assertion = _parse_assertion(messages, INVARIANT_REQUIREMENT)
                kind = "invariant"
                if assertion is None:
                    assertion = _parse_assertion(messages, TRANSITION_REQUIREMENT)
                    kind = "transition"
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
