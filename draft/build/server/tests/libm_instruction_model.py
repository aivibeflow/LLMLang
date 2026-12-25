"""ADR-051 review VCs only. No server model registration or proof receipts.

The evaluator consumes recovered semantic AST nodes. Each register write is
fresh and constrained ONLY by a proposed ISA relation. All other steps use
ordinary symbolic execution. Lanes and register halves are low to high.
"""
from contextvars import ContextVar
import hashlib
import z3 as z


SMT_OUTPUT = ContextVar("SMT_OUTPUT", default=None)


def width(ty):
    return 64 if ty == "usize" else int(ty[1:])


def bits(x, i, n):
    return z.Extract((i + 1) * n - 1, i * n, x)


def lanes(x, n):
    return [bits(x, i, n) for i in range(x.size() // n)]


def packed(xs):
    return z.Concat(*reversed(xs))


def size(x, n, signed=False):
    if n < x.size():
        return bits(x, 0, n)
    return (z.SignExt if signed else z.ZeroExt)(n - x.size(), x)


def pick(xs, index):
    result = xs[-1]
    for i in reversed(range(len(xs)-1)):
        result = z.If(index == i, xs[i], result)
    return result


def merge(c, a, b):
    if isinstance(a, list):
        return [merge(c, x, y) for x, y in zip(a, b, strict=True)]
    return z.If(c, a, b)


def crc_step(x):
    return z.LShR(x, 1) ^ z.If((x & 1) != 0, z.BitVecVal(0x82f63b78, 32), z.BitVecVal(0, 32))


def raw_sum(a, b):
    # Abstract the entire register result, including arbitrary NaN payloads.
    # Congruence suffices for routing. The review premise relates this
    # choice to IEEE binary64 RNE separately, below.
    bv = z.BitVecSort(64)
    return z.Function("raw_addpd", bv, bv, bv)(a, b)


def canonical(x):
    return z.If(z.UGT(x & 0x7fffffffffffffff, 0x7ff0000000000000),
                z.BitVecVal(0x7ff8000000000000, 64), x)


def folded_crc(acc, word):
    result = acc ^ word
    for _ in range(32):
        result = crc_step(result)
    return result


def crc_induction():
    # One universally quantified step. A state equal to serial XOR
    # unconsumed remains in that relation after consuming one low bit.
    acc, word = z.BitVecs("serial unconsumed", 32)
    next_serial = crc_step(acc ^ size(bits(word, 0, 1), 32))
    return query("CRC32C serial XOR unconsumed invariant, 32 steps", [],
                 crc_step(acc ^ word) == (next_serial ^ z.LShR(word, 1)))


def product_bound():
    a, b = z.Ints("a b")
    domain = [z.And(v >= -2**31, v < 2**31) for v in (a, b)]
    return query("signed I32 product fits I64", domain, z.And(a*b >= -2**63, a*b < 2**63))


def expected(name, args):
    a, b = args[:2]
    if name.startswith("add_"):
        result = []
        for x, y in zip(a, b, strict=True):
            n = x.size()
            if "wrap" in name:
                value = x + y
            elif n == 8:
                value = z.If(z.ULT(x+y, x), z.BitVecVal(255, n), x+y)
            else:
                value = z.If(z.And(x >= 0, y >= 0, x+y < 0), z.BitVecVal(32767, n),
                             z.If(z.And(x < 0, y < 0, x+y >= 0), z.BitVecVal(-32768, n), x+y))
            result.append(value)
        return result
    if name == "mul_wrap_i32x4":
        return [x*y for x, y in zip(a, b, strict=True)]
    if name == "pshufb_u8x16":
        return [z.If(c < 0, z.BitVecVal(0, 8), pick(a, bits(c, 0, 4))) for c in b]
    if name == "haddpd_bits_i32x4":
        return lanes(packed([canonical(raw_sum(*lanes(packed(v), 64))) for v in (a, b)]), 32)
    if name == "crc32c_u32":
        return folded_crc(a, b)
    if name == "extrq_u64":
        # Bits beyond the word vanish on logical right shift.
        count = size(bits(args[2], 0, 6), 64)
        shifted = z.LShR(a, size(bits(b, 0, 6), 64))
        return z.If(count == 0, shifted, shifted & ((z.BitVecVal(1, 64) << count)-1))
    raise ValueError(name)


# Feature names are independent, including AMD SSE4a. The SSE2 baseline
# is required even when no optional features are available.
FEATURE = {"pmulld": "sse4.1", "extrq": "sse4a", "crc32": "sse4.2",
           "haddpd": "sse3", "pshufb": "ssse3"}


def register(op, a, b, safe):
    if op == "crc32":
        return folded_crc(a, b)
    if op == "extrq":
        start = size(z.Extract(13, 8, b), 64)
        length = size(bits(b, 0, 6), 64)
        n = z.If(length == 0, z.BitVecVal(64, 64), length)
        safe.extend([(b & ~0x3f3f) == 0, z.ULE(start+n, 64)])
        return z.LShR(a, start) & z.LShR(z.BitVecVal(-1, 64), 64-n)
    if op in ("haddpd", "unpcklpd", "unpckhpd", "addpd"):
        x, y = lanes(packed(a), 64), lanes(packed(b), 64)
        if op == "haddpd":
            out = [raw_sum(*x), raw_sum(*y)]
        elif op == "addpd":
            out = [raw_sum(*pair) for pair in zip(x, y, strict=True)]
        else:
            j = int(op == "unpckhpd")
            out = [x[j], y[j]]
        return lanes(packed(out), 32)
    if op == "pshufb":
        word = packed(a)
        return [z.If(c & 128 == 0, bits(z.LShR(word, size(c & 15, 128)*8), 0, 8),
                     z.BitVecVal(0, 8)) for c in b]
    n = {"paddb": 8, "paddw": 16, "paddd": 32, "paddusb": 8, "paddsw": 16, "pmulld": 32}[op]
    result = []
    for x, y in zip(a, b, strict=True):
        if x.size() != n or y.size() != n:
            raise ValueError("wrong lane width")
        u, v = [size(w, 2*n, op == "paddsw") for w in (x, y)]
        t = u*v if op == "pmulld" else u+v
        if op == "paddsw":
            t = z.If(t < -32768, z.BitVecVal(-32768, 32), z.If(t > 32767, z.BitVecVal(32767, 32), t))
        if op == "paddusb":
            t = z.If(t > 255, z.BitVecVal(255, 16), t)
        result.append(bits(t, 0, n))
    return result


def query(name, constraints, property_, verdict=z.unsat):
    solver = z.Solver()
    solver.set(timeout=15000)
    solver.add(*constraints, z.Not(property_))
    smt = (solver.sexpr() + "(check-sat)\n").encode()
    digest = hashlib.sha256(smt).hexdigest()
    output = SMT_OUTPUT.get()
    if output is not None:
        (output / (digest + ".smt2")).write_bytes(smt)
    answer = solver.check()
    if answer != verdict:
        raise ValueError((name, answer, solver.reason_unknown() if answer == z.unknown else
                          str(solver.model())[:300] if answer == z.sat else ""))
    return {"claim": name, "negation": str(answer), "smt_sha256": digest}


def ieee_bridge():
    # Prove the canonical result for every possible payload and sign, without
    # asking SMT to choose a particular encoding of IEEE NaN.
    a, b = z.BitVecs("a b", 64)
    x, y = (z.fpBVToFP(v, z.Float64()) for v in (a, b))
    added = z.fpAdd(z.RNE(), x, y)
    raw = raw_sum(a, b)
    isnan = z.fpIsNaN(added)
    premise = z.If(isnan, z.fpIsNaN(z.fpBVToFP(raw, z.Float64())), raw == z.fpToIEEEBV(added))
    goal = z.If(isnan, z.BitVecVal(0x7ff8000000000000, 64), z.fpToIEEEBV(added))
    return query("binary64 RNE and any hardware NaN encoding", [premise], canonical(raw) == goal)


def parameter(ty, i):
    if ty.startswith("Vector<"):
        scalar, count = ty[7:-1].split(",")
        return [z.BitVec(f"p{i}_{j}", width(scalar)) for j in range(int(count))]
    return z.BitVec(f"p{i}", width(ty))


class Execution:
    def __init__(self, body, feature, enabled):
        self.args = [parameter(t, i) for i, t in enumerate(body["parameters"])]
        self.env = dict(enumerate(self.args))
        self.feature = feature
        self.enabled = enabled
        self.safe = []
        self.effects = []
        self.isa = []
        self.forms = []
        self.guards = []
        self.output = self.run(body["statements"])

    def expr(self, e):
        k = e["kind"]
        if k == "binding":
            return self.env[e["id"]]
        if k == "integer":
            return z.BitVecVal(int(e["value"]), width(e["ty"]))
        if k == "array_literal":
            return [self.expr(x) for x in e["elements"]]
        if k in ("vector_to_array", "vector_from_array", "simd_load"):
            if k == "simd_load":
                self.effects.append(("load", e["ty"], e["operand"]["id"]))
            return self.expr(e["operand"])
        if k == "index":
            xs, i = self.expr(e["base"]), self.expr(e["index"])
            self.safe.append(z.ULT(i, len(xs)))
            return pick(xs, i)
        if k in ("integer_conversion", "word_cast"):
            x = self.expr(e["operand"])
            n = width(e["target"])
            if k == "integer_conversion" and (e["source"], e["target"], e["mode"]) != ("u8", "usize", "proof"):
                raise ValueError(e)
            return size(x, n, e["source"].startswith("i"))
        if k == "bitwise_not":
            return ~self.expr(e["operand"])
        if k in ("word_shift", "dynamic_word_shift"):
            x = self.expr(e["operand"])
            s = e["count"] if k == "word_shift" else size(self.expr(e["count"]), x.size())
            self.safe.append(s < x.size() if isinstance(s, int) else z.ULT(s, x.size()))
            return x << s if e["left_shift"] else z.LShR(x, s)
        if k in ("asm_xmm_v128", "asm_reg_u32", "asm_xmm_u64"):
            op = e["template"].split()[0]
            feature = FEATURE.get(op, "sse2")
            if feature != "sse2" and (not self.enabled or feature != self.feature):
                raise ValueError("unguarded register")
            model = register(op, self.expr(e["dst"]), self.expr(e["src"]), self.safe)
            scalar = not isinstance(model, list)
            out = []
            for j, value in enumerate([model] if scalar else model):
                result = z.BitVec(f"write{len(self.forms)}_{j}", value.size())
                self.isa.append(result == value)
                out.append(result)
            self.forms.append((k, e["template"], feature))
            return out[0] if scalar else out
        a, b = self.expr(e["left"]), self.expr(e["right"])
        if k == "compare":
            return {"equal": a == b, "not_equal": a != b, "less": z.ULT(a, b), "greater": a > b}[e["operator"]]
        if k == "checked_arithmetic":
            if e["operator"] == "multiply":
                # Only signed I32 widened to I64. Check both extensions and
                # the signed product bound on the actual operands.
                self.safe += [v == size(bits(v, 0, 32), 64, True) for v in (a, b)]
                return a*b
            if e["operator"] == "subtract":
                self.safe.append(z.UGE(a, b))
                return a-b
            if e["operator"] == "add":
                self.safe.append(z.UGE(a+b, a))
                return a+b
        return {"bitwise_and": lambda: a & b, "bitwise_or": lambda: a | b,
                "bitwise_xor": lambda: a ^ b, "logical_and": lambda: z.And(a, b),
                "logical_or": lambda: z.Or(a, b)}[k]()

    def local(self, slot, v):
        if slot < len(self.args):
            raise ValueError("write outside local frame")
        self.env[slot] = v

    def branch(self, stmt):
        cond = stmt["condition"]
        if cond["kind"] == "cpu_supports":
            if cond["feature"] != self.feature:
                raise ValueError("wrong feature")
            self.guards.append(self.feature)
            return self.run(stmt["then_branch" if self.enabled else "else_branch"])
        # The closed value branches only select locals. Prove both sides
        # defined, even for short circuit operands.
        c = self.expr(cond)
        before = self.env.copy()
        for branch in ("then_branch", "else_branch"):
            self.env = before.copy()
            if self.run(stmt[branch]) is not None:
                raise ValueError("unexpected branch return")
            if branch == "then_branch":
                left = self.env
        self.env = {i: merge(c, left[i], v) for i, v in self.env.items() if i in left}

    def run(self, program):
        for s in program:
            k = s["kind"]
            if k in ("let", "temp_let"):
                self.local(s["id"], self.expr(s["initializer"]))
            elif k == "return":
                return self.expr(s["value"])
            elif k == "discard":
                v = s["value"]
                if v["kind"] != "simd_store":
                    raise ValueError(s)
                i = v["destination"]["id"]
                self.effects.append(("store", v["ty"], i))
                self.local(i, self.expr(v["value"]))
            elif k == "assign":
                p = s["place"]
                if p["kind"] == "element":
                    slot = p["base"]["id"]
                    index = self.expr(p["index"])
                    xs = self.env[slot]
                    self.safe.append(z.ULT(index, len(xs)))
                    self.local(slot, [z.If(index == j, self.expr(s["value"]), x) for j, x in enumerate(xs)])
                elif p["kind"] == "local":
                    self.local(p["id"], self.expr(s["value"]))
                else:
                    raise ValueError(p)
            elif k == "if":
                result = self.branch(s)
                if result is not None:
                    return result
            elif k == "for":
                for x in self.expr(s["iterator"]):
                    self.local(s["pattern"]["id"], x)
                    if self.run(s["body"]) is not None:
                        raise ValueError(s)
            elif k == "while":
                m = s["measure"]
                limit = self.expr(m["bound"]).as_long()
                if m["direction"] != "increment_to_bound" or limit > 32:
                    raise ValueError(m)
                for i in range(limit):
                    self.safe.extend([self.env[m["counter"]] == i, self.expr(s["condition"])])
                    if self.run(s["body"]) is not None:
                        raise ValueError(s)
                self.safe.append(z.Not(self.expr(s["condition"])))
            else:
                raise ValueError(k)
