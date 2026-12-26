"""Encode the archived checked stride and signed reader calls in the frame scan."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, integer, local, logical, return_value
from bootstrap_length_reference import CONTRACT, SLICE, fingerprint
from bootstrap_projector_reference import store
from framing_type_reference import direct

STRIDE = "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139"
READ = "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c"


def body_hash():
    """Preserve count guards, the checked stride arm and the exact input end."""
    source, count, cursor, end, result, offset, last = map(binding, range(7))
    outcome_slot = 1 << 31

    def signed(value):
        return integer(value, "i32")

    def reject(condition):
        return guard(condition, return_value(signed(0)))

    def out_of_range(value, low, high):
        return logical("logical_or", compare("less", value, signed(low)),
                       compare("greater", value, signed(high)))

    def call_read(at):
        return direct(READ, "i32", [SLICE, "i32"], ["shared", "value"], source, at)

    checked_stride = dict(kind="direct_call", arguments=[cursor],
                          reference=dict(impl_hash=STRIDE, required_contract_hash=CONTRACT),
                          signature=dict(checked_scalar=dict(parameters=["i32"], result="i32")))
    return fingerprint(
        [SLICE, "i32"], "i32",
        reject(out_of_range(count, 1, 256)), local(2, "i32", signed(0)), local(3, "i32", signed(4)),
        dict(kind="while", condition=compare("less", cursor, count),
             measure=dict(counter=2, bound=count, direction="increment_to_bound"), body=[
                 dict(kind="match", scrutinee=checked_stride, arms=[
                     dict(pattern=dict(kind="ok", payload=dict(kind="binding", id=4)),
                          statements=[dict(kind="temp_let", id=outcome_slot, ty="i32", initializer=result)]),
                     dict(pattern=dict(kind="err", payload=dict(kind="wildcard")),
                          statements=[return_value(signed(0))]),
                 ]),
                 local(5, "i32", binding(outcome_slot)), reject(out_of_range(offset, 0, 1279)),
                 local(6, "i32", arithmetic("add", offset, signed(4))),
                 reject(compare("less", call_read(last), signed(0))),
                 store(3, arithmetic("add", last, signed(1))),
                 store(2, arithmetic("add", cursor, signed(1))),
             ]),
        reject(compare("greater_or_equal", call_read(end), signed(0))), return_value(signed(1)),
    )


if __name__ == "__main__":
    print(body_hash())
