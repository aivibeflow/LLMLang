"""Independent token oracle and compiler-owned roster evidence for the bootstrap source pass."""

import os
import re
import subprocess
from hashlib import sha256

from bootstrap_current_unified_boundary_e2e import probe, source_frame
from bootstrap_scalar_call_projection_e2e import field_spans
from bootstrap_spg_framing_e2e import field_bytes

HEADER = b"LLMLANG-BOOTSTRAP-SCALAR-TOKENS/1\n"
# Match complete literals before words. The authored pass uses a streaming
# state machine instead, including inline lookahead and fixed-capacity writes.
LEX = re.compile(rb"""b?"(?:[^"\\]|\\.)*"|b?'(?:[^'\\]|\\.)*'|[a-zA-Z_0-9]+|.""", re.DOTALL)
SCALARS = {b"U8", b"U16", b"U32", b"U64", b"USize", b"I8", b"I16", b"I32", b"I64", b"ISize", b"Bool"}
FEATURES = {
    b"call": "exact_direct_calls",
    b"stdlib": "qualified_providers",
    b"bootstrap_rust_compiller": "qualified_providers",
    b"slice": "slice_intrinsics",
    b"allocation": "affine_allocations",
    b"while": "loops",
    b"loop": "loops",
    b"match": "matches",
    b"return": "early_return_syntax",
    b"&": "borrow_syntax",
    b"[": "bracket_syntax",
}


def oracle(source):
    ordered = LEX.findall(source)
    assert b"".join(ordered) == source
    features = {FEATURES[word] for word in ordered if word in FEATURES}
    if any(word.startswith(b"Constant_") for word in ordered):
        features.add("nominal_constants")
    if SCALARS.intersection(ordered):
        features.add("scalar_tokens")
    if any(word.startswith((b'"', b'b"', b"'", b"b'")) for word in ordered):
        features.add("quoted_literals")
    lowered = b"".join(word.lower() if word in SCALARS else word for word in ordered)
    assert len(lowered) == len(source)
    return HEADER + lowered, sorted(features)


def fields_of(frame):
    return [frame[span] for span in field_spans(frame)]


def args_for(scope, keys, links):
    assert scope in (["", ""], ["x86_64", "linux"])
    name = "portable" if scope == ["", ""] else "linux"
    return [f"inspect-{name}-bootstrap-tokens", *keys, *links]


def exercise_roster(artifact, directory, graph, roster, links, observer, window, previous_main=None):
    directory.mkdir()
    evidence = {}
    for name, row in sorted(roster.items()):
        keys, frame = source_frame(graph, row["implementation"])
        source = fields_of(frame)[1]
        assert source == graph["functions"][keys[0]]["canonicalBody"].encode()
        expected, features = oracle(source)
        args = args_for(row["scope"], keys, links)
        result = subprocess.run([artifact, *args], input=frame, capture_output=True, timeout=20)
        assert (result.returncode, result.stdout, result.stderr) == (0, expected, b""), name
        evidence[name] = {
            "implementation": keys[0], "frame_bytes": len(frame), "frame_sha256": sha256(frame).hexdigest(),
            "result_sha256": sha256(result.stdout).hexdigest(), "output_bytes": len(result.stdout),
            "features": features, "scope": row["scope"],
        }
    main, = (row for name, row in roster.items() if name.endswith(".main"))
    main_keys, main_frame = source_frame(graph, main["implementation"])
    commands = args_for(main["scope"], main_keys, links)
    fields = fields_of(main_frame)
    cases = {}
    mutations = [
        ("truncated", commands, main_frame[:-1]),
        ("trailing", commands, main_frame + b" "),
        ("oversize-first-field", commands, b"\xff" * 4 + main_frame[4:]),
        ("wrong-scope", ["inspect-portable-bootstrap-tokens", *commands[1:]], main_frame),
        ("wrong-target", commands, field_bytes([*fields[:4], b"aarch64", b"linux", *fields[6:]])),
        ("wrong-redundant-signature", commands, field_bytes([*fields[:6], b"0" * 64, fields[7]])),
        ("raw-literal", commands, field_bytes([fields[0], b'{ let p = br#"U8"#; }', *fields[2:]])),
        ("unterminated-quote", commands, field_bytes([fields[0], b'{ b"USize }', *fields[2:]])),
    ]
    for index, key in enumerate(("implementation", "contract", "signature", "builtin", "stdlib"), 1):
        mutations.append((f"wrong-{key}", [*commands[:index], "0" * 64, *commands[index + 1:]], main_frame))
    for name, args, data in mutations:
        cases[name], refusal = probe(artifact, args, directory, name, data)
        assert (refusal.returncode, refusal.stdout, refusal.stderr) == (1, b"", b""), name
    # A preview never acquires proof authority from matching argument fields.
    # The distinct, tagged product also makes it unusable as a Rust item.
    spelling = rb'''{ let _: U8 = 0; let extended = SomeUSize; let quoted = b"I32 \"USize\""; let c = b'U'; }'''
    preview = field_bytes([fields[0], spelling, *fields[2:]])
    cases["literal-and-word-boundaries"], result = probe(artifact, commands, directory, "literal-and-word-boundaries", preview)
    assert (result.returncode, result.stdout, result.stderr) == (0, oracle(spelling)[0], b"")
    padding = window - 1 - len(main_frame)
    assert padding > 0
    bound_source = fields[1][:-1] + b" " * padding + fields[1][-1:]
    bound_frame = field_bytes([fields[0], bound_source, *fields[2:]])
    assert len(bound_frame) == window - 1
    cases["last-byte-before-sentinel"], result = probe(
        artifact, commands, directory, "last-byte-before-sentinel", bound_frame,
    )
    assert (result.returncode, result.stdout, result.stderr) == (0, oracle(bound_source)[0], b"")
    cases["receive-sentinel"], result = probe(artifact, commands, directory, "receive-sentinel", bound_frame + b" ")
    assert (result.returncode, result.stdout, result.stderr) == (1, b"", b"")
    cases["same-claimed-pin-ordinary-refusal"], refusal = probe(
        artifact, ["project-launcher-projector", *commands[1:]], directory, "same-claimed-pin-ordinary-refusal", preview,
    )
    assert (refusal.returncode, refusal.stdout, refusal.stderr) == (1, b"", b"")
    env = {**os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_DENY_BYTES": str(len(fields[1]) + len(HEADER))}
    denied = subprocess.run([artifact, *commands], input=main_frame, env=env, capture_output=True, timeout=20)
    assert (denied.returncode, denied.stdout, denied.stderr) == (2, b"", b"launcher reservation denied\n"), denied
    if previous_main is not None:
        keys, frame = previous_main
        expected, _ = oracle(fields_of(frame)[1])
        cases["previous-exact-main"], result = probe(
            artifact, args_for(["x86_64", "linux"], keys, links), directory, "previous-exact-main", frame,
        )
        assert (result.returncode, result.stdout, result.stderr) == (0, expected, b"")
    return {"rows": evidence, "controls": cases, "allocation_denial": {"status": 2, "stdout_size": 0}}
