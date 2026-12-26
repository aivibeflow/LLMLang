"""Decision and write-request evidence on the selected Linux bootstrap graph."""

from pathlib import Path
import re

from current_compiler_parser import PARSER

# Exact incoming callers of scoped, local lemmas. None exports a postcondition.
EMISSION = {
    "authenticated_source": None,
    "command_dispatch": "main",
    "command_full": "command_dispatch",
    "command_leaf": "command_full",
    "command_multi": "command_dispatch",
    "emit_join": "row_projector",
    "emit_offset": "row_projector",
    "emit_read": "row_projector",
    "emit_validator": "row_projector",
    "guard_dispatch": "main",
    "guard_rewrite": "guard_dispatch",
    "project_call": "main",
    "rewrite_launcher": "row_projector",
    "rewrite_prefix": "main",
    "rewrite_renderer": "row_projector",
    "row_projector": "main",
}


def emission_checks(report, rows, table):
    result = {}
    for c in report["sequence_checks"]:
        if c["kind"] != "checked_emission_step":
            continue
        role = c["role"]
        row = rows[role]
        assert role not in result and c["status"] == "VERIFIED", c
        pin = row["implementation"]
        impl = table["functions"][pin]
        assert (impl["arch"], impl["os"]) == ("x86_64", "linux")
        assert c["implementation_hash"] == pin and c["body_hash"] == row["body"]
        assert c["contract_hash"] == row["contract"]
        assert c["function_signature_hash"] == impl["functionSignatureHash"]
        assert c["scope"].startswith("local typed decision or requested append trace only")
        result[role] = {k: v for k, v in c.items() if k not in ("solver", "solver_check")}
    assert result.keys() == EMISSION.keys()
    assert len({c["query_digest"] for c in result.values()}) == len(result)
    return result


def native_emission(work, owned, selection):
    """Link only digest-checked functions from the original emission."""
    import json
    from bootstrap_callable_body_e2e import ERROR_ABI, VECTOR_RUNTIME, build
    from current_compiler_selfbuild import FIXTURE, digest, run
    from bootstrap_stock_launcher_process_e2e import COMPILER

    archive_inputs(work)
    fixture = json.loads(FIXTURE.read_bytes())
    source = owned.read_bytes()
    assert digest(source) == fixture["owned"] == selection["emitted"]
    parts = [ERROR_ABI, VECTOR_RUNTIME]
    for role in (*PARSER, *EMISSION):
        symbol = "llmlang_source_" + selection["rows"][role]["implementation"]
        # The launcher itself contains byte literals with function headers.
        # Only a complete member matching the sealed digest is eligible.
        candidates = []
        for m in re.finditer(("pub fn " + symbol).encode(), source):
            start = m.start()
            end = source.index(b"pub fn llmlang_source_", start + 1)
            part = source[start:end]
            if digest(part) == fixture["members"][COMPILER + "." + role]:
                candidates.append(part)
        (part,) = candidates
        parts.extend((part, f"use {symbol} as owned_{role};".encode()))
    driver = Path(__file__).with_name("fixtures") / "compiler_emission_oracle.rs"
    exe = build(work, "emission-oracle", b"\n".join(parts + [driver.read_bytes()]), 0)
    result = run([exe], work).decode().strip()
    assert result == "7151 emission comparisons", result
    print(result)


def archive_inputs(work):
    """Sealed historical rows are byte inputs only. Never compile returned text."""
    import json
    from current_compiler_selfbuild import digest
    from current_compiler_catalog_e2e import VERSIONS

    root = Path(__file__).with_name("fixtures") / "bootstrap_rust_compiller"

    def rows(name, pin):
        data = (root / (name + ".json")).read_bytes()
        assert digest(data) == pin
        return json.loads(data)

    signatures = {
        s["functionSignatureHash"]: s["functionSignatureContent"]
        for s in rows(
            "function_signatures", "7fd605be8913a77cf64808e65e7f2ce9051455c5537cb7cff991073c4b852375"
        )
    }
    inputs = bytearray()
    for row in rows("functions", "78cd654d0a141cdd00654cd9d0d4e471d674324a789708e8042b443d9eb9c443"):
        sig = row["functionSignatureHash"]
        for value in (
            row["implHash"],
            row["canonicalBody"],
            row["providedContractHash"],
            sig,
            row["arch"],
            row["os"],
            sig,
            signatures[sig],
        ):
            data = value.encode()
            inputs.extend(len(data).to_bytes(4, "little"))
            inputs.extend(data)
        if row["implHash"] == "8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4":
            body = row["canonicalBody"]
            links = dict.fromkeys(re.findall(r'call\("([0-9a-f]{64})", "([0-9a-f]{64})"', body))
            assert len(links) == 4
            (work / "validator-input").write_bytes(body.encode())
            (work / "validator-links").write_bytes("".join(i + c for i, c in links).encode())
    (work / "command-inputs").write_bytes(inputs)
    (work / "command-links").write_bytes((VERSIONS["builtin"] + VERSIONS["stdlib"]).encode())
