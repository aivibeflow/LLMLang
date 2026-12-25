"""Encode the archived framing identity comparison independently of Rust."""

from hashlib import sha256
import json

from bootstrap_length_reference import CONTRACT
from bootstrap_prefix_reference import PROVIDERS

IDENTITY = "ac8883388387438586d43ffdf1d6ab50231e77fefd8ca85e1fad7252c553d65c"
DIGEST = "b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9"
VECTORS = {
    "stdlib.to_vec": "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832",
    "stdlib.extend_from_slice": "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1",
    "stdlib.push_value": "9ec49a7e4d5c1fc2c79604042ec41ba723a9532a66b01eb0d360fc1accaa23b5",
}


def identity_body_hash():
    body = dict(
        kind="framing_identity_archive_comparison",
        signature="(domain: ByteSlice, material: ByteSlice) -> ByteVec",
        vectors=[dict(name=name, impl_hash=pin, required_contract_hash=PROVIDERS[name][0])
                 for name, pin in VECTORS.items()],
        input=[dict(clone="domain"), dict(append=[0, *b"2.5.8.1.1", 0]), dict(append="material")],
        digest=dict(element="u8", extent=32, fill=0),
        call=dict(reference=dict(impl_hash=DIGEST, required_contract_hash=CONTRACT),
                  arguments=["shared_entire_input", "exclusive_entire_digest"]),
        on_false="return_new_empty_vector",
        on_true=dict(initial="new_empty_vector", alphabet=list(b"0123456789abcdef"),
                     for_each_digest_byte=dict(start=0, end_exclusive=32, step=1,
                                               push_indices=[dict(shift_right=4), dict(bit_and=15)]),
                     **{"return": "owned_output"}),
    )
    encoded = json.dumps(dict(encoding_version=1, body=body), sort_keys=True, separators=(",", ":")).encode()
    return sha256(b"llmlang-semantic-ast/v1\0" + encoded).hexdigest()


if __name__ == "__main__":
    print(IDENTITY, identity_body_hash())
