"""Named postconditions keyed by the unambiguous source prefixes in this fixture.

The active transition rules also require the original refusal boundaries.
Use the old refusal-only contracts separately for negative controls.
"""

RULES = {
    "4ed2": "selected_record_writes()",
    "2285": "bundle_iteration_status()",
    "29f9": "frame_header_le()",
    "a4a6": "lower_hex_key()",
    "d164": "identifier_bytes()",
    "39f1": "signature_search()",
    "a80b": "utf8_bytes()",
    "9923": "ordering_trit(result)",
    "987d": "concat_bytes(arg0, arg1)",
    "2746": "spg_content_bytes(arg0, arg1)",
    "4c2f": "decimal_bytes()",
    "8506": "json_string_bytes()",
    "0fbb": "clause_json()",
    "511e": "syscall_declaration_json()",
    "6ec7": "outcome_json()",
    "8004": "abi_entry_json()",
    "877d": "trap_action_json()",
    "9702": "syscall_json()",
    "a81e": "sourced_text_json()",
    "e2c7": "command_declaration_json()",
    "f3e6": "boundary_json()",
    "f899": "syscall_wrapper_json()",
    "3c7d": "bundle_catalog()",
    "445c": "type_token_json()",
    "fec6": "recognize_structure_json()",
    "c1d6": "certificate_json()",
    "c9fc": "json_key_value()",
    "7836": "content_identity()",
    "af32": "signature_identity()",
    "ac88": "content_hex()",
    "3043": "structure_shape()",
    "01cc": "field_location_le()",
    "1d23": "matches_sha256()",
    "46bd": "ordered_index_entries()",
    "4999": "wire_field()",
    "4e81": "recognize_enum_json()",
    "51a0": "label_cursor()",
    "55e7": "low_seven_bit_groups()",
    "5afd": "length_delimited_fields()",
    "6a0f": "matches_hex_digest()",
    "8656": "snapshot_labels()",
    "8d26": "package_profile()",
    "9e61": "consume_index_entry()",
    "af52": "literal_record_json()",
    "b137": "sha256_bytes()",
    "b287": "recognize_constant_row()",
    "b8c5": "recognize_rule_row()",
    "c0c6": "recognize_record()",
    "c1b4": "decompress_lz4()",
    "dcba": "recognize_type_row()",
    "df1b": "canonical_record()",
    "eb67": "wire_span()",
    "f604": "run_identity()",
}


def guarded(key, body):
    # Short-circuit the decoder's zero-field sentinel and the key check
    # before allocating intermediates. The distinct bodies are repinned.
    if key in ("445c", "fec6", "c1d6", "c9fc"):
        return body.replace("{", '{\n    if slice::len(input) == 0 { return stdlib::to_vec(&b""[..]); }', 1)
    if key in ("7836", "af32"):
        arg = "expected" if key == "7836" else "key"
        return body.replace("{", "{\n    if slice::len(" + arg + ") != 64 { return false; }", 1)
    if key == "3043":
        # The second envelope is longer. Its bounded digest may fail
        # even when the shape digest succeeded. Empty never validates.
        body = body.rstrip().replace(
            "if &type_hash[..] != expected_type",
            'if slice::len(type_hash) == 0 { return stdlib::to_vec(&b""[..]); }\n'
            '    if &type_hash[..] != expected_type',
        )
        assert body.endswith("shape\n}")
        return body[:-7] + 'if slice::len(shape) != 64 { return stdlib::to_vec(&b""[..]); }\n    shape\n}'
    return body


def contracts():
    return [dict(op="put_contract", id="rule_" + key,
                 rules=[dict(kind="ensures", predicate=value)])
            for key, value in RULES.items()]


def repin(pattern, body, pins, provided):
    hashes = {pin: provided[k] for k, pin in pins.items() if k in provided}
    return pattern.sub(lambda m: m[0].replace(m[2], hashes.get(m[1], m[2])), body)


def check_proofs(checks, report, provided):
    pins = report["active_pins"]
    roster = {pins[key]: key for key in RULES}
    found = set()
    calls = set()
    for item in checks["sequence_checks"]:
        target = item["implementation_hash"]
        if target not in roster:
            continue
        key = roster[target]
        assert item["status"] == "VERIFIED", item
        assert item["predicate"] == RULES[key]
        assert item["contract_hash"] == provided[key]
        if item["kind"] == "call_refinement":
            calls.add((item["caller_impl_hash"], target, provided[key]))
        else:
            found.add((key, item["kind"]))
    assert found == {(key, kind) for key in RULES for kind in ("body_conformance", "public_refinement")}
    report["verified_contracts"] = {
        key: dict(predicate=value, contract=provided[key], implementation=pins[key])
        for key, value in RULES.items()
    }
    # Build the expected edge set independently of the verifier report.
    # Compare each exact repinned caller, callee and required contract.
    expected = {
        (pins[e["callerImplHash"][:4]], pins[e["calleeImplHash"][:4]], provided[e["calleeImplHash"][:4]])
        for e in report["edges"]
        if e["calleeImplHash"] in report["functions"] and e["calleeImplHash"][:4] in provided
    }
    assert calls == expected and len(calls) == 135
    assert len(checks["sequence_checks"]) == 247
    report["verified_calls"] = sorted(calls)
    report["primitive_assumptions"] = checks["primitive_boundaries"]
    assert {(p["primitive"], p["status"]) for p in checks["primitive_boundaries"]} == {
        ("builtin__trap", "ASSUMED"), ("builtin__syscall", "ASSUMED"),
    }
    assert checks["status"] == "PARTIALLY_VERIFIED"
    report["provider_checks"] = [
        {k: item[k] for k in ("kind", "status", "predicate", "implementation_hash", "contract_hash")}
        for item in checks["sequence_checks"] if item["implementation_hash"] not in roster
    ]
    assert len(report["provider_checks"]) == 6
    assert all(item["status"] == "VERIFIED" for item in report["provider_checks"])
    report["conditional_reads"] = [
        dict(kind=x["kind"], status=x["status"], implementation=x["implementation_hash"],
             caller=x.get("caller_impl_hash"), provider=x["file_read"]["caller_impl_hash"], query=x["file_read"]["query_hash"])
        for x in checks["syscall_checks"] if "file_read" in x
    ]
    assert len(report["conditional_reads"]) == 3
    read = report["active_providers"]["stdlib.io.read"]["implHash"]
    assert all(x["provider"] == read and x["implementation"] == read for x in report["conditional_reads"])
    assert {x["caller"] for x in report["conditional_reads"] if x["kind"] == "call_refinement"} == {
        pins["1fad"], pins["4ed2"],
    }
    assert all(x["status"] == "PROVED_UNDER_ASSUMPTION" for x in report["conditional_reads"])
    print("verified", len(roster), "bodies and interfaces,", len(calls), "local refinements", flush=True)


def countermodels(client, decoder, cursor):
    from mcp_e2e import scope
    from unified_framing_vector_e2e import FRAMING, apply, create, function

    draft = create(client, FRAMING)
    ops = []
    signature, body = decoder
    for label, key, sig, source in (
        ("wrong_return", "55e7", signature, body.replace("return 0;", "return 1;", 1)),
        ("wrong_rule", "f604", signature, body),
        ("long_cursor", "51a0", cursor[0], cursor[1].replace("length < 129", "length < 130")),
    ):
        parts = function(label, sig, source)
        parts[0]["provided_contract"] = parts[1]["public_contract"] = dict(local="rule_" + key)
        contract = next(op for op in contracts() if op["id"] == "rule_" + key)
        if key == "f604":
            contract["rules"][0]["predicate"] = "reject_unless(n0 >= 66)"
        if key == "51a0":
            contract["rules"][0]["predicate"] = "cursor_or_zero(128)"
        if key == "55e7":
            contract["rules"][0]["predicate"] = "reject_unless(n0 <= 10)"
        ops.extend([contract, *parts])
    draft = apply(client, draft, "counterexamples", ops)
    result = client.call("verify_workspace", scope(draft))
    assert not result["report"]["ok"]
    rejected = client.call("commit_workspace", scope(draft), succeeds=False)
    assert rejected["code"] == "VerificationFailed"
    for report in (result, rejected["verification"]):
        failures = {(item["implementation_hash"], item["kind"])
                    for item in report["report"]["report"]["sequence_checks"]
                    if item["status"] == "UNKNOWN" and item["reason"] == "a verification condition has a countermodel"}
        assert failures == {(draft["identities"][label], kind)
                            for label in ("wrong_rule", "wrong_return", "long_cursor")
                            for kind in ("body_conformance", "public_refinement")}
    return rejected["code"]


def bundle_faults(reference, executable, catalog):
    """Every member must be visited. Distinguish invalid bytes from an I/O failure."""
    import shutil
    from pathlib import Path
    from tempfile import TemporaryDirectory
    from bootstrap_spg_framing_e2e import run_case

    checked = []
    with TemporaryDirectory() as tmp:
        copy = shutil.copytree(catalog, Path(tmp) / "catalog")
        for member in ("builtin", "syscalls", "stdlib", "bootstrap_scalar"):
            for filename in ("functions.dump", "package.json"):
                path = copy / member / filename
                original = path.read_bytes()
                path.unlink()
                for status in (2, 1):
                    if status == 1:
                        path.write_bytes(original[:-1] + bytes([original[-1] ^ 1]))
                    label = f"{member}/{filename}/{status}"
                    for program in (reference, executable):
                        run_case(program, label, b"", status, b"", args=("catalog", copy))
                    checked.append(label)
                path.write_bytes(original)
    return checked


def semantic_errors(client, draft, pins, options, provided):
    """Use an expendable edition so even well-typed counterexamples cannot publish."""
    from mcp_e2e import scope
    from unified_framing_dispatch_e2e import DIRECT, PLAIN, apply, function, inputs

    ops = [PLAIN]
    controls = {
        "invalid_continuation": ("a80b", "byte > 191", "byte > 192"),
        "reject_dot": ("51a0", "byte != b'.'", "byte != b'+'"),
        "swapped_digit": ("ac88", "digest[i] & 15", "digest[i] & 7"),
        "empty_type": ("3043", "len(type_hash) == 0", "len(type_hash) == 1"),
        "wrong_shape": ("3043", "b']'", "b'}'"),
        "early_enum": ("4e81", "payload) > 2048", "payload) > 2047"),
        "early_rule": ("b8c5", "record) < 132", "record) < 133"),
        "wrong_member_limit": ("dcba", "count == 32", "count == 31"),
        "wrong_field_limit": ("fec6", "count == 32", "count == 31"),
        "wrong_clock": ("c0c6", "length == 39 &&", "length == 38 &&"),
        "wrong_mode": ("df1b", "record) >= 84", "record) >= 85"),
        "bypass_writer": ("4ed2", "! found_implementation { return 1", "! found_implementation { return 0"),
        "wrong_signature_column": ("4ed2", "3) ; let start = (signature", "2) ; let start = (signature"),
        "wrong_u64_limit": ("46bd", "value > 5", "value > 4"),
        "repeat_lookup": ("9e61", "entries[flag] = 1;", "entries[flag] = 0;"),
        "wrong_location": ("c0c6", "base + 4 + part", "base + 3 + part"),
        "wrong_length": ("5afd", "base + 4", "base + 3"),
        "wrong_colon": ("0fbb", "b':'", "b';'"),
        "wrong_rotation": ("b137", "e >> 6", "e >> 5"),
        "wrong_padding": ("c1d6", "b'='", "b'!'"),
        "wrong_record_escape": ("df1b", "byte == 10 {", "byte == 11 {"),
        "wrong_separator": ("4ed2", r"push_value (out , b'\n')", r"push_value (out , b'\r')"),
        "wrong_header": ("29f9", "1052704", "1052703"),
        "wrong_key": ("a4a6", "b'f'", "b'e'"),
        "wrong_name": ("d164", "i > 0", "i >= 0"),
        "wrong_digit": ("4c2f", "b'0' +", "b'1' +"),
        "wrong_escape": ("8506", "0123456789abcdef", "0123456789abcdee"),
        "wrong_literal_type": ("af52", "payload[3] != 7", "payload[3] != 6"),
        "wrong_literal_zero": ("af52", "index == 19", "index == 18"),
        "wrong_continuation": ("af52", "byte >= 128", "byte >= 129"),
        "wrong_write": ("4ed2", "Ok (()) => return 0", "Ok (()) => return 1"),
        "wrong_order": ("2285", "else if step == 3", "else if step == 2"),
        "wrong_forward": ("2285", "status != 0", "status == 0"),
    }
    rejected_sources = {}
    admitted = set()
    for name, (key, old, new) in controls.items():
        sig, source = inputs(key, pins, options)
        source = repin(DIRECT, guarded(key, source), pins, provided)
        assert old in source
        parts = function(name, sig, source.replace(old, new))
        parts[0]["provided_contract"] = parts[1]["public_contract"] = provided[key]
        if key in ("4c2f", "8506", "29f9", "a4a6", "d164", "a80b"):
            error = apply(client, draft, "reject-" + name, [PLAIN, *parts], succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
            rejected_sources[name] = error
            continue
        admitted.add(name)
        ops.extend(parts)
    draft = apply(client, draft, "semantic-errors", ops)
    result = client.call("verify_workspace", scope(draft))
    assert not result["report"]["ok"]
    rejected = client.call("commit_workspace", scope(draft), succeeds=False)
    assert rejected["code"] == "VerificationFailed"
    expected = {name: draft["identities"][name] for name in admitted}
    for report in (result, rejected["verification"]):
        assert not report["report"]["report"].get("unsupported")
        failures = {(item["implementation_hash"], item["kind"])
                    for item in report["report"]["report"]["sequence_checks"]
                    if item["status"] == "UNKNOWN" and item["reason"] == "a verification condition has a countermodel"}
        assert failures == {(pin, kind) for pin in expected.values()
                            for kind in ("body_conformance", "public_refinement")}, failures
    return dict(refused_sources=rejected_sources, countermodels=expected, commit=rejected["code"])
