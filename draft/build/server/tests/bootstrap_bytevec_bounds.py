"""Check size implications for the pinned inventory. No verification authority.

Run with a directory captured by bootstrap_bytevec_decisions.py and z3-solver.
Every path is a sequence of nonnegative span *lengths*. The local append
theorem, not this checker, establishes the actual byte and ownership effects.
"""
import ast
import json
import re
import sys
from pathlib import Path

import z3 as z

import bootstrap_bytevec_decisions as decisions

REPORT = Path(__file__).resolve().parents[3] / "reports/implementation-074-bytevec-rows.md"
MAX = 2**64 - 1
U32 = 2**32 - 1
n, p, count, directory, suffix, key, content, implementation, contract, source = z.Ints(
    "n p count directory suffix key content implementation contract source")
lengths = [n, p, directory, suffix, key, content, implementation, contract, source]
domain = [z.And(0 <= x, x <= MAX) for x in lengths] + [0 <= count, count <= 255]
checks = []


def minimum(x, y):
    return z.If(x <= y, x, y)


def maximum(x, y):
    return z.If(x >= y, x, y)


m = minimum(n, U32)


def expression(formula):
    """Read the displayed expression independently, with mathematical integers."""
    names = {str(x): x for x in lengths + [count]}
    names["m"] = m

    def visit(node):
        if isinstance(node, ast.Constant) and type(node.value) is int:
            return z.IntVal(node.value)
        if isinstance(node, ast.Name):
            return names[node.id]
        if isinstance(node, ast.BinOp):
            a, b = visit(node.left), visit(node.right)
            return {ast.Add: a + b, ast.Sub: a - b, ast.Mult: a * b}[type(node.op)]
        if isinstance(node, ast.Call) and not node.keywords:
            if node.func.id == "ceil":
                arg, = node.args
                assert isinstance(arg.op, ast.Div) and arg.right.value == 3
                return (visit(arg.left) + 2) / 3
            return {"min": minimum, "max": maximum}[node.func.id](*map(visit, node.args))
        raise ValueError(node)

    return visit(ast.parse(re.sub(r"(\d)([nm])\b", r"\1*\2", formula.replace("×", "*")), mode="eval").body)


def check(label, goal, *conditions, witness=False):
    solver = z.Solver()
    solver.set(timeout=10000)
    solver.add(*domain, *conditions)
    assert solver.check() == z.sat, ("empty premises", label)
    solver.add(goal if witness else z.Not(goal))
    expected = z.sat if witness else z.unsat
    actual = solver.check()
    if actual != expected:
        raise AssertionError((label, actual, solver.model() if actual == z.sat else solver.reason_unknown()))
    checks.append(witness)


def ordered(label, cap, spans, *conditions):
    # Mathematical capacity may exceed USize. Check each actual guard before
    # using a target subtraction or addition. No assumption of allocation.
    prefix = 0
    goals = []
    for span in spans:
        end = prefix + span
        goals.extend([span >= 0, end <= cap,
                      z.Implies(cap <= MAX, z.And(prefix <= MAX, span <= cap - prefix, end <= MAX))])
        prefix = end
    check(label, z.And(goals), *conditions)
    return prefix


def transitions():
    used, size, capacity, index, err = z.Ints("used size capacity index err")
    grant = z.Bool("grant")
    guard = used <= MAX - size
    owned = z.And(guard, grant)
    before, data = z.Function("before", z.IntSort(), z.IntSort()), z.Function("data", z.IntSort(), z.IntSort())
    end = used + size
    updated = z.If(z.And(owned, used <= index, index < end), data(index - used), before(index))
    ranges = [0 <= used, used <= MAX, 0 <= size, size <= MAX, 0 <= err, err <= 255]
    check("checked sum and abstract frame", z.And(
        guard == (end <= MAX),
        z.Implies(owned, z.And(end <= MAX, end - used == size)),
        z.Implies(index < used, updated == before(index)),
        z.Implies(z.And(owned, used <= index, index < end), updated == data(index - used)),
        z.Implies(z.Or(z.Not(grant), end > MAX), z.And(updated == before(index),
                  z.If(owned, -1, err) == err))), *ranges)
    check("unchecked sum wraps", end > MAX, *ranges, witness=True)
    check("masked denial", z.And(guard, z.Not(grant), err != 0), *ranges, witness=True)
    check("short destination", size > capacity - used, *ranges, guard, size > 0,
          capacity == end - 1, witness=True)
    check("loose estimate overflows while actual fits", z.And(p + 2 + 6*n > MAX, p + 2 + n <= MAX),
          p == 0, n < 2**63, witness=True)


def straight(key_name, body):
    """Consume the complete straight-line builder tail. Reject unknown spans."""
    literal = r'b"(?:[^"\\]|\\.)*"'
    compact = re.sub(literal + r'|\s+', lambda s: "B" + str(len(ast.literal_eval(s[0])))
                     if s[0].startswith('b') else "", body)
    start = {"emit_join": "offset_name", "rewrite_prefix": "output",
             "helper_987d": "path", "helper_2746": "material"}.get(key_name, "frame")
    prior, tail = compact.split("letmut" + start, 1)
    assert "extend_from_slice" not in prior and "push_value" not in prior
    assert all(x == "B0" for x in re.findall(r"to_vec\((.*?)\)", prior))
    if key_name == "rewrite_prefix":
        assert prior == ("{letprefix=B13;letwidth=slice::len(prefix);if"
                         "slice::len(source)<=width||&source[..width]!=prefix{returnstdlib::to_vec(B0);}")
    if key_name == "emit_join":
        assert prior.startswith("{ifslice::len(links)!=256||")
    if key_name.startswith("helper"):
        assert prior == "{"
    spans = {}
    known = {str(x): x for x in lengths}
    for op in ("letmut" + start + tail).split(";")[:-1]:
        if match := re.fullmatch(r"letparameters=B(\d+)", op):
            known["parameters"] = int(match[1])
            continue
        if match := re.fullmatch(r"letmut(\w+)(?::Vec<u8>)?=stdlib::to_vec\((.*)\)", op):
            owner, arg = match.groups()
            assert owner not in spans
            spans[owner] = []
        else:
            owner, arg = re.fullmatch(r"stdlib::extend_from_slice\((\w+),(.+)\)", op).groups()
        if match := re.fullmatch(r"B(\d+)|&B(\d+)\[\.\.\]", arg):
            size = int(match[1] or match[2])
        elif match := re.fullmatch(r"&links\[(\d*)\.\.(\d*)\]", arg):
            lo, hi = int(match[1] or 0), int(match[2] or 256)
            assert 0 <= lo <= hi <= 256
            size = hi - lo
        elif match := re.fullmatch(r"&(\w+)\[\.\.\]", arg):
            assert owner != match[1]
            size = sum(spans[match[1]])
        elif re.fullmatch(r"&\[[\w'<,\[\]]+\]", arg):
            size = arg.count(",") + 1
        elif arg == "&source[width..]" and key_name == "rewrite_prefix":
            size = source - 13
        else:
            size = known[arg]
        spans[owner].append(size)
    result = compact.split(";")[-1]
    assert result.endswith("}") and result[:-1] in spans
    output = spans.pop(result[:-1])
    return output, spans


def measured(rows):
    field, used, start, length, fields = z.Ints("field used start length fields")
    b = rows["helper_5afd"]["canonicalBody"]
    clauses = ["while field < limit", "let low = base + 4;", "let high = base + 8;",
               "low > high || high > slice::len(fields)", "&fields[low..high]",
               "let end = start + length;", "start > end || end > slice::len(record)",
               "&record[start..end]", "field += 1;"]
    assert [b.index(x) for x in clauses] == sorted(b.index(x) for x in clauses)
    assert b.count("extend_from_slice") == 2
    step = [0 <= field, field < count, 0 <= start, start <= U32, 0 <= length, length <= U32,
            0 <= fields, fields <= MAX, 0 <= used, used <= field*(4+m)]
    high = 8*field + 8
    check("field header before data rejection", z.And(high <= 2040, start + length <= MAX,
          used + 4 <= (field+1)*(4+m)), *step)
    check("accepted field", z.And(length <= m, used+4+length <= (field+1)*(4+m),
          used+4+length <= MAX), *step, high <= fields, start+length <= n)
    check("bad header", high > fields, *step, fields == 7, field == 0, witness=True)
    check("bad data after header", z.And(high <= fields, start+length > n, used+4 > used),
          *step, field == 0, start == n, length == 1, witness=True)
    check("overlapping spans", 2*length > n, *step, count == 2, start == 0,
          length == n, high <= fields, witness=True)


def preflight():
    # Arithmetic for the proposed preflight only. The live builders lack
    # these guards. Avoid computing an overflowing product before comparing.
    used, room, size, last = z.Ints("prefix available amount end")
    base = [0 <= used, used <= room, room <= MAX, 0 <= size, size <= MAX]
    for rate in (2, 4, 5, 6, 7, 10, 12, 21, 32, 34):
        check(f"scaled span {rate}", (size <= (room-used)/rate) == (used+rate*size <= room), *base)
    check("base64 ceiling without add overflow",
          size/3+z.If(size%3 == 0, 0, 1) == (size+2)/3, *base)
    check("invalid ceiling expression", size+2 > MAX, *base, witness=True)
    check("missed remaining space", z.And(size <= room, size > room-used), *base, witness=True)
    # Two acquisitions and one post-acquisition validation. No writing to
    # the caller's prefix before both acquisitions and validation succeed.
    grant_a, grant_b, valid = z.Bools("grant_a grant_b valid")
    scratch = z.And(size <= MAX-used, grant_a)
    output = z.And(scratch, grant_b)
    transfer = z.And(output, valid)
    released = z.If(scratch, 1, 0)+z.If(z.And(output, z.Not(valid)), 1, 0)
    acquired = z.If(scratch, 1, 0)+z.If(output, 1, 0)
    check("staged cleanup", z.And(
        acquired == released + z.If(transfer, 1, 0),
        z.Implies(z.Not(transfer), last == used),
        z.Implies(transfer, last <= MAX)), *base, last == z.If(transfer, used+size, used))
    check("leaked scratch on output denial", acquired > 0, *base,
          grant_a, z.Not(grant_b), valid, witness=True)
    check("missed output release after validation failure", acquired > 1, *base,
          grant_a, grant_b, z.Not(valid), witness=True)


def local_steps(rows):
    # Check the JSON escape arms using the actual replacement literals.
    body = rows["helper_8506"]["canonicalBody"]
    arms = re.findall(r"""(\d+|b'(?:\\.|[^'])') => stdlib :: extend_from_slice \(output , (b"(?:[^"\\]|\\.)*")\)""", body)
    special = {int(a) if a.isdigit() else ast.literal_eval(a)[0]: len(ast.literal_eval(b))
               for a, b in arms}
    assert special == dict.fromkeys((8, 9, 10, 12, 13, 34, 92), 2)
    escape = re.search(r"0 \.\.= 31 => \{ let escape = \[(.*?)\] ;", body)[1]
    assert "extend_from_slice (output , & escape [..])" in body
    assert "_ => stdlib :: push_value (output , byte)" in body
    widths = [special.get(i, len(escape.split(",")) if i <= 31 else 1) for i in range(256)]
    assert max(widths) == 6 and body.count("push_value (output , b'\"')") == 2
    i, used, size = z.Ints("i used size")
    check("escape step", used + size + 1 <= p+2+6*(i+1),
          0 <= i, i < n, 0 <= used, used <= p+1+6*i, 1 <= size, size <= max(widths))
    check("literal control requires six", p+2+widths[0] > p+2+5*n, n == 1, witness=True)
    body = rows["helper_c1d6"]["canonicalBody"]
    assert body.count("stdlib::push_value(output,") == 4
    assert "let i = block * 3;" in body and "block += 1;" in body
    check("excess payload", (i+2)/3 > (1048576+2)//3, i == 1048579, witness=True)

    # Property of the packed length-delimited result only. For non-length
    # tags the scan uses 'start' as the end and ignores the high payload.
    body = rows["helper_4999"]["canonicalBody"]
    assert "let mut at = cursor + 1;" in body and "while shift < 70" in body
    assert "if value > ((length - at) as U64)" in body
    assert "(value << 24) | ((at as U64) << 8) | (tag as U64)" in body
    at, tag, length = z.Ints("at tag length")
    packed = size*2**24 + at*256 + tag
    check("schema offsets fit", z.And(packed <= MAX, packed/256 % 65536 == at,
          packed/2**24 == size, at+size-i >= 2+size),
          0 <= i, i+2 <= at, 0 <= tag, tag < 256, size >= 0, at+size <= length, length <= 32768)
    check("no offset cap", packed/256 % 65536 != at,
          tag == 10, at == 65536, size == 1, witness=True)
    check("packed list step", used+1+20 <= 1+21*(i+size),
          i >= 0, size >= 1, i+size <= 32768, 0 <= used, used <= 1+21*i)
    check("unaccounted repeated tag", 2*(2+size) > length,
          size >= 0, length == 2+size, length <= 32768, witness=True)


def negative_inputs(tables):
    original = tables[decisions.FRAMING]
    row = next(r for r in original["functions"].values() if "let mut path: Vec<u8>" in r["canonicalBody"]
               and "to_vec(directory)" in r["canonicalBody"])
    for field in ("canonicalBody", "bodyHash"):
        changed = {**row, field: row[field]+" "}
        damaged = {**original, "functions": {**original["functions"], row["implHash"]: changed}}
        try:
            rebuilt = decisions.packet({**tables, decisions.FRAMING: damaged})
        except AssertionError:
            continue
        assert rebuilt != REPORT.read_text(), field


def review(tables):
    checks.clear()
    packet = decisions.packet(tables)
    assert packet == REPORT.read_text()
    entries = {k: (role, expression(cap)) for k, role, cap in re.findall(
        r"^\| `(\w+)` \| (\w+) \| `([^`]+)`", packet, re.M)}
    assert len(entries) == 43
    compiler, ce = decisions.graph(tables, decisions.COMPILER)
    framing, fe = decisions.graph(tables, decisions.FRAMING)
    covered, scratch = set(), set()

    def path(k, spans, *premises):
        covered.add(k)
        return ordered(k, entries[k][1], spans, *premises)

    def temp(k, cap, spans):
        assert k not in scratch
        scratch.add(k)
        return ordered(k, cap, spans)

    negative_inputs(tables)
    local_steps(framing)
    transitions()
    preflight()
    measured(framing)
    for k in ("project_call", "emit_read", "emit_offset", "emit_join", "row_projector",
              "rewrite_prefix", "helper_987d", "helper_2746"):
        spans, owners = straight(k, (compiler | framing)[k]["canonicalBody"])
        for owner, parts in owners.items():
            temp(k + "." + owner, 136, parts)
        valid = source > 13 if k == "rewrite_prefix" else True
        actual = path(k, spans, valid)
        if k != "row_projector":
            check(k + " exact", actual == entries[k][1], valid)
        # A reduced exact reservation loses the last nonempty span.
        available = actual - 1
        check(k + " one short", spans[-1] > available-sum(spans[:-1]), valid, spans[-1] > 0,
              entries[k][1] <= MAX, witness=True)
    check("short source underflows", source - 13 < 0, source < 13, witness=True)
    body = compiler["emit_validator"]["canonicalBody"]

    def widths(group):
        text = re.search("let " + group + r" = (.*?) ;", body)[1]
        return [len(ast.literal_eval(b)) for b in re.findall(r'b"(?:[^"\\]|\\.)*"', text)]

    heads, tails = widths("heads"), widths("tails")
    assert len(heads) == len(tails) == 4
    shape = len(ast.literal_eval(re.search(r'let shape = (b".*?") ;', body)[1]))
    blocks = [x for a, b in zip(heads, tails) for x in (a, 7, 64, 1, 64, b)]
    path("emit_validator", [64, *blocks, 56, shape, 1])
    # Disjoint unchanged and matched intervals. The table ratios are
    # computed from the selected operand and replacement literal arrays.
    cursor, consumed, emitted, written = z.Ints("cursor consumed emitted written")
    headers = {"authenticated_source": [272], "guard_rewrite": [124, 26],
               "command_leaf": [63, 87, 198, 44], "command_multi": [63, 87, 129, 44],
               "rewrite_launcher": [201], "rewrite_renderer": [129]}
    for k, (_, formula) in decisions.rewrite_bounds(compiler).items():
        rate = int(formula.split()[-1][:-1])
        check(k + " step", written + emitted <= rate*(cursor+consumed),
              0 <= cursor, cursor+consumed <= n, 0 < consumed, 0 <= emitted,
              emitted <= rate*consumed, 0 <= written, written <= rate*cursor)
        path(k, [*headers[k], rate*n, 13 if k == "guard_rewrite" else 0])
    check("unguarded scanner skip", cursor+2 > n, cursor == n-1, n > 0, witness=True)
    check("duplicate unchanged interval", 2*n > n, n > 0, witness=True)
    for k in ("row_projector", "guard_dispatch", "command_dispatch", "command_full"):
        children = ce[k] & entries.keys()
        assert children
        for child in children:
            path(k, [z.substitute(entries[child][1], (n, cursor))], 0 <= cursor, cursor <= n)

    path("helper_445c", [1, 4, 1])
    path("helper_445c", [18, 64, 2])
    assert "len (value) != 64" in framing["helper_a4a6"]["canonicalBody"]
    path("helper_af52", [26, 3, 11, 1, 20, 2])
    path("helper_4e81", [52, 16*(1+9+2048+13+5+2), 2])
    assert "count == 16" in framing["helper_4e81"]["canonicalBody"]
    value = z.Int("value")
    check("unsigned digits", value / 10**20 == 0, 0 <= value, value <= MAX)
    check("signed magnitude", z.And(value/2 + value%2 <= 2**63,
          (value/2 + value%2) / 10**19 == 0), 0 <= value, value <= MAX)
    path("helper_4c2f", [p, 1, 19])
    path("helper_4c2f", [p, 20])
    path("helper_8506", [p, 1, 6*n, 1])
    path("helper_c9fc", [p, 2+6*n, 1, maximum(2+6*n, 20)])
    payload = z.Int("payload")
    assert "length > 1048576" in framing["helper_c1d6"]["canonicalBody"]
    check("base64 block", 4*(cursor+1) <= 4*((payload+2)/3),
          cursor >= 0, 3*cursor < payload, payload <= 1048576)
    path("helper_c1d6", [p, 10, 2+6*n, 12, 4*((payload+2)/3), 2],
         0 <= payload, payload <= n, payload <= 1048576)
    # Use the invariant at the final field count. The step above covers
    # the intervening header and payload prefixes, in actual order.
    path("helper_5afd", [written], written >= 0, written <= count*(4+m))
    check("measured target", entries["helper_5afd"][1] <= MAX)
    schema = decisions.schema_bounds(framing, fe)
    for k, (constant, slope) in schema.items():
        text = framing[k]["canonicalBody"]
        assert "accounted += end - cursor;" in text and "accounted != slice::len(input)" in text
        assert "if tag == key" in text
        path(k, [p, constant, slope*minimum(n, 32768)])
        check(k + " checked multiply", (n <= (MAX-p-constant)/slope) ==
              (p+constant+n*slope <= MAX), 0 <= n, n <= 32768, p <= MAX-constant)
        check(k + " charge", written+emitted <= slope*(cursor+consumed),
              cursor >= 0, consumed >= 2, cursor+consumed <= 32768,
              0 <= written, written <= slope*cursor, 0 <= emitted, emitted <= slope*consumed)
    text = framing["helper_df1b"]["canonicalBody"]
    slots = [tuple(map(int, pair)) for pair in re.findall(r"base_index = (\d+);\s*width = (\d+);", text)]
    assert slots and max(w for _, w in slots) == 6 and max(i+w for i, w in slots) == 59
    offsets = list(map(int, re.findall(r"(\d+)_u32", re.search(r"let offsets = (.*?);", text)[1])))
    assert len(offsets) == 60 and offsets == sorted(offsets) and offsets[-1] == 726
    # Charge only the selected contiguous name range, even with omit_key.
    longest = max(sum(4+offsets[j+1]-offsets[j] for j in range(i, i+w)) for i, w in slots)
    child = z.substitute(entries["helper_f3e6"][1], (n, m), (p, z.IntVal(0)))
    encoded = 26+6*m+4*((minimum(m, 1048576)+2)/3)
    path("helper_df1b", [1, longest, 6*maximum(child, maximum(encoded, 2+6*m)), 44, 1])
    check("df1b target", entries["helper_df1b"][1] <= MAX)

    # Independent capacities per temporary, not a peak memory estimate.
    temp("ac88.input", key+11+content, [key, 11, content])
    path("helper_ac88", [32*2])
    shape = temp("3043.shape", 11+n, [10, n, 1])
    material = temp("3043.type", 70+n, [2, 64, 2, n, 1])
    temp("3043.shape.input", 48+n, [26, 11, shape])
    temp("3043.type.input", 106+n, [25, 11, material])
    path("helper_3043", [64])
    decl = maximum(entries["helper_4e81"][1], entries["helper_af52"][1])
    identity = temp("b287.identity", 5+n+33302, [2, n, 2, decl, 1])
    temp("b287.material", 25+n+33302, [20, identity])
    path("helper_b287", [25, decl, 18, 64, 10, n, 2])
    bounded = minimum(n, 8192)
    body = temp("b8c5.body", 61+7*bounded, [1, 35, 8, bounded, 1, 13, 2+6*bounded, 1])
    temp("b8c5.7836.material", 127+7*bounded, [34, body, 8, len(b"llmlang-server-rule-v1"), 2])
    path("helper_b8c5", [18, 64, 2, body-2, 14, 64, 2])
    for k in ("helper_dcba", "helper_fec6"):
        assert "count == 32" in framing[k]["canonicalBody"]
        temp(k + ".members", 2722, [1, 32*(1+84), 1])
    fields = temp("fec6.fields", 2+32*(104+n), [1, 32*(1+9+n+9+84+1), 1])
    path("helper_fec6", [1, 20, 15, n, 11, fields, 9, n, 14, 60, 1])
    body = z.substitute(entries["helper_fec6"][1], (n, bounded))
    material = temp("dcba.material", 3530+34*bounded, [2, 64, 2, body, 1])
    temp("dcba.input", 3573+34*bounded, [32, 11, material])
    path("helper_dcba", [25, body, 21, 64, 15, 64, 2])
    path("helper_dcba", [44, 64, 25, 2722, 14, 64, 2])
    assert len(scratch) == 16
    assert covered == entries.keys(), entries.keys() - covered
    print(f"{len(covered)} builders, {len(scratch)} temporary spans, "
          f"{checks.count(False)} implications, {checks.count(True)} witnesses")
    for name, graph in [(decisions.COMPILER, ce), (decisions.FRAMING, fe)]:
        pending = set(entries) & graph.keys()
        while added := {k for k, children in graph.items() if children & pending} - pending:
            pending.update(added)
        print(name)
        while pending:
            ready = sorted(k for k in pending if not graph[k] & pending)
            assert ready
            print(", ".join(f"{k} ({entries[k][0] if k in entries else 'caller'})" for k in ready))
            pending.difference_update(ready)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    review({k: json.loads((Path(sys.argv[1]) / (k+".json")).read_bytes()) for k in decisions.VERSIONS})
