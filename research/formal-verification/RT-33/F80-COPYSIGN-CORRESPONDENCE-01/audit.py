"""Independently interpret canonical F80 words and audit exact emitted query and symbol scope."""

import argparse
from collections import Counter
from gzip import decompress
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
SIGN = 1 << 79
INTEGER = 1 << 63
FRAC = INTEGER - 1
TIMEOUT = re.compile(rb"(?m)^\(set-option :timeout [0-9]+\)$")
LOADED = """
0fb74608 25ff7f0000 0fb74a08 81e10080ffff 09c1 488b16 85c0 0f95c0 4885d2
400f99c6 4030c6 48be00000000000000c0 480f45f2 baff7f0000 0f45d1 4889f8 488937
66895708 c3
""".split()


def digest(value):
    return sha256(value).hexdigest()


def canonical(raw):
    return bool((raw >> 64) & 0x7fff) == bool(raw & INTEGER)


def oracle(magnitude, donor):
    assert canonical(magnitude) and canonical(donor)
    return ((magnitude & (SIGN - 1)) | (donor & SIGN))


def compact(raw):
    assert canonical(raw)
    return ((raw >> 64) * INTEGER) + (raw & FRAC)


def tag(script):
    if b"(bvxor v25 v28)" in script:
        return "wrong_significand"
    if b"(bvand v5 v9)" in script:
        return "wrong_sign"
    assert b"(ite v32 v34 v35)" in script
    return "reference"


def check_wires(folder, phase, solver):
    all_queries = {}
    orders = []
    expected = phase["wires"]
    for ordinal, raw_hash in enumerate(expected["wire_sha256"]):
        path = folder / f"{phase['label']}-{ordinal}.smt2.gz"
        source = decompress(path.read_bytes())
        assert digest(source) == raw_hash
        fixed = TIMEOUT.sub(b"(set-option :timeout 5000)", source)
        assert digest(fixed) == expected["normalized_wire_sha256"][ordinal]
        scripts = [entry.partition(b"(check-sat)\n")[0] for entry in fixed.split(b"(reset)\n")[1:]
                   if b"(check-sat)\n" in entry]
        categories = Counter(digest(script+b"(check-sat)\n") for script in scripts)
        assert categories == expected["checks"]
        result = subprocess.check_output([solver, "-in", "-smt2"], input=source, timeout=15).splitlines()
        orders.extend(word.decode() for word in result if word in (b"sat", b"unsat", b"unknown"))
        for script in scripts:
            if script.count(b"(assert ") == 2 and b"(_ bv302226843217638866288640 79)" in script:
                name = tag(script)
                assert name not in all_queries
                all_queries[name] = script
    return all_queries, orders


def installed_words():
    # Selected independently from the exhaustive native case order.
    return ((0, 0), (SIGN, 0), (0, SIGN), (SIGN, SIGN), (1, SIGN),
            ((0x3fff << 64) | INTEGER | 7, (0x8001 << 64) | INTEGER),
            ((0x7fff << 64) | INTEGER | (1 << 62) | 5, 0),
            ((0xffff << 64) | INTEGER | 1, SIGN))


def ground(wires, solver):
    result = {}
    for name, script in wires.items():
        counts = Counter()
        for magnitude, donor in installed_words():
            want = oracle(magnitude, donor)
            computed = {"reference": want, "wrong_sign": magnitude, "wrong_significand": want ^ 1}[name]
            expected = "sat" if computed != want else "unsat"
            extra = (f"(assert (= v0 (_ bv{compact(magnitude)} 79)))\n"
                     f"(assert (= v1 (_ bv{compact(donor)} 79)))\n(check-sat)\n")
            verdict = subprocess.check_output([solver, "-in", "-smt2"], input=script + extra.encode(),
                                              timeout=12).decode().strip()
            assert verdict == expected, (name, magnitude, donor, expected, verdict)
            counts[verdict] += 1
        result[name] = dict(counts)
    return result


def compare_run(receipt, folder, expected, solver):
    ordinary = receipt["ordinary"]
    authoring = {row["label"]: row for row in ordinary["authoring"]}
    assert authoring["retired-f80-copysign"]["error"]
    reference = authoring["f80_sign_copy"]
    assert not reference["error"]
    implementation = reference["identities"]["copy_sign"]
    function, = [row for row in reference["ops"] if row["op"] == "put_function"]
    assert function["canonical_body"] == ordinary["stored_subject"]["canonicalBody"]
    assert ordinary["stored_subject"]["implHash"] == implementation
    assert function["signature"] == "(magnitude: F80, sign: F80) -> F80"
    verify, publish, refuse = ordinary["checks"]
    assert [step["label"] for step in (verify, publish, refuse)] == [
        "verified-reference", "published-reference", "refused-mutants"
    ]
    assert verify["report"]["status"] == "VERIFIED" and len(verify["obligations"]) == 2
    assert {row["obligation"]["kind"] for row in verify["obligations"]} == {"body_conformance", "public_refinement"}
    assert all(row["status"] == "VERIFIED" and not row["certificate"] for row in verify["obligations"])
    assert publish["error"] is None and ordinary["snapshot"]
    assert refuse["error"] == "VerificationFailed" and refuse["report"]["status"] == "REJECTED"
    arithmetic = authoring["f80_sign_copy_mutants"]["identities"]
    faulty = {arithmetic[name]: name for name in ("wrong_sign", "wrong_significand")}
    counterexamples = {}
    for case in refuse["report"]["failures"]:
        name = faulty[case["function"]["impl_hash"]]
        sample = case["evidence"]["counterexample"]
        mag, donor, observed = (int(sample[role]["bits"], 16) for role in ("magnitude", "sign", "result"))
        reference_word = oracle(mag, donor)
        predicted = mag if name == "wrong_sign" else reference_word ^ 1
        assert predicted == observed and predicted != reference_word
        counterexamples[name] = {key: item["bits"] for key, item in sample.items()}
    assert set(counterexamples) == set(faulty.values())
    wires, orders = {}, {}
    for phase in ordinary["checks"]:
        found, order = check_wires(folder, phase, solver)
        wires.update(found)
        orders[phase["label"]] = order
    assert set(wires) == {"reference", *faulty.values()}
    assert orders == {
        "verified-reference": ["sat", "unsat", "sat", "unsat", "unsat"],
        "published-reference": [],
        "refused-mutants": 2 * ["sat", "sat", "sat", "unsat", "unsat"],
    }
    for row in ordinary["artifacts"]:
        output = decompress((folder / row["output_file"]).read_bytes())
        assert output == expected and digest(output) == row["output_sha256"]
        instructions = (folder / row["instruction_file"]).read_bytes()
        assert digest(instructions) == row["instruction_digest"]
        if row["level"] == 3:
            image = json.loads(instructions)
            symbol, = image["symbols"]
            assert row["export"] in symbol
            seq = image["instructions"]
            assert [entry["bytes"] for entry in seq] == LOADED
            offset = 0
            for entry in seq:
                assert entry["offset"] == offset
                offset += len(bytes.fromhex(entry["bytes"]))
            assert offset == 72
    return {"ordinary_role_ids": verify["obligations"], "stored_impl": implementation,
            "query_replay": orders, "grounded_body_checks": ground(wires, solver),
            "ordinary_counterexamples": counterexamples,
            "native_cases_per_build": len(expected) // 10,
            "common_native_output_sha256": digest(expected),
            "linked_O3_code_sha256": digest(bytes.fromhex("".join(LOADED)))}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("receipts", type=Path)
    p.add_argument("solver", type=Path)
    p.add_argument("lean", type=Path)
    args = p.parse_args()
    check = runpy.run_path(str(HERE / "check.py"))
    assert digest(args.solver.read_bytes()) == check["PINS"]["solver"]
    trace_pins = json.loads((HERE / "loaded-scope.json").read_bytes())["pins"]
    assert digest(args.lean.read_bytes()) == trace_pins["lean"]
    vectors = check["corpus"]()
    out = bytearray()
    assert len(vectors) == 131472 * 20
    for index in range(0, len(vectors), 20):
        magnitude = int.from_bytes(vectors[index:index+10], "little")
        donor = int.from_bytes(vectors[index+10:index+20], "little")
        out.extend(oracle(magnitude, donor).to_bytes(10, "little"))
    kernels = subprocess.check_output([args.lean, HERE / "LoadedCopysign.lean"], text=True, timeout=15)
    assert "sorryAx" not in kernels and "._native." not in kernels
    assert all(name in kernels for name in ("selected_word_correspondence", "canonical_sign_copy"))
    observations = []
    for seed in (37, 91):
        raw = json.loads((args.receipts / f"{seed}.json").read_bytes())
        assert all(artifact["input_sha256"] == digest(vectors) for artifact in raw["ordinary"]["artifacts"])
        observations.append(compare_run(raw, args.receipts / str(seed), out, args.solver))
    assert observations[0] == observations[1]
    print(json.dumps({"lean_axioms": kernels.splitlines(), **observations[0]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
