"""Lift archived ordinary sequence assertions for inspection only.

The source projection is limited to a pinned receipt. No general SPG lowering,
theorem checking, solver invocation or publication authority.
"""
from hashlib import sha256
import json
import re
from .byte_scan import Scan, construct
from .obligation_ir import SCHEMA, Declaration, MAX_INDEX, Obligation, Term, UnsupportedConstruct, decode, require

OPS = {"+": "add", "<": "lt", "<=": "le", ">": "gt", "=": "eq", "=>": "implies",
       "and": "and", "or": "or", "not": "not", "store": "store", "select": "select"}


def forms(text):
    require(type(text) is str and len(text) <= 65536 and text.isascii(), "bad assertion input")
    stack = [[]]
    for token in re.findall(r"[()]|[^()\s]+", text):
        if token == "(":
            require(len(stack) < 64, "nested input")
            stack.append([])
        elif token == ")":
            require(len(stack) > 1, "unexpected close")
            child = stack.pop()
            stack[-1].append(child)
        else:
            stack[-1].append(token)
    require(len(stack) == 1, "unclosed form")
    return stack[0]


def scalar(sort):
    if sort == ["_", "BitVec", "8"]:
        return "BV8"
    require(sort in ("Int", "Bool"), "unknown scalar")
    return sort


def lift(text):
    """Resolve free declarations once. Normalize the one bound variable by scope."""
    names = {}
    maximum = str(MAX_INDEX)

    def expression(node, binder=None):
        if isinstance(node, str):
            if node == binder:
                return Term("bound", "Int")
            if node in ("true", "false"):
                return Term("bool", "Bool", atom=node == "true")
            if node == "max_usize":
                return Term("int", "Int", atom=MAX_INDEX)
            if re.fullmatch(r"0|[1-9][0-9]{0,19}", node):
                require(int(node) <= MAX_INDEX, "out of range literal")
                return Term("int", "Int", atom=int(node))
            require(node in names, "unresolved name")
            return Term("symbol", names[node], atom=node)
        match node:
            case ["forall", [[str(j), "Int"]], ["=>", ["and", ["<=", "0", lo], ["<", hi, limit]], body]]:
                require(binder is None and lo == hi == j and j not in names
                        and j not in ("max_usize", "true", "false")
                        and re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*", j), "invalid binder")
                return Term("prefix", "Bool", (expression(limit), expression(body, j)))
            case [str(op), *args] if op in OPS and args:
                children = tuple(expression(x, binder) for x in args)
                sort = "Int" if op == "+" else "Bool"
                if op == "select":
                    sort = children[0].sort.removeprefix("Array:")
                if op == "store":
                    sort = children[0].sort
                return Term(OPS[op], sort, children)
            case _:
                raise UnsupportedConstruct("unsupported sequence term")

    commands = forms(text)
    require(commands and commands[0] == ["define-fun", "max_usize", [], "Int", maximum],
            "missing checked u64 domain")
    assertions = []
    for command in commands[1:]:
        match command:
            case ["declare-const", str(name), sort] if not assertions:
                require(name not in names and name not in ("max_usize", "true", "false"), "duplicate")
                match sort:
                    case ["Array", "Int", element]:
                        names[name] = "Array:" + scalar(element)
                    case _:
                        names[name] = scalar(sort)
            case ["assert", term]:
                assertions.append(expression(term))
            case _:
                raise UnsupportedConstruct("unsupported command")
    require(len(assertions) == 2, "expected domain and violation")
    q = Obligation(tuple(Declaration(*pair) for pair in names.items()), (assertions[0],), assertions[1])
    q.symbols()
    return q


# This adapter is limited to the historical ordinary receipt. Its operation
# projection is not a parser for arbitrary SPG or a proof of source identity.
ARCHIVE = "d5f86003e9535d22bd986f6667aa8f2b22a5079f175bff96ee4389b44b7d53ec"


def project_operations(source):
    """Extract the variable operations of the pinned single-read loop corpus."""
    def unique(pattern):
        matches = list(re.finditer(pattern, source))
        require(len(matches) == 1, "unsupported source operation")
        return matches[0]

    cursor, = unique(r"let mut (\w+): Usize = 0;").groups()
    comparison, = unique(rf"if \w+\[{cursor}\] (==|!=) \w+ \{{").groups()
    shift, = unique(rf"return Some\({cursor}(?: \+ ([0-9]+))?\);").groups()
    step, = unique(rf"{cursor} = {cursor} \+ ([0-9]+);").groups()
    return Scan(comparison == "==", None if shift is None else int(shift), int(step))


def inspect(raw, case, role):
    """Compare source-derived typed claims with a separately decoded ordinary job."""
    require(sha256(raw).hexdigest() == ARCHIVE, "archive mismatch")
    archive = json.loads(raw)
    require(case in archive["ordinary"], "unknown observation")
    row = archive["ordinary"][case]
    require(not row["unsupported"] and row["assertions"] is not None, "unsupported source")
    matches = [r for r in row["sequence_rows"] if r["kind"] == role]
    require(len(matches) == 1 and role in ("body_conformance", "public_refinement"), "unknown role")
    subject = matches[0]
    require(subject["implementation_hash"] == row["implementation"]
            and subject["contract_hash"] == row["contract"], "stale subject")
    recorded = lift(row["assertions"])
    q, phases = construct(project_operations(row["source"]), recorded.declarations)
    require(q == recorded, "source operations disagree with archived assertions")
    # Ordinary solver.check supplied no additional assumptions. The typed roots
    # preserve the domain and ordered path guards. No solver status is trusted.
    binding = [SCHEMA, ARCHIVE, archive["baseline"], case, row["source"],
               subject, row["obligation_rows"], row["assertions"], [], phases, sha256(q.encode()).hexdigest()]
    return q, json.dumps(binding, sort_keys=True, separators=(",", ":")).encode()


def replay(raw, case, role, encoded, binding):
    """Reconstruct before inspecting an external observation. Returns no verdict."""
    q = decode(encoded)
    expected, receipt = inspect(raw, case, role)
    require(binding == receipt and q == expected, "stale or mismatched observation")
    return q


if __name__ == "__main__":
    import argparse
    from pathlib import Path
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("case")
    parser.add_argument("role")
    args = parser.parse_args()
    try:
        query, receipt = inspect(args.archive.read_bytes(), args.case, args.role)
    except (ValueError, TypeError, KeyError) as error:
        parser.error(f"unsupported observation: {error}")
    print(json.dumps({"inspection_only": True, "binding": json.loads(receipt),
                      "obligation": json.loads(query.encode())}, sort_keys=True, separators=(",", ":")))
