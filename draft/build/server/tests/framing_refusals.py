"""Independent success requirements from stage0 framing boundaries.

nI is byte length of argument I, xI its unsigned value and bI[J] its byte J.
For reject_unless, outside its domain a normal return must be zero, false or empty,
without writing a mutable argument. Inside the domain these rules make no
claim of successful recognition.
"""

HEADER = "132 <= n0 <= 8192 && b0[0] == 18 && b0[1] == 64 && b0[66] == 26 && b0[67] == 64"
SCALAR = {
    "4ed2": "command_exit_status()",
    "2285": "bundle_iteration_status()",
    "29f9": "frame_header_le()",
    "a4a6": "lower_hex_key()",
    "d164": "identifier_bytes()",
    "39f1": "reject_unless(n0 >= 64)",
    "a80b": "accept_empty_input()",
    "9923": "ordering_trit(result)",
    "987d": "concat_bytes(arg0, arg1)",
    "2746": "spg_content_bytes(arg0, arg1)",
    "4c2f": "decimal_bytes()",
    "8506": "json_string_bytes()",
}

RULES = {
    **SCALAR,
    **{key: "n0 <= 32768" for key in "0fbb 511e 6ec7 8004 877d 9702 a81e e2c7 f3e6 f899".split()},
    **{key: "n0 > 0" for key in ("3c7d", "445c", "fec6", "c1d6", "c9fc")},
    "7836": "n2 == 64",
    "af32": "n0 == 64",
    "ac88": None,
    "3043": None,
    "01cc": "n0 >= 8*(x1+1)",
    "1d23": "n1 == 32",
    "46bd": "framed_count_or_zero(41)",
    "4999": "x1 < n0",
    "4e81": "n0 <= 2048",
    "51a0": "cursor_or_zero(128)",
    "55e7": "n0 <= 10",
    "5afd": "x2 > 0",
    "6a0f": "n0 == 64",
    "8656": "n2 >= 322",
    "8d26": "n0 >= 186",
    "9e61": "n0 >= 41",
    "af52": "literal_record_json()",
    "b137": "n0 <= 6291968 && n1 == 32",
    "b287": "n0 >= 66 && n1 >= 24",
    "b8c5": HEADER,
    "c0c6": "n0 <= 1048576 && n2 >= 16 && x1 in {1,2,3,4,5,6,7,8,10,14,15,16,17,18}",
    "c1b4": "1 <= n0 <= 1052704 && 1 <= n1 <= 1048576",
    "dcba": HEADER,
    "df1b": "(x1 != 8 || n2 >= 29) && (x1 != 18 || n2 >= 47)",
    "eb67": "x1 < n0",
    "f604": "n0 >= 66",
}


def predicate(value):
    if value in SCALAR.values() or value in ("literal_record_json()", "framed_count_or_zero(41)", "cursor_or_zero(128)"):
        return value
    return f"reject_unless({value})" if value else "empty_or_length(64)"


def guarded(key, body):
    # Short-circuit the decoder's zero-field sentinel and the key check
    # before allocating intermediates. The distinct bodies are repinned.
    if key in ("445c", "fec6", "c1d6", "c9fc"):
        return body.replace("{", '{\n    if slice::len(input) == 0 { return stdlib::to_vec(&b""[..]); }', 1)
    if key in ("7836", "af32"):
        arg = "expected" if key == "7836" else "key"
        return body.replace("{", "{\n    if slice::len(" + arg + ") != 64 { return false; }", 1)
    if key == "3043":
        body = body.rstrip()
        assert body.endswith("shape\n}")
        return body[:-7] + 'if slice::len(shape) != 64 { return stdlib::to_vec(&b""[..]); }\n    shape\n}'
    return body


def contracts():
    return [dict(op="put_contract", id="rule_" + key,
                 rules=[dict(kind="ensures", predicate=predicate(value))])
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
        assert item["predicate"] == predicate(RULES[key])
        assert item["contract_hash"] == provided[key]
        if item["kind"] == "call_refinement":
            calls.add((item["caller_impl_hash"], target, provided[key]))
        else:
            found.add((key, item["kind"]))
    assert found == {(key, kind) for key in RULES for kind in ("body_conformance", "public_refinement")}
    report["verified_contracts"] = {
        key: dict(predicate=predicate(value), contract=provided[key], implementation=pins[key])
        for key, value in RULES.items()
    }
    assert len(calls) == 135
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
        ops.extend([next(op for op in contracts() if op["id"] == "rule_" + key), *parts])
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
        source = repin(DIRECT, source, pins, provided)
        assert old in source
        parts = function(name, sig, source.replace(old, new))
        parts[0]["provided_contract"] = parts[1]["public_contract"] = provided[key]
        if key in ("4c2f", "8506", "29f9", "a4a6", "d164"):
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
