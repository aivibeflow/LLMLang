"""Exact parser lemmas, recomputed on isolated and maintained selections."""

from bootstrap_stock_launcher_process_e2e import session
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import apply, public_function

# In authoring order. Only local direct calls qualify.
PARSER = {
    "field_end": (),
    "scan": (),
    "quoted_pin": ("scan",),
    "read_decimal": ("scan",),
    "operator": ("scan",),
    "binary": ("scan", "operator"),
    "operand_guard": ("scan",),
    "call_operands": ("scan", "quoted_pin", "operator"),
}


def parser_checks(report, rows, table):
    result = {}
    for c in report["sequence_checks"]:
        if c["kind"] != "checked_parser_source":
            continue
        name = c["role"]
        assert name not in result and c["status"] == "VERIFIED"
        row = rows[name]
        pin = row["implementation"]
        assert c["implementation_hash"] == pin and c["body_hash"] == row["body"]
        assert c["function_signature_hash"] == table["functions"][pin]["functionSignatureHash"]
        assert c["contract_hash"] == row["contract"]
        assert (
            c["scope"]
            == "valid typed slices with input length < USize::MAX (representable rejection sentinel)"
        )
        assert c["providers"] == [
            dict(
                binding=None,
                callee_impl_hash=rows[provider]["implementation"],
                required_contract_hash=rows[provider]["contract"],
            )
            for provider in PARSER[name]
        ]
        result[name] = {k: v for k, v in c.items() if k not in ("solver", "solver_check")}
    assert result.keys() == PARSER.keys()
    assert len({c["query_digest"] for c in result.values()}) == 8
    return result


def parser_replay(server, work, backend, rows, table):
    name = "parsecheck"
    path = work / ("parse-" + backend)

    def operations(role, before=None, after=None):
        row = table["functions"][rows[role]["implementation"]]
        body = row["canonicalBody"]
        sig = table["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
        if before:
            assert before in body
            body = body.replace(before, after)
            role = "bad" + role
        return [dict(op="put_contract", id="plain", rules=[]), *public_function(name, role, sig, body)]

    with session(server, path, backend) as c:
        ws = create(c, name)
        for role in PARSER:
            ws = apply(c, ws, role, operations(role))
            assert ws["identities"][role] == rows[role]["implementation"]
        cold = verify(c, ws)
        warm = verify(c, ws)
        assert cold["cache_stats"]["direct_z3_checks_started"] == 8
        assert warm["cache_stats"]["direct_z3_checks_started"] == 0
        assert warm["cache_stats"]["verdicts"] == dict(hits=8, misses=0)
        assert cold["report"]["report"]["no_behavioral_obligations"] == []
        evidence = parser_checks(cold["report"]["report"], rows, table)
        assert evidence == parser_checks(warm["report"]["report"], rows, table)
        pub = publish(c, ws)
        assert pub["version_hash"] == "319e5d98e54c777d691b6b97eb51b94c4a4d69337191f76ab934883a505f1a83"
    with session(server, path, backend) as c:
        ws = open_workspace(c, name)
        assert set(package_tables(c, name)["functions"]) == {rows[k]["implementation"] for k in PARSER}
        for i, args in enumerate(
            [
                ("field_end", "<< 16", "<< 15"),
                ("scan", "128 ..=", "129 ..="),
                ("quoted_pin", "< 65", "< 64"),
                ("read_decimal", ">> 24", ">> 16"),
                ("operator", "b'+'", "b'-'"),
                ("binary", 'b"right"', 'b"left"'),
                ("operand_guard", "slot < 4", "slot < 5"),
                ("call_operands", "result [2]", "result [1]"),
                ("binary", rows["operator"]["implementation"], rows["field_end"]["implementation"]),
                ("read_decimal", rows["scan"]["contract"], "0" * 64),
            ]
        ):
            err = apply(c, ws, "changed" + str(i), operations(*args), succeeds=False)
            assert err["code"] == "ValidationFailed", err
        again = verify(c, ws)
        assert parser_checks(again["report"]["report"], rows, table) == evidence
        assert again["cache_stats"]["verdicts"] == dict(hits=8, misses=0)
    stale_cache(server, path, backend, rows, table, evidence)
    return evidence


def stale_cache(server, path, backend, rows, table, evidence):
    # The isolated package has exactly one local receipt per query. Even
    # the same VERIFIED payload from another implementation is a miss.
    files = sorted((path / "proof-cache").iterdir())
    receipts = [r.read_bytes() for r in files]
    assert len(set(receipts)) == len(files) == len(PARSER)
    for path_to_receipt, wrong in zip(files, receipts[1:] + receipts[:1], strict=True):
        path_to_receipt.write_bytes(wrong)
    with session(server, path, backend) as c:
        ws = open_workspace(c, "parsecheck")
        fresh = verify(c, ws)
        assert fresh["cache_stats"]["verdicts"] == dict(hits=0, misses=8)
        assert fresh["cache_stats"]["direct_z3_checks_started"] == 8
        assert parser_checks(fresh["report"]["report"], rows, table) == evidence


def native_parser(work, owned, selection):
    """Use individual sealed members of the prior output. Never re-render a helper."""
    from bootstrap_callable_body_e2e import ERROR_ABI, build
    from current_compiler_selfbuild import FIXTURE, digest, run
    from bootstrap_stock_launcher_process_e2e import COMPILER
    import json
    from pathlib import Path

    fixture = json.loads(FIXTURE.read_bytes())
    source = owned.read_bytes()
    assert digest(source) == fixture["owned"] == selection["emitted"]
    parts = [ERROR_ABI]
    for role in PARSER:
        symbol = "llmlang_source_" + selection["rows"][role]["implementation"]
        start = source.index(("pub fn " + symbol).encode())
        end = source.index(b"pub fn llmlang_source_", start + 1)
        part = source[start:end]
        assert digest(part) == fixture["members"][COMPILER + "." + role]
        parts.extend((part, f"use {symbol} as owned_{role};".encode()))
    driver = Path(__file__).with_name("fixtures") / "compiler_parser_oracle.rs"
    exe = build(work, "parser-oracle", b"\n".join(parts + [driver.read_bytes()]), 0)
    print(run([exe], work).decode().strip())
