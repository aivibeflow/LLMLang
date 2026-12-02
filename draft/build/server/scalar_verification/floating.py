"""Bit-level floating-point proofs for the checked native source fragment."""

import ast
from bisect import bisect_left
from dataclasses import dataclass
from decimal import Decimal
import re
import time

import z3
from draft.build.server import run_timing
from .proof_cache import z3_toolchain


# SMT-LIB encodes the leading significand bit implicitly, even for F80.
IEEE = {"F16": (5, 11), "F32": (8, 24), "F64": (11, 53), "F80": (15, 64), "F8E5M2": (5, 3)}
WIDTHS = {kind: sum(fields) for kind, fields in IEEE.items()} | {"F8E4M3FN": 8}
SIGNED_WORDS = {f"I{width}": width for width in (8, 16, 32, 64)}
WORDS = SIGNED_WORDS | {f"U{width}": width for width in (8, 16, 32, 64)}
SMALL = {"F16", "F8E4M3FN", "F8E5M2"}
CANONICAL_NAN = {
    "F16": 0x7e00, "F80": (0x7fff << 63) | (1 << 62), "F8E4M3FN": 0x7f, "F8E5M2": 0x7e,
}
ALIASES = {"E4M3FN": "F8E4M3FN", "E5M2": "F8E5M2"}
COMPARISONS = {
    ast.Eq: "==", ast.NotEq: "!=", ast.Lt: "<", ast.LtE: "<=", ast.Gt: ">", ast.GtE: ">=",
}
BIT_OPERATORS = {ast.BitAnd: "&", ast.BitOr: "|", ast.BitXor: "^"}
ARITHMETIC = {"+": z3.fpAdd, "-": z3.fpSub, "*": z3.fpMul, "/": z3.fpDiv}
ARITHMETIC_OPERATORS = {ast.Add: "+", ast.Sub: "-", ast.Mult: "*", ast.Div: "/"}
RNE = z3.RNE()


class Unsupported(ValueError):
    """A construct outside the floating proof fragment."""


@dataclass(frozen=True)
class Value:
    kind: str
    bits: z3.ExprRef
    bit_observable: bool = True


@dataclass(frozen=True)
class Literal:
    spelling: str
    integer: bool
    source: bool = False


def bool_value(expression):
    return Value("Bool", expression)


def condition(value):
    if not isinstance(value, Value) or value.kind != "Bool":
        raise ValueError("expected a Bool predicate")
    return value.bits


def word(kind, number):
    width = WORDS[kind]
    limit = 1 << (width - (kind in SIGNED_WORDS))
    if not (-limit if kind in SIGNED_WORDS else 0) <= number < limit:
        raise ValueError(f"literal {number} is outside {kind}")
    return Value(kind, z3.BitVecVal(number, width))


def magnitude_bits(value):
    return value.bits & ((1 << (WIDTHS[value.kind] - 1)) - 1)


def sign_bit(value):
    index = WIDTHS[value.kind] - 1
    return z3.Extract(index, index, value.bits)


def is_nan(value):
    if value.kind not in WIDTHS:
        raise ValueError("expected a floating-point operand")
    if value.kind == "F8E4M3FN":
        return magnitude_bits(value) == 0x7f
    return z3.fpIsNaN(as_float(value))


def is_finite(value):
    if value.kind == "F8E4M3FN":
        return z3.Not(is_nan(value))
    if value.kind not in IEEE:
        raise ValueError("expected a floating-point operand")
    number = as_float(value)
    return z3.Not(z3.Or(z3.fpIsNaN(number), z3.fpIsInf(number)))


def as_float(value):
    if value.kind in IEEE:
        return z3.fpBVToFP(value.bits, z3.FPSort(*IEEE[value.kind]))
    if value.kind != "F8E4M3FN":
        raise ValueError("expected a floating-point operand")
    # OFP8 E4M3 uses the IEEE encodings up to 240 and repurposes seven
    # all-ones exponent encodings for 256 through 448.
    magnitude = magnitude_bits(value)
    decoded = z3.fpToFP(RNE, z3.fpBVToFP(magnitude, z3.FPSort(4, 4)), z3.Float64())
    for encoding in range(0x78, 0x7f):
        decoded = z3.If(magnitude == encoding,
                        z3.FPVal(256 + 32 * (encoding - 0x78), z3.Float64()), decoded)
    return z3.If(sign_bit(value) == 1, z3.fpNeg(decoded), decoded)


def widened(value, sort):
    number = as_float(value)
    return number if number.sort() == sort else z3.fpToFP(RNE, number, sort)


def encode_e4m3(number):
    magnitude = z3.fpAbs(number)
    constant = lambda value: z3.FPVal(value, magnitude.sort())
    encoding = z3.BitVecVal(0x78, 8)
    for upper in range(0x79, 0x7f):
        midpoint = constant(256 + 32 * (upper - 0x78) - 16)
        pass_midpoint = z3.fpGT(magnitude, midpoint)
        if upper % 2 == 0:
            pass_midpoint = z3.Or(pass_midpoint, z3.fpEQ(magnitude, midpoint))
        encoding = z3.If(pass_midpoint, z3.BitVecVal(upper, 8), encoding)
    ieee = z3.fpToIEEEBV(z3.fpToFP(RNE, magnitude, z3.FPSort(4, 4)))
    sign = z3.If(z3.fpIsNegative(number), z3.BitVecVal(0x80, 8), z3.BitVecVal(0, 8))
    magnitude_bits = z3.If(z3.fpLT(magnitude, constant(248)), ieee, encoding)
    return z3.If(z3.Or(z3.fpIsNaN(number), z3.fpGT(magnitude, constant(464))),
                 z3.BitVecVal(0x7f, 8), sign | magnitude_bits)


def decimal_literal(spelling, source=False):
    spelling = spelling.replace("_", "")
    parts = re.split(r"[eE]", spelling)
    if len(spelling) > 128 or (len(parts) == 2 and abs(int(parts[1])) > 5000):
        raise ValueError("floating-point literal exceeds the supported range")
    return Literal(spelling, False, source)


def literal_at(literal, kind):
    if kind in WORDS and literal.integer:
        return word(kind, int(literal.spelling))
    if kind in {"F32", "F64", "F80"}:
        parts = re.split(r"[eE]", literal.spelling)
        if kind != "F80" and len(parts) == 2 and abs(int(parts[1])) > 400:
            raise ValueError("floating-point literal exceeds the supported range")
        # Parse the decimal exactly before applying the operand format's
        # rounding. Handle negative zero separately from the rational zero.
        try:
            decimal = Decimal(literal.spelling)
            sort = z3.FPSort(*IEEE[kind])
            if decimal.is_zero():
                number = z3.fpMinusZero(sort) if decimal.is_signed() else z3.fpPlusZero(sort)
            else:
                number = z3.fpToFP(RNE, z3.RealVal(literal.spelling), sort)
        except (ValueError, ArithmeticError) as error:
            raise ValueError(f"invalid floating-point literal {literal.spelling!r}") from error
        if literal.source and z3.is_true(z3.simplify(z3.fpIsInf(number))):
            raise ValueError(f"literal {literal.spelling!r} is outside {kind}")
        return Value(kind, z3.fpToIEEEBV(number))
    raise ValueError("numeric literals need a matching unsigned word, F32, F64, or F80 operand")


def operands(left, right):
    if isinstance(left, Literal) and isinstance(right, Value):
        left = literal_at(left, right.kind)
    if isinstance(right, Literal) and isinstance(left, Value):
        right = literal_at(right, left.kind)
    if not isinstance(left, Value) or not isinstance(right, Value) or left.kind != right.kind:
        raise ValueError("operands must have the same type")
    return left, right


def binary(operator, left, right):
    left, right = operands(left, right)
    kind, a, b = left.kind, left.bits, right.bits
    if operator in {"&", "|", "^"} and kind in WORDS:
        return Value(kind, {"&": a.__and__, "|": a.__or__, "^": a.__xor__}[operator](b))
    if operator in {"and", "or"} and kind == "Bool":
        return bool_value({"and": z3.And, "or": z3.Or}[operator](a, b))
    if kind in WIDTHS:
        a, b = as_float(left), as_float(right)
        operations = {"==": z3.fpEQ, "!=": lambda x, y: z3.Not(z3.fpEQ(x, y)),
                      "<": z3.fpLT, "<=": z3.fpLEQ, ">": z3.fpGT, ">=": z3.fpGEQ}
    else:
        operations = {"==": lambda x, y: x == y, "!=": lambda x, y: x != y}
        if kind in SIGNED_WORDS:
            operations.update({"<": lambda x, y: x < y, "<=": lambda x, y: x <= y,
                               ">": lambda x, y: x > y, ">=": lambda x, y: x >= y})
        elif kind in WORDS:
            operations.update({"<": z3.ULT, "<=": z3.ULE, ">": z3.UGT, ">=": z3.UGE})
    if operator not in operations:
        raise ValueError(f"operator {operator!r} is unavailable on {kind}")
    return bool_value(operations[operator](a, b))


def encode(kind, number, nan_bits=None):
    if kind == "F8E4M3FN":
        return Value(kind, encode_e4m3(number))
    if number.sort() != z3.FPSort(*IEEE[kind]):
        number = z3.fpToFP(RNE, number, z3.FPSort(*IEEE[kind]))
    bit_observable = kind in CANONICAL_NAN or nan_bits is not None
    if nan_bits is None:
        # Native arithmetic NaN payloads are unspecified. Predicate arithmetic
        # compares numeric values only, so its placeholder NaN bits are hidden.
        encoding = CANONICAL_NAN.get(kind, 0x7fc00000 if kind == "F32" else 0x7ff8000000000000)
        nan_bits = z3.BitVecVal(encoding, WIDTHS[kind])
    return Value(kind, z3.If(z3.fpIsNaN(number), nan_bits, z3.fpToIEEEBV(number)), bit_observable)


def arithmetic(operator, left, right, allocate_nan=None):
    left, right = operands(left, right)
    kind = left.kind
    if kind not in WIDTHS:
        raise ValueError(f"floating-point arithmetic requires a float operand, got {kind}")
    # OFP8 E4M3 uses the native software implementation's binary64
    # intermediate. F16 and E5M2 use the IEEE result sort directly. Their
    # dyadic sums, differences and products fit in binary64, and division
    # cannot round across a destination midpoint (see native_small_float.rs).
    number = ARITHMETIC[operator](RNE, as_float(left), as_float(right))
    nan = allocate_nan(kind) if allocate_nan and kind not in CANONICAL_NAN else None
    return encode(kind, number, nan)


def e4m3_sqrt(value):
    # Positive magnitudes are integer multiples of 2^-9. Compare them
    # against the exact squared midpoints of consecutive output encodings.
    def units(bits):
        exponent, fraction = divmod(bits, 8)
        return (8 + fraction) << (exponent - 1) if exponent else fraction

    scale = 4 * 512
    midpoints = [(units(i - 1) + units(i)) ** 2 for i in range(1, 127)]
    rounded = []
    for encoding in range(127):
        scaled_input = units(encoding) * scale
        lower = bisect_left(midpoints, scaled_input)
        if lower < len(midpoints) and scaled_input == midpoints[lower] and lower % 2:
            lower += 1
        rounded.append(lower)
    rounded.append(CANONICAL_NAN["F8E4M3FN"])
    magnitude = z3.Extract(6, 0, value.bits)

    def lookup(start, values):
        if len(values) == 1:
            return z3.BitVecVal(values[0], 8)
        middle = len(values) // 2
        return z3.If(z3.ULT(magnitude, start + middle),
                     lookup(start, values[:middle]), lookup(start + middle, values[middle:]))

    return Value(value.kind, z3.If(magnitude == 0, value.bits, z3.If(
        sign_bit(value) == 1, z3.BitVecVal(0x7f, 8), lookup(0, rounded))))


def square_root(value, allocate_nan=None):
    if value.kind == "F8E4M3FN":
        return e4m3_sqrt(value)
    if value.kind not in IEEE:
        raise ValueError("sqrt expects a floating-point operand")
    nan = allocate_nan(value.kind) if allocate_nan and value.kind not in CANONICAL_NAN else None
    return encode(value.kind, z3.fpSqrt(RNE, as_float(value)), nan)


def negate(value):
    if isinstance(value, Literal):
        spelling = value.spelling[1:] if value.spelling.startswith("-") else "-" + value.spelling
        return Literal(spelling, value.integer, value.source)
    if value.kind not in WIDTHS:
        raise ValueError("negation requires a floating-point operand")
    return Value(value.kind, value.bits ^ (1 << (WIDTHS[value.kind] - 1)), value.bit_observable)


def bits(value):
    if value.kind not in WIDTHS:
        raise ValueError("bits expects a floating-point operand")
    if value.kind == "F80":
        raise ValueError("bits is unavailable for F80 because there is no U80 type")
    if not value.bit_observable:
        raise ValueError("bits cannot observe NaN payloads of computed F32/F64 expressions inside a predicate")
    return Value(f"U{WIDTHS[value.kind]}", value.bits)


def abs_bits(value):
    if value.kind not in WIDTHS:
        raise ValueError("abs expects a floating-point operand")
    return Value(value.kind, magnitude_bits(value), value.bit_observable)


def exact(left, right):
    sort = z3.FPSort(*IEEE["F80"]) if "F80" in (left.kind, right.kind) else z3.Float64()
    return bool_value(z3.And(is_finite(left), is_finite(right),
                             z3.fpEQ(widened(left, sort), widened(right, sort)),
                             sign_bit(left) == sign_bit(right)))


INTEGRAL_ROUNDING = {
    "trunc": z3.RTZ(), "floor": z3.RTN(), "ceil": z3.RTP(), "round_ties_even": RNE,
}


def round_integral(value, mode):
    rounded = encode(value.kind, z3.fpRoundToIntegral(mode, as_float(value)))
    return Value(value.kind, z3.If(is_finite(value), rounded.bits, value.bits))


def copy_sign(magnitude, sign):
    index = WIDTHS[magnitude.kind] - 1
    return Value(magnitude.kind, z3.Concat(sign_bit(sign), z3.Extract(index - 1, 0, magnitude.bits)))


def fits_integer(value, kind):
    if value.kind != "F80":
        raise ValueError("integer conversion predicate expects an F80 operand")
    number = as_float(value)
    signed = kind in SIGNED_WORDS
    limit = 1 << (WORDS[kind] - signed)
    lo = z3.FPVal(-limit if signed else 0, number.sort())
    hi = z3.FPVal(limit, number.sort())
    # The strict upper bound is a power of two and is exactly representable.
    return bool_value(z3.And(z3.fpGEQ(number, lo), z3.fpLT(number, hi),
                             z3.fpEQ(number, z3.fpRoundToIntegral(z3.RTZ(), number))))


PREDICATES = {
    "bits": (1, bits),
    "is_finite": (1, lambda value: bool_value(is_finite(value))),
    "is_nan": (1, lambda value: bool_value(is_nan(value))),
    "abs": (1, abs_bits),
    "exact": (2, exact),
    "sqrt": (1, square_root),
} | {f"fits_{kind.lower()}": (1, lambda value, kind=kind: fits_integer(value, kind)) for kind in WORDS}


def predicate(source, environment):
    if type(source) is bool:
        return z3.BoolVal(source)
    if not isinstance(source, str):
        raise ValueError("expected a floating-point predicate")
    try:
        tree = ast.parse(source, mode="eval")
    except SyntaxError as error:
        raise ValueError("invalid floating-point predicate syntax") from error

    def visit(node):
        match node:
            case ast.Name(id=name) if name in environment:
                return environment[name]
            case ast.Constant(value=value) if type(value) is bool:
                return bool_value(z3.BoolVal(value))
            case ast.Constant(value=value) if type(value) is int:
                return Literal(str(value), True)
            case ast.Constant(value=value) if type(value) is float:
                return decimal_literal(ast.get_source_segment(source, node))
            case ast.UnaryOp(op=ast.USub(), operand=inner):
                return negate(visit(inner))
            case ast.UnaryOp(op=ast.Not(), operand=inner):
                return bool_value(z3.Not(condition(visit(inner))))
            case ast.BoolOp(op=operator, values=terms):
                choose = z3.And if isinstance(operator, ast.And) else z3.Or
                return bool_value(choose(*(condition(visit(term)) for term in terms)))
            case ast.BinOp(left=left, op=operator, right=right) if type(operator) in BIT_OPERATORS:
                return binary(BIT_OPERATORS[type(operator)], visit(left), visit(right))
            case ast.BinOp(left=left, op=operator, right=right) if type(operator) in ARITHMETIC_OPERATORS:
                return arithmetic(ARITHMETIC_OPERATORS[type(operator)], visit(left), visit(right))
            case ast.Compare(left=left, ops=operators, comparators=right):
                values = [visit(node) for node in [left, *right]]
                if all(type(op) in COMPARISONS for op in operators):
                    return bool_value(z3.And(*(condition(binary(COMPARISONS[type(op)], a, b))
                                               for op, a, b in zip(operators, values, values[1:]))))
            case ast.Call(func=ast.Name(id=name), args=args, keywords=[]) if name in PREDICATES:
                arity, function = PREDICATES[name]
                values = [visit(arg) for arg in args]
                if len(values) == arity and all(isinstance(item, Value) for item in values):
                    return function(*values)
        raise ValueError(f"unsupported floating-point predicate near {ast.get_source_segment(source, node)!r}")

    return condition(visit(tree.body))


class Body:
    def __init__(self, functions, contracts, deadline):
        self.functions = functions
        self.contracts = contracts
        self.deadline = deadline
        self.active = []
        self.primitive_assumptions = set()
        self.preconditions = []
        self.constraints = []
        self.observations = []

    def invoke(self, implementation, required, arguments, path, site):
        if time.monotonic() >= self.deadline:
            raise TimeoutError("floating-point call expansion exceeded the verification deadline")
        function = self.functions.get(implementation)
        if function is None or implementation in self.active:
            raise Unsupported(f"unsupported or recursive floating-point call to {implementation}")
        signature = function["signature"]
        parameters = signature["parameters"]
        if len(parameters) != len(arguments):
            raise ValueError("floating-point call argument count does not match its signature")
        inputs = {param["name"]: typed(value, param["type"])
                  for param, value in zip(parameters, arguments)}
        site = dict(site, caller_impl_hash=self.active[-1], callee_impl_hash=implementation,
                    required_contract_hash=required)
        for contract in dict.fromkeys((required, function["provided_contract"])):
            if contract not in self.contracts:
                raise Unsupported(f"unresolved floating-point call contract {contract}")
            rules = self.contracts[contract]
            if any(rule["kind"] not in {"requires", "ensures"} for rule in rules):
                raise Unsupported("floating-point calls support requires and ensures rules")
            for rule, premise in clauses(rules, "requires", inputs):
                self.preconditions.append((path, premise, rule, inputs, site))
        return self.evaluate(implementation, inputs, path)

    def nan_bits(self, kind):
        # IEEE arithmetic and widening to a NaN have no portable sign or
        # payload guarantee. Keep the encoded result symbolic.
        raw = z3.FreshConst(z3.BitVecSort(WIDTHS[kind]), "nan")
        self.constraints.append(is_nan(Value(kind, raw)))
        return raw

    def expression(self, node, locals_, path):
        def evaluate(child, reachable=path):
            return self.expression(child, locals_, reachable)

        match node:
            case ["name", name] if name in locals_:
                return locals_[name]
            case ["bool", value]:
                return bool_value(z3.BoolVal(value))
            case ["integer", kind, value]:
                return word(kind, int(value)) if kind else Literal(value, True, True)
            case ["negate", ["integer", kind, value]] if kind in SIGNED_WORDS:
                return word(kind, -int(value))
            case ["float", kind, spelling]:
                literal = decimal_literal(spelling, source=True)
                return literal_at(literal, kind) if kind else literal
            case ["float_cast", kind, child] if kind in {"F32", "F64"}:
                value = evaluate(child)
                if not isinstance(value, Value) or value.kind not in {"F32", "F64"}:
                    raise Unsupported("floating casts require an F32 or F64 operand")
                if kind == value.kind:
                    return value
                return encode(kind, as_float(value), self.nan_bits(kind))
            case ["observe", site, child]:
                value = evaluate(child)
                if len(self.active) > 1:
                    site = dict(site, implementation_hash=self.active[-1])
                self.observations.append((site, path, value))
                return value
            case ["primitive", model, site]:
                outcome = model["outcome"]
                result_kind = self.functions[self.active[-1]]["signature"]["result"]
                if outcome["kind"] == "floating_square_root":
                    operation = "sqrt"
                    value = square_root(locals_[outcome["parameter"]], self.nan_bits)
                else:
                    operation = outcome["operation"]
                    method, _ = operation.rsplit("_", 1)
                    operand = locals_.get("value")
                    if method.startswith("from_") and operation.endswith("_f80") and operand.kind in WORDS:
                        convert = z3.fpSignedToFP if operand.kind in SIGNED_WORDS else z3.fpUnsignedToFP
                        value = encode("F80", convert(RNE, operand.bits, z3.FPSort(*IEEE["F80"])))
                    elif method.startswith("to_") and operation.endswith("_f80") and result_kind in WORDS:
                        convert = z3.fpToSBV if result_kind in SIGNED_WORDS else z3.fpToUBV
                        value = Value(result_kind, convert(z3.RTZ(), as_float(operand),
                                                          z3.BitVecSort(WORDS[result_kind])))
                    elif method == "copysign" and result_kind == "F80":
                        value = copy_sign(locals_["magnitude"], locals_["sign"])
                    elif method in INTEGRAL_ROUNDING and result_kind == "F80":
                        value = round_integral(operand, INTEGRAL_ROUNDING[method])
                    elif method == "from_bits":
                        value = Value(result_kind, operand.bits)
                    elif method == "to_bits":
                        value = bits(operand)
                    elif method == "abs":
                        if operand.kind in CANONICAL_NAN:
                            value = abs_bits(operand)
                        else:
                            value = encode(operand.kind, z3.fpAbs(as_float(operand)),
                                           self.nan_bits(operand.kind))
                    elif method in {"is_finite", "is_nan"}:
                        value = PREDICATES[method][1](operand)
                    elif operation.endswith("_f80") and method.startswith(("from_", "to_")):
                        nan = {"F32": 0x7fc00000, "F64": 0x7ff8000000000000}.get(result_kind)
                        payload = None if nan is None else z3.BitVecVal(nan, WIDTHS[result_kind])
                        value = encode(result_kind, as_float(operand), payload)
                    elif method in {"from_f32", "from_f64", "to_f32", "to_f64"}:
                        nan = self.nan_bits(result_kind) if result_kind not in SMALL else None
                        value = encode(result_kind, as_float(operand), nan)
                    else:
                        raise Unsupported(f"unmodeled builtin operation {operation}")
                self.primitive_assumptions.add(model["contract_hash"])
                if (operation == "sqrt" or operation.startswith(("from_f32_", "from_f64_"))
                        or operation.endswith("_f80") and value.kind in WIDTHS
                        and operation.startswith(("from_", "to_"))):
                    self.observations.append((
                        dict(site, operation=operation, implementation_hash=self.active[-1]), path, value,
                    ))
                return value
            case ["block", block]:
                return self.block(block, locals_, path)
            case ["if", test, yes, no]:
                taken = condition(evaluate(test))
                return merge(taken, evaluate(yes, z3.And(path, taken)),
                             evaluate(no, z3.And(path, z3.Not(taken))))
            case ["binary", operator, left, right]:
                first = evaluate(left)
                if operator in {"and", "or"}:
                    branch = condition(first)
                    right_path = z3.And(path, branch if operator == "and" else z3.Not(branch))
                    return binary(operator, first, evaluate(right, right_path))
                second = evaluate(right)
                if operator in ARITHMETIC:
                    return arithmetic(operator, first, second, self.nan_bits)
                return binary(operator, first, second)
            case ["negate", operand]:
                return negate(evaluate(operand))
            case ["not", operand]:
                value = evaluate(operand)
                if not isinstance(value, Value):
                    raise ValueError("negation requires a Bool or unsigned-word operand")
                if value.kind == "Bool":
                    return bool_value(z3.Not(value.bits))
                if value.kind in WORDS:
                    return Value(value.kind, ~value.bits)
            case ["direct_call", implementation, contract, args, site]:
                return self.invoke(implementation, contract, [evaluate(arg) for arg in args], path, site)
            case ["call", name, args, site] if name in self.functions[self.active[-1]]["named_calls"]:
                implementation, contract = self.functions[self.active[-1]]["named_calls"][name]
                return self.invoke(implementation, contract, [evaluate(arg) for arg in args], path, site)
        raise Unsupported("the source uses an expression outside the floating-point proof fragment")

    def block(self, body, inputs, path):
        statements, result = body
        locals_ = inputs.copy()
        early_returns = []
        for statement in statements:
            match statement:
                case ["let", name, annotation, initializer]:
                    value = self.expression(initializer, locals_, path)
                    if annotation is not None:
                        value = typed(value, ALIASES.get(annotation, annotation))
                    if isinstance(value, Literal):
                        raise ValueError(f"binding {name!r} needs a floating-point type annotation")
                    locals_[name] = value
                case ["guard", test, block]:
                    taken = condition(self.expression(test, locals_, path))
                    early_returns.append((taken, self.block(block, locals_, z3.And(path, taken))))
                    path = z3.And(path, z3.Not(taken))
                case ["discard", expression]:
                    self.expression(expression, locals_, path)
                case _:
                    raise Unsupported("unsupported floating-point statement")
        output = self.expression(result, locals_, path)
        for taken, value in reversed(early_returns):
            output = merge(taken, value, output)
        return output

    def evaluate(self, implementation, inputs, path):
        function = self.functions.get(implementation)
        if function is None or function["body"] is None:
            raise Unsupported("the source is outside the floating-point proof fragment")
        self.active.append(implementation)
        try:
            return typed(self.block(function["body"], inputs, path), function["signature"]["result"])
        finally:
            self.active.pop()

    def trace(self, model):
        evaluated = []
        for site, path, value in self.observations:
            if not z3.is_true(model.eval(path, model_completion=True)):
                continue
            encoded = describe_value(model, value)
            if z3.is_true(model.eval(is_nan(value), model_completion=True)):
                classification = "nan"
            elif z3.is_true(model.eval(is_finite(value), model_completion=True)):
                classification = "finite"
            else:
                classification = "infinite"
            evaluated.append(dict(site, **encoded, classification=classification))
        return evaluated


def merge(taken, yes, no):
    yes, no = operands(yes, no)
    return Value(yes.kind, z3.If(taken, yes.bits, no.bits))


def typed(value, kind):
    if isinstance(value, Literal):
        return literal_at(value, kind)
    if value.kind != kind:
        raise ValueError(f"expected {kind}, got {value.kind}")
    return value


def symbol(kind, name):
    if kind == "Bool":
        return bool_value(z3.Bool(name))
    width = WIDTHS[kind] if kind in WIDTHS else WORDS[kind]
    return Value(kind, z3.BitVec(name, width))


def clauses(rules, kind, environment):
    return [
        (rule, predicate(rule["predicate"], environment))
        for rule in rules if rule["kind"] == kind
    ]


def conjunction(clauses_):
    return z3.And(*(term for _, term in clauses_))


def describe_value(model, value):
    actual = model.eval(value.bits, model_completion=True)
    if value.kind == "Bool":
        return {"type": value.kind, "value": z3.is_true(actual)}
    width = WIDTHS[value.kind] if value.kind in WIDTHS else WORDS[value.kind]
    encoding = actual.as_long()
    if value.kind == "F80":
        exponent = (encoding >> 63) & 0x7fff
        significand = encoding & ((1 << 63) - 1)
        # Each canonical normal, infinity and NaN has the explicit integer bit set.
        encoding = ((encoding >> 63) << 64) | (bool(exponent) << 63) | significand
        width = 80
    return {"type": value.kind, "bits": f"0x{encoding:0{width // 4}x}"}


class ObservedModel:
    def __init__(self, expressions, values):
        self.values = {}
        for expression, value in zip(expressions, values, strict=True):
            if isinstance(value, bool):
                value = z3.BoolVal(value)
            else:
                base = 16 if value.startswith("#x") else 2
                value = z3.BitVecVal(int(value[2:], base), expression.size())
            self.values[expression.sexpr()] = value

    def eval(self, expression, *, model_completion):
        return self.values[expression.sexpr()]


def run_job(job, action, deadline, tools_runner=None, solver_profile=None):
    row = {field: job[field] for field in (
        "implementation_hash", "contract_hash", "provided_contract_hash", "kind",
    )}
    for optional in ("interface_hash", "caller_impl_hash", "callee_impl_hash"):
        if optional in job:
            row[optional] = job[optional]
    provided, required = job["provided_rules"], job["required_rules"]
    signature = job["signature"]
    inputs = {}
    for index, parameter in enumerate(signature["parameters"]):
        name = parameter["name"]
        if name == "result":
            raise ValueError("result is reserved for floating-point postconditions")
        inputs[name] = symbol(parameter["type"], f"input_{index}")
    result_kind = signature["result"]
    output = symbol(result_kind, "result")
    environment = dict(inputs, result=output)
    provided_domain = conjunction(clauses(provided, "requires", inputs))
    required_domain = conjunction(clauses(required, "requires", inputs))
    provided_guarantees = clauses(provided, "ensures", environment)
    required_guarantees = clauses(required, "ensures", environment)
    if action == "validate":
        return None

    try:
        if any(rule["kind"] not in {"requires", "ensures"} for rule in provided + required):
            raise Unsupported("floating-point proofs support requires and ensures rules")
        body = Body(job.get("functions", {}), job.get("contracts", {}), deadline)
        checks_body = job["kind"] in {"body_conformance", "callee_precondition"}
        if checks_body:
            output = body.evaluate(job["implementation_hash"], inputs, z3.BoolVal(True))
            if body.primitive_assumptions:
                row["primitive_assumptions"] = sorted(body.primitive_assumptions)
        if job["kind"] == "body_conformance":
            provided_guarantees = clauses(provided, "ensures", dict(inputs, result=output))
    except (Unsupported, ValueError) as error:
        return dict(row, status="UNSUPPORTED", diagnostic=str(error))
    except (TimeoutError, RecursionError) as error:
        return dict(row, status="UNKNOWN", diagnostic=str(error))

    def query(*terms, observe=()):
        remaining = int((deadline - time.monotonic()) * 1000)
        if remaining <= 0:
            return z3.unknown, "floating-point verification deadline exceeded"
        solver = z3.Solver()
        solver.set(timeout=min(remaining, 5000))
        solver.add(*body.constraints, *terms)
        if tools_runner is not None:
            expressions = []
            symbols = []
            by_expression = {}
            for expression in observe:
                key = expression.sexpr()
                if key not in by_expression:
                    alias = z3.Const(f"llmlang_model_{len(expressions)}", expression.sort())
                    by_expression[key] = alias
                    expressions.append(expression)
                    symbols.append(alias.sexpr())
                    solver.add(alias == expression)
            result = tools_runner(
                "smt", assertions=solver.sexpr(), symbols=symbols,
                timeout_ms=min(remaining, 5000), profile=solver_profile,
            )
            if result["status"] == "sat":
                return z3.sat, ObservedModel(expressions, result["values"])
            if result["status"] == "unsat":
                return z3.unsat, None
            if result["status"] == "unknown":
                return z3.unknown, result["reason"]
            raise ValueError("the Rust solver returned an invalid SMT verdict")
        with run_timing.step("solver", "Z3"):
            status = solver.check()
        if status == z3.unknown:
            return status, solver.reason_unknown()
        return status, solver.model() if status == z3.sat else None

    domains = [("provided", provided_domain, job["provided_contract_hash"])]
    if not checks_body and job["contract_hash"] != job["provided_contract_hash"]:
        domains.append(("required", required_domain, job["contract_hash"]))
    for domain, formula, contract_hash in domains:
        status, detail = query(formula)
        if status == z3.unknown:
            return dict(row, status="UNKNOWN", diagnostic=detail)
        if status == z3.unsat:
            return dict(row, status="REJECTED", contract_hash=contract_hash, failed="empty-domain",
                        diagnostic=f"the {domain} contract has no admissible inputs")

    def prove(assumptions, guarantee, failure, values, rule=None, call=None):
        observed = [value.bits for value in values.values()]
        for _, path, value in body.observations:
            observed.extend((path, value.bits, is_nan(value), is_finite(value)))
        if call is not None:
            observed.extend(value.bits for value in call[1].values())
        status, detail = query(assumptions, z3.Not(guarantee), observe=observed)
        if status == z3.unknown:
            return dict(row, status="UNKNOWN", diagnostic=detail)
        if status == z3.sat:
            evidence = dict(row, status="REJECTED", failed=failure, counterexample={
                name: describe_value(detail, value) for name, value in values.items()
            })
            if body.observations:
                evidence["intermediates"] = body.trace(detail)
            if rule is not None:
                evidence.update(rule_hash=rule["rule_hash"], predicate=rule["predicate"])
            if call is not None:
                site, arguments = call
                evidence["call"] = dict(site, contract_hash=rule["contract_hash"], arguments={
                    name: describe_value(detail, value) for name, value in arguments.items()
                })
            return evidence
        return None

    if checks_body:
        obligations = body.preconditions
        if job["kind"] == "callee_precondition":
            obligations = [
                (path, premise, rule, arguments, site)
                for path, premise, rule, arguments, site in obligations
                if site["caller_impl_hash"] == row["implementation_hash"]
                and site["callee_impl_hash"] == row["callee_impl_hash"]
                and rule["contract_hash"] == row["contract_hash"]
            ]
            if not obligations:
                return dict(row, status="UNSUPPORTED", diagnostic="unresolved floating-point call site")
        for path, premise, rule, arguments, site in obligations:
            failed = prove(z3.And(provided_domain, path), premise, "callee-precondition",
                           inputs, rule, (site, arguments))
            if failed:
                return failed
        if job["kind"] == "callee_precondition":
            return dict(row, status="VERIFIED")
        for rule, guarantee in provided_guarantees:
            failed = prove(provided_domain, guarantee, "body-postcondition",
                           dict(inputs, result=output), rule)
            if failed:
                return failed
    else:
        failed = prove(required_domain, provided_domain, "provider-precondition", inputs)
        if failed:
            return failed
        assumptions = z3.And(required_domain, conjunction(provided_guarantees))
        for rule, guarantee in required_guarantees:
            failed = prove(assumptions, guarantee, "provider-guarantee",
                           dict(inputs, result=output), rule)
            if failed:
                return failed
    return dict(row, status="VERIFIED")


def run(jobs, action, cache=None, tools_runner=None, solver_profile=None):
    toolchain = z3_toolchain(z3) if cache is not None and action == "verify" else None
    if tools_runner is not None and toolchain is not None:
        native = solver_profile["fingerprint"]
        toolchain = [toolchain, native] if native is not None else None
    deadline = time.monotonic() + 30
    checks = []
    for job in jobs:
        key = cache.key("floating", toolchain, job) if toolchain is not None else None
        previous = cache.read(key) if key is not None else None
        if previous is not None and previous.get("status") == "VERIFIED":
            checks.append(dict(previous, reused=True))
            continue
        try:
            result = run_job(job, action, deadline, tools_runner, solver_profile)
        except (ValueError, z3.Z3Exception) as error:
            raise ValueError(
                f"floating contract {job['contract_hash']} on {job['implementation_hash']}: {error}"
            ) from error
        if result is not None:
            checks.append(result)
            if key is not None and result["status"] == "VERIFIED" and not result.get("primitive_assumptions"):
                cache.save(key, result)
    return checks
