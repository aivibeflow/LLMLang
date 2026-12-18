"""Encode the independent U018 reference for the historical prefix rewriter."""

from hashlib import sha256
import json

from bootstrap_decimal_reference import binding, compare, guard, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint

SLICE = "Sequence<U8>"
VECTOR = "Vector<U8>"
PROVIDERS = {
    "stdlib.to_vec": (
        "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f",
        "e4cba34dc9aac60b92da6b8798ad5d8a28b66dd19335857acf4d2ed1a7d1147f",
    ),
    "stdlib.extend_from_slice": (
        "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c",
        "1c868a1b9c782b1736a53640039707febbb1019c304390a71cac47c544fe0fb0",
    ),
    "stdlib.push_value": (
        "75b2cd30fae106516f98523cf2cdf25bd7cb979ce0a1737a66ac4f9585916f37",
        "ce24e1f1be9278e71215da70f87cd544b29f9f68b4fd8c489ec4af59b2e6f8b8",
    ),
}


def literal(data):
    return dict(kind="byte_string", length=len(data), bytes=list(data))


def package_call(name, *arguments):
    contract, generic = PROVIDERS[name]
    identity = dict(name=name, public_contract_hash=contract, function_signature_hash=generic)
    encoded = json.dumps(identity, sort_keys=True, separators=(",", ":")).encode()
    interface = sha256(b"llmlang-server-interface-v2\0" + encoded).hexdigest()
    reference = dict(package_slot="stdlib", qualified_interface=name, required_interface_hash=interface,
                     required_contract_hash=contract, function_signature_hash=generic)
    if name == "stdlib.to_vec":
        signature = dict(parameters=[SLICE], argument_roles=["shared"], result=VECTOR)
    elif name == "stdlib.push_value":
        signature = dict(parameters=["&mut " + VECTOR, "u8"], argument_roles=["exclusive", "value"], result="Unit")
    else:
        signature = dict(parameters=["&mut " + VECTOR, SLICE], argument_roles=["exclusive", "shared"], result="Unit")
    signature["type_arguments"] = ["u8"]
    return dict(kind="package_call", reference=reference, signature=signature, arguments=list(arguments))


def rewrite_hash():
    source, implementation, contract, prefix, width, output = map(binding, range(6))
    head = dict(kind="range_slice", base=source, start=integer(0), end=width)
    tail = dict(kind="range_slice", base=source, start=width)
    reject = logical("logical_or",
                     compare("less_or_equal", dict(kind="slice_len", operand=source), width),
                     compare("not_equal", head, prefix))
    return fingerprint(
        [SLICE, SLICE, SLICE], VECTOR,
        local(3, SLICE, literal(b"pub fn scalar")),
        local(4, "usize", dict(kind="slice_len", operand=prefix)),
        guard(reject, return_value(package_call("stdlib.to_vec", literal(b"")))),
        local(5, VECTOR, package_call("stdlib.to_vec", literal(b"fn pinned_"))),
        *(dict(kind="discard", value=package_call("stdlib.extend_from_slice", output, field))
          for field in (implementation, literal(b"_"), contract, tail)),
        return_value(output),
    )


if __name__ == "__main__":
    print("747fc026", rewrite_hash())
