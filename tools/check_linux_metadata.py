"""Recompute the two Linux stat wrapper identities, primitive edges and scoped copy premises."""

from check_syscall_projections import (
    PACKAGES,
    ROOT,
    active_signature_hash,
    boundary_rows,
    call_obligation,
    canonical_identity,
    digest,
    function_contract,
    interface_hash,
    load_registry,
    read,
    semantic_identity,
    unique,
)

REPORT = ROOT / "draft/reports/implementation-073-075-linux-metadata-review.json"


def review():
    package = PACKAGES / "syscalls"
    manifest = read(package / "manifest.json")
    registry = load_registry()
    builtin = read(REPORT.with_name("implementation-073-075-linux-lseek-review.json"))["builtin"]
    contract = function_contract(manifest, [])
    functions = unique((row["implHash"], row) for row in read(package / "functions.json"))
    signatures = unique(
        (row["functionSignatureHash"], row["functionSignatureContent"])
        for row in read(package / "function_signatures.json")
    )
    call = {
        "package_slot": "builtin",
        "qualified_interface": "builtin.syscall",
        "required_interface_hash": interface_hash("builtin.syscall", contract, builtin["signature_hash"]),
        "required_contract_hash": contract,
        "function_signature_hash": builtin["signature_hash"],
    }
    catalog = dict(registry, legacy_builtin_implementations={}, wrappers={})
    wrappers = {}
    for number, name, arg, kind in [(4, "stat", "filename", "CString"), (5, "fstat", "fd", "U32")]:
        ((pin, entry),) = ((k, v) for k, v in registry["wrappers"].items() if v.get("syscall") == name)
        archived = functions[pin]
        params = f"({arg}: {kind}, statbuf: MutPtr<stat>)"
        if (
            entry["state"] != "recorded"
            or entry["number"] != number
            or entry["effects"] != ["modify_user_buffer", "observe_file_metadata"]
            or entry["outcome"]
            != {"kind": "value_range", "min_success": 0, "max_success": 0, "can_fail": True, "meaning": "status"}
            or signatures[archived["functionSignatureHash"]] != params + " -> AbiResult"
            or archived["canonicalBody"] != f"{{\n    builtin::syscall({number}, {arg}, statbuf)\n}}"
            or entry["provided_contract_hash"] != contract
            or archived["providedContractHash"] != contract
            or (archived["arch"], archived["os"]) != ("x86_64", "linux")
        ):
            raise ValueError(f"{name}: changed metadata boundary")
        signature = params + " -> I64"
        signature_hash = active_signature_hash(manifest, signature)
        function = dict(archived, functionSignatureHash=signature_hash)
        first = (
            {"kind": "c_string", "parameter": 0, "nullable": False}
            if number == 4
            else {"kind": "integer", "parameter": 0, "source": "u32"}
        )
        projection = {
            "call": call,
            "number_operand": number,
            "transfer": {"kind": "return"},
            "words": [
                first,
                {"kind": "pointer", "mutable": True, "nullable": False, "parameter": 1, "pointee": "stat"},
            ]
            + [{"kind": "zero"}] * 4,
        }
        comparison = canonical_identity(function, projection)
        operands = [
            "word",
            "c_string_address" if number == 4 else "zero_extend_u32",
            "stat_output_address",
            *(["word"] * 4),
        ]
        ordinary = {
            "encoding_version": 1,
            "body": {
                "parameters": ["ScopedCString" if number == 4 else "u32", "ScopedStatOutput"],
                "result": "i64",
                "statements": [
                    {
                        "kind": "return",
                        "value": {
                            "kind": "package_call",
                            "reference": call,
                            "signature": {"abi_operands": [{"kind": word} for word in operands], "result": "i64"},
                            "arguments": [
                                {"kind": "integer", "ty": "usize", "value": str(number)},
                                {"kind": "binding", "id": 0},
                                {"kind": "binding", "id": 1},
                            ]
                            + [{"kind": "integer", "ty": "usize", "value": "0"}] * 4,
                        },
                    }
                ],
            },
        }
        identity = semantic_identity(function, ordinary)
        edge = call_obligation(
            manifest,
            identity["impl_hash"],
            contract,
            builtin["impl_hash"],
            contract,
            archived,
            builtin["binding"],
            provider_inputs_hash=builtin["provider_inputs_hash"],
        )
        catalog["wrappers"][comparison["impl_hash"]] = dict(
            entry, primitive_implementation_hash=builtin["impl_hash"]
        )
        wrappers[name] = {
            "source_implementation": pin,
            "signature": signature,
            "signature_hash": signature_hash,
            "interface_hash": interface_hash("syscalls." + name, contract, signature_hash),
            "provided_contract_hash": contract,
            "comparison": comparison,
            "ordinary": {**identity, "canonical_ast": ordinary, "primitive_obligation": edge},
        }
    return {
        "schema": "llmlang-linux-metadata-review/v1",
        "target": "linux-x86_64",
        "status": "candidate",
        "builtin": builtin,
        "wrappers": wrappers,
        "frame": {
            "output_parameter": 1,
            "exclusive": True,
            "offset": 0,
            "bytes": 144,
            "alignment": 8,
            "layout_hash": "68367ac96f43012661292c3326aee71c5bb4b6d3fbec2afdcb09dc17363e2df2",
            "mode": {"status": 0, "offset": 24, "bytes": 4},
            "on_error": "unspecified",
        },
        "catalog": {"digest": digest(catalog), "contract_rules": boundary_rows(manifest, catalog)},
    }


if __name__ == "__main__":
    packet = review()
    if packet != read(REPORT):
        raise SystemExit("metadata review differs from the exact source, ABI, primitive edges or catalog")
    print("Linux metadata catalog", packet["catalog"]["digest"], "review", digest(packet))
