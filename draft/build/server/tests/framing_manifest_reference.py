"""Independently encode the legacy framing dependency manifest comparison."""

from bootstrap_decimal_reference import binding, compare, guard, integer, local, logical, return_value
from bootstrap_length_reference import SLICE, fingerprint

PREFIX = (b'{"profile":"llmlang.spg.tables.v15","language_version":"2.5.8.1.1",'
          b'"language_component_registry_digest":"455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6",'
          b'"dependencies":')
TAILS = (
    (0, b'{"builtin":"0.4.32","stdlib":"0.9.41"}}\n'),
    (4, b'{"builtin":"0.4.32","stdlib":"0.9.42"}}\n'),
    (1, b'{}}\n'),
    (2, b'{"builtin":"0.4.32"}}\n'),
    (3, b'{"builtin":"0.4.32","syscalls":"39"}}\n'),
)


def byte_string(value):
    """Encode a literal without depending on its source escapes."""
    return {"kind": "byte_string", "length": len(value), "bytes": list(value)}


def body_hash():
    """Encode the length guard, shared suffix, profile order and default."""
    initial = binding(3)
    take = {"kind": "range_slice", "base": binding(0), "start": integer(0), "end": initial}
    tail = {"kind": "range_slice", "base": binding(0), "start": initial}
    fail = return_value({"kind": "bool", "value": False})
    return fingerprint(
        [SLICE, "u8"], "bool",
        local(2, SLICE, byte_string(PREFIX)),
        local(3, "usize", {"kind": "slice_len", "operand": binding(2)}),
        guard(logical("logical_or",
                      compare("less", {"kind": "slice_len", "operand": binding(0)}, initial),
                      compare("not_equal", take, binding(2))), fail),
        local(4, SLICE, tail),
        *(guard(compare("equal", binding(1), integer(profile, "u8")),
                return_value(compare("equal", binding(4), byte_string(value))))
          for profile, value in TAILS),
        fail,
    )


if __name__ == "__main__":
    print(body_hash())
