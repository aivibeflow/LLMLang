"""Emit C from the narrow typed SPG or from its ordered instruction lowering."""

from dataclasses import dataclass
import json


@dataclass(frozen=True)
class Output:
    """Source text plus dispatch and observation records for translation validation."""

    source: str
    records: tuple


def compile_unit(functions, entry, names):
    """Wrap bodies in the same bounded C ABI used by both routing strategies."""
    prefix = r"""#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
static int fuel;
static void event(const char *label) { printf("%s ", label); }
static void check(const char *site) {
    if (fuel-- <= 0) { printf("fuel %s\n", site); exit(0); }
}
"""
    declarations = "".join(f"static int64_t {names[identity]}(int64_t a);\n" for identity in sorted(functions))
    bodies = "\n".join(functions[identity] for identity in sorted(functions))
    return prefix + declarations + bodies + rf"""
int main(int argc, char **argv) {{
    if (argc != 3) return 2;
    fuel = atoi(argv[2]);
    int64_t result = {names[entry]}(strtoll(argv[1], 0, 10));
    printf("ok %lld\n", (long long)result);
}}
"""


def entry_source(symbol, source_slot):
    """Start a single-argument function and record its source-site fuel failure."""
    return [f"static int64_t {symbol}(int64_t a) {{", f"check(\"{source_slot}\");"]


def checked_sites(sites, identity, emitted):
    """Bind each observed operation to its ordered source site and exact call target."""
    roster = sites[identity]
    assert [site[:2] for site in roster] == emitted, (roster, emitted)
    return tuple((identity, *site) for site in roster)


def direct(graph, entry, sites, names, source_slots):
    """Walk reachable typed terms directly and emit structured C statements."""
    selections = graph.snapshot.mapping
    store = graph.store
    def edges(value):
        return {edge.relation: edge.target_hash for edge in store.get(value).dependencies}

    bindings = {info["operation"]: info["implementation"] for name, pin in selections.items()
                if name.startswith("binding:") for info in [edges(pin)]}
    functions = {}
    records = []
    pending = [entry]
    while pending:
        identity = pending.pop()
        if identity in functions:
            continue
        definition = store.get(identity)
        assert definition.kind == "rt05-definition-v1", definition.kind
        _, _, encoded, *refs = definition.payload
        lines = entry_source(names[identity], source_slots[identity])
        events = []
        register_count = 0

        def location(kind, target):
            index = len(events)
            lines.append(f'#line {sites[identity][index][2]} "{source_slots[identity]}.rt05"')
            events.append((kind, target))

        def temp():
            nonlocal register_count
            name = f"tmp{register_count}"
            register_count += 1
            lines.append(f"int64_t {name};")
            return name

        def expression(term):
            target = temp()
            match term:
                case ["literal", value]:
                    rhs = str(int(value))
                case ["argument", 0]:
                    rhs = "a"
                case [("add" | "sub" | "eq") as op, left, right]:
                    operator = {"add": "+", "sub": "-", "eq": "=="}[op]
                    lhs, rhs_child = expression(left), expression(right)
                    rhs = f"{lhs} {operator} {rhs_child}"
                case ["emit", label, body]:
                    location("event", label)
                    lines.append(f"event(\"{label}\");")
                    rhs = expression(body)
                case ["if", condition, yes, no]:
                    test = expression(condition)
                    lines.append(f"if ({test}) {{")
                    lhs = expression(yes)
                    lines.append(f"{target} = {lhs}; }} else {{")
                    alternative = expression(no)
                    lines.append(f"{target} = {alternative}; }}")
                    return target
                case [("op" | "pin") as mode, index, arg]:
                    ref = refs[index]
                    callee = bindings[ref["external"]] if mode == "op" else ref["exact_call"]
                    argument = expression(arg)
                    location("call", callee)
                    pending.append(callee)
                    rhs = f"{names[callee]}({argument})"
                case _:
                    raise ValueError(term)
            lines.append(f"{target} = {rhs};")
            return target

        result = expression(json.loads(encoded["literal"]))
        lines.append(f"return {result}; }}")
        functions[identity] = "\n".join(lines)
        records.extend(checked_sites(sites, identity, events))
    return Output(compile_unit(functions, entry, names), tuple(sorted(records)))


def ordered(artifact, sites, names, source_slots, reverse_events=False):
    """Emit C labels and statements from the independent ordered register artifact."""
    functions = {}
    records = []
    for identity, fn in artifact.functions:
        assert fn.args == ("Int",), fn
        lines = entry_source(names[identity], source_slots[identity])
        registers = {item[1] for item in fn.code if item[0] in ("constant", "copy", "add", "sub", "eq", "call")}
        lines.extend(["int64_t r0 = a;", *(f"int64_t r{r};" for r in sorted(registers))])
        events = []
        for address, instruction in enumerate(fn.code):
            match instruction:
                case ("constant", target, value):
                    statement = f"r{target} = {int(value)};"
                case ("copy", target, old):
                    statement = f"r{target} = r{old};"
                case (("add" | "sub" | "eq") as op, target, left, right):
                    operator = {"add": "+", "sub": "-", "eq": "=="}[op]
                    statement = f"r{target} = r{left} {operator} r{right};"
                case ("emit", label):
                    lines.append(f'#line {sites[identity][len(events)][2]} "{source_slots[identity]}.rt05"')
                    events.append(("event", label))
                    mutated = {"first": "last", "last": "first"}.get(label, label) if reverse_events else label
                    statement = f'event("{mutated}");'
                case ("branch-false", test, destination):
                    statement = f"if (!r{test}) goto L{destination};"
                case ("jump", destination):
                    statement = f"goto L{destination};"
                case ("call", target, callee, (argument,)):
                    lines.append(f'#line {sites[identity][len(events)][2]} "{source_slots[identity]}.rt05"')
                    events.append(("call", callee))
                    statement = f"r{target} = {names[callee]}(r{argument});"
                case ("return", register):
                    statement = f"return r{register};"
                case _:
                    raise ValueError(instruction)
            lines.append(f"L{address}: {statement}")
        lines.append("}")
        records.extend(checked_sites(sites, identity, events))
        functions[identity] = "\n".join(lines)
    return Output(compile_unit(functions, artifact.entry, names), tuple(sorted(records)))
