"""Independently encode the exact archived generic vector comparisons."""

from hashlib import sha256
import json

from bootstrap_length_reference import CONTRACT


TRAP_SIGNATURE = "67794dc3f92b5bfd0be9780ae6796e04eeeb621090d64fa0551deba9965a8de3"


def digest(domain, value):
    encoded = json.dumps(value, sort_keys=True, separators=(",", ":")).encode()
    return sha256(domain.encode() + b"\0" + encoded).hexdigest()


def body_hashes():
    trap_interface = digest("llmlang-server-interface-v2", {
        "name": "builtin.trap",
        "public_contract_hash": CONTRACT,
        "function_signature_hash": TRAP_SIGNATURE,
    })
    trap = dict(package_slot="builtin", qualified_interface="builtin.trap",
                required_interface_hash=trap_interface, required_contract_hash=CONTRACT,
                function_signature_hash=TRAP_SIGNATURE)
    bodies = {
        "to_vec": dict(kind="generic_vector_clone", type_parameter=0, shared_clone_sequence=0,
                       on_push_failure=dict(kind="package_call", reference=trap)),
        "extend_from_slice": dict(kind="generic_vector_extend", type_parameter=0,
                                  exclusive_vector=0, shared_clone_sequence=1),
        "push_value": dict(kind="generic_vector_push", type_parameter=0,
                           exclusive_vector=0, moved_value=1),
    }
    return {name: digest("llmlang-semantic-ast/v1", dict(encoding_version=1, body=body))
            for name, body in bodies.items()}


if __name__ == "__main__":
    for name, body_hash in body_hashes().items():
        print(name, body_hash)
