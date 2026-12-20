"""Independently check selected bounded claims using pinned corpus inputs."""

import ast
from copy import deepcopy
from hashlib import sha256
from itertools import combinations, product
import json
import platform
import re
import shutil
import struct
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[4]
PIN = "8e56c4b1868c2d12cc3ea59edb40cf824d22fb34"
RT33 = "research/formal-verification/RT-33"
RT38 = "research/runtime-and-systems/RT-38"
I64 = (-2**63, 2**63 - 1)


class Archive:
    """Track the identities of Git blobs actually consumed by the audit."""

    def __init__(self):
        self.inputs = {}

    def read(self, path, revision=PIN):
        """Read a pinned path without requiring a second checkout."""
        identity = f"{revision}:{path}"
        payload = subprocess.check_output(["git", "show", identity], cwd=ROOT)
        self.inputs[identity] = sha256(payload).hexdigest()
        return payload

    def receipt(self, path):
        """Read a pinned JSON receipt."""
        return json.loads(self.read(path))

    def check_inputs(self, revision, expected):
        """Validate a study's declared source and evidence digests."""
        for path, digest in expected.items():
            assert sha256(self.read(path, revision)).hexdigest() == digest, path


def digest(value):
    """Identify a canonical record in the documented proof-key encoding."""
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def truth_table(width, clauses):
    """Enumerate only the supplied one-to-three-variable fixtures."""
    return [list(bits) for bits in product((False, True), repeat=width)
            if all(any(bits[abs(item) - 1] == (item > 0) for item in row) for row in clauses)]


def canonical_rows(width):
    """Construct ordered DIMACS rows directly from variable subsets and signs."""
    yield ()
    for size in range(1, width + 1):
        for variables in combinations(range(1, width + 1), size):
            for signs in product((-1, 1), repeat=size):
                yield tuple(v * s for v, s in zip(variables, signs, strict=True))


def decimal(token):
    """Recognize exact signed decimal spelling and return its mathematical value."""
    value = int(token)
    if str(value) != token:
        raise ValueError("noncanonical decimal token")
    return value


def parse_dimacs(text):
    """Decode the published restricted grammar by processing exact fields."""
    if not text.isascii() or len(text) > 1024 or not text.endswith("\n"):
        return None
    header, *rows = text[:-1].split("\n")
    try:
        sentinel, encoding, bound, count = header.split(" ")
        width, count = decimal(bound), decimal(count)
        if (sentinel, encoding) != ("p", "cnf") or not 1 <= width <= 3 or count != len(rows) or count > 32:
            return None
        literals = []
        for row in rows:
            *words, ending = row.split(" ")
            if ending != "0":
                return None
            clause = list(map(decimal, words))
            previous = 0
            for literal in clause:
                variable = abs(literal)
                if not previous < variable <= width:
                    return None
                previous = variable
            literals.append(clause)
    except ValueError:
        return None
    return [width, literals]


def literal_fixture(node):
    """Read literal recipe values without importing the audited runner."""
    if isinstance(node, ast.Constant) and isinstance(node.value, (str, int)):
        return node.value
    if isinstance(node, ast.BinOp):
        lhs, rhs = literal_fixture(node.left), literal_fixture(node.right)
        if isinstance(node.op, ast.Add) and isinstance(lhs, str) and isinstance(rhs, str):
            return lhs + rhs
        if isinstance(node.op, ast.Mult) and isinstance(lhs, str) and type(rhs) is int and 0 <= rhs <= 1024:
            return lhs * rhs
    raise ValueError(f"unsupported fixture source: {ast.dump(node)}")


def dimacs_controls(source):
    """Recover the control text literals from the pinned generator's AST."""
    parsed = ast.parse(source)
    function, = [node for node in parsed.body if isinstance(node, ast.FunctionDef) and node.name == "input_cases"]
    controls, = [node.value for node in function.body if isinstance(node, ast.AugAssign)
                 and isinstance(node.value, ast.Dict)]
    return {literal_fixture(key): literal_fixture(value)
            for key, value in zip(controls.keys, controls.values, strict=True)}


def rup_addition(live, clause, hints):
    """Check one ordered RUP step using signed unit literals."""
    if not hints or any(hint not in live for hint in hints):
        return False
    true_literals = {-literal for literal in clause}
    for hint in hints:
        row = set(live[hint])
        if row & true_literals:
            return False
        residual = [literal for literal in row if -literal not in true_literals]
        if not residual:
            return True
        if len(residual) != 1:
            return False
        true_literals.add(residual[0])
    return False


def certificate_accepts(width, clauses, certificate):
    """Read exactly the small text proof grammar used by the archived cases."""
    records = certificate.splitlines()
    if not certificate.isascii() or len(certificate) > 4096 or len(records) > 64:
        return False
    live = dict(enumerate(clauses, 1))
    next_id = len(live) + 1
    for index, line in enumerate(records):
        tokens = line.split()
        if len(tokens) < 3 or tokens[-1] != "0":
            return False
        if tokens[1] == "d":
            dead = [int(token) for token in tokens[2:-1]]
            if not dead or len(set(dead)) != len(dead) or any(key not in live for key in dead):
                return False
            for key in dead:
                del live[key]
            continue
        identity, *fields = map(int, tokens[:-1])
        if identity != next_id or 0 not in fields:
            return False
        split = fields.index(0)
        row, hints = fields[:split], fields[split + 1:]
        if any(abs(literal) > width for literal in row) or len(set(map(abs, row))) != len(row):
            return False
        if not rup_addition(live, row, hints):
            return False
        if not row:
            return index + 1 == len(records)
        live[identity] = row
        next_id += 1
    return False


def certificate_controls(source):
    """Reconstruct documented certificate edits for the fixed five formulas."""
    unit = source["unit"]["certificate"]
    four = source["four"]["certificate"]
    ordinary_id = int(unit.split()[0])
    controls = {
        "swapped_formula": ("swapped", unit),
        "wrong_hints": ("unit", f"{ordinary_id} 0 1 1 0\n"),
        "out_of_scope_hint": ("unit", f"{ordinary_id} 0 1 99 0\n"),
        "nonsequential_addition": ("unit", f"{ordinary_id + 2} 0 1 2 0\n"),
        "missing_empty_ending": ("four", "\n".join(four.splitlines()[:-1]) + "\n"),
        "extra_step_after_close": ("unit", unit + f"{ordinary_id + 1} 0 1 2 0\n"),
        "deleted_hint": ("unit", f"{ordinary_id} d 1 0\n" + unit),
        "malformed_terminator": ("unit", " ".join(unit.split()[:-1]) + "\n"),
        "oversize_text": ("unit", unit * 2000),
        "order_only": ("four", four.replace("7 0 6 5 2 0\n", "7 0 2 6 5 0\n")),
    }
    return controls


def audit_dimacs(archive):
    """Recompute accepted row coverage and ordered proof dispositions."""
    baseline = archive.receipt(f"{RT33}/LRAT-CHECKER-BASELINE-01/evidence.json")
    results = archive.receipt(f"{RT33}/LLMLANG-LRAT-DIMACS-01/evidence.json")
    archive.check_inputs(results["pin"], results["inputs"])
    work = f"{RT33}/LLMLANG-LRAT-DIMACS-01"
    model = archive.read(f"{work}/Dimacs.lean")
    assert sha256(model).hexdigest() == results["decoder_sha256"]
    formula_cases = results["formula_cases"]
    finite = {}
    sequences = {()}
    for size in (1, 2, 3):
        sequences |= {row for row in product((-3, -2, -1, 1, 2, 3), repeat=size)
                      if len(set(map(abs, row))) == size}
    for width in (1, 2, 3):
        rows = {tuple(row) for row in canonical_rows(width)}
        records = [record for name, record in formula_cases.items() if name.startswith(f"clause-{width}-")]
        keyed = {row["sha256"]: row for row in records}
        assert len(keyed) == len(records) == len(sequences) == 79
        for seq in sequences:
            line = " ".join(str(value) for value in (*seq, 0))
            text = f"p cnf {width} 1\n{line}\n"
            wire = text.encode()
            record = keyed[sha256(wire).hexdigest()]
            assert record["bytes"] == len(wire)
            assert record["decoded"] == parse_dimacs(text) == ([width, [list(seq)]] if seq in rows else None)
        finite[width] = {"accepted": len(rows), "refused": len(sequences - rows)}
    assert results["finite_line_counts"] == {
        key: sum(row[key] for row in finite.values()) for key in ("accepted", "refused")
    }

    models = {}
    formulas = {}
    certificates = {}
    originals = baseline["positive_inputs"]
    for name, record in originals.items():
        text = record["cnf"]
        width, clauses = parse_dimacs(text)
        assert sha256(text.encode()).hexdigest() == record["cnf_sha256"]
        assert formula_cases[f"archive-{name}"]["sha256"] == record["cnf_sha256"]
        assert formula_cases[f"archive-{name}"]["decoded"] == [width, clauses]
        models[name] = truth_table(width, clauses)
        assert models[name] == record["sat_assignments"]
        formulas[name] = width, clauses
        if "certificate" in record:
            cert = record["certificate"]
            assert sha256(cert.encode()).hexdigest() == record["certificate_sha256"]
            assert not models[name]
            certificates[name] = certificate_accepts(width, clauses, cert)
            assert certificates[name]
    controls = certificate_controls(originals)
    for name, (formula, proof) in controls.items():
        if name == "order_only":
            assert proof != originals["four"]["certificate"]
        else:
            assert sha256(proof.encode()).hexdigest() == baseline["negative_inputs"][name]["proof_sha256"]
        certificates[name] = certificate_accepts(*formulas[formula], proof)
        assert not certificates[name]
    assert {k: str(v).lower() for k, v in certificates.items()} == {
        k: v for k, v in results["proof_outcomes"].items() if not k.startswith("cnf_")
    }
    syntax_cases = dimacs_controls(archive.read(f"{work}/check.py"))
    assert syntax_cases.keys() == {name for name in formula_cases if not name.startswith(("archive-", "clause-"))}
    syntax_refusals = set()
    for name, text in syntax_cases.items():
        wire = text.encode()
        record = formula_cases[name]
        assert record["bytes"] == len(wire) and record["sha256"] == sha256(wire).hexdigest()
        assert record["decoded"] == parse_dimacs(text)
        if record["decoded"] is None:
            syntax_refusals.add(name)
    assert {f"cnf_{name}": "false" for name in syntax_refusals} == {
        name: value for name, value in results["proof_outcomes"].items() if name.startswith("cnf_")
    }
    assert len(formula_cases) == results["matched_complete_decode_outcomes"] == 265
    return {"finite_rows": finite, "truth_table_models": models, "ordered_certificates": certificates,
            "reported_syntax_refusals": sorted(syntax_refusals)}


def render_term(node):
    """Render the bounded arithmetic syntax independently using fully explicit operators."""
    op = node["op"]
    if op == "symbol":
        assert node["atom"] == "n" and node["sort"] == "Int" and not node["args"]
        return "n"
    if op == "int":
        assert node["sort"] == "Int" and not node["args"]
        value = node["atom"]
        assert type(value) is int
        return str(value) if value >= 0 else f"(- {-value})"
    op_code = {"add": "+", "le": "<=", "lt": "<", "not": "not", "and": "and"}
    assert node["atom"] is None
    assert len(node["args"]) == (1 if op == "not" else 2)
    output_sort = "Int" if op == "add" else "Bool"
    input_sort = "Bool" if op in {"not", "and"} else "Int"
    assert node["sort"] == output_sort and all(arg["sort"] == input_sort for arg in node["args"])
    return "(" + " ".join([op_code[op], *(render_term(arg) for arg in node["args"])]) + ")"


def evaluate(node, value):
    """Evaluate emitted scalar terms for independently derived boundary points."""
    op = node["op"]
    if op == "int":
        return node["atom"]
    if op == "symbol":
        assert node["atom"] == "n"
        return value
    args = [evaluate(arg, value) for arg in node["args"]]
    if op == "not":
        return not args[0]
    left, right = args
    if op == "add":
        return left + right
    if op == "and":
        return left and right
    if op == "le":
        return left <= right
    assert op == "lt"
    return left < right


def decode_body(source):
    """Recognize only the two archived checked-addition body forms."""
    simple = re.fullmatch(r"\{ return n \+ ([12]); \}", source)
    if simple:
        return None, int(simple[1])
    guarded = re.fullmatch(r"\{ if n < (-?[0-9]+) \{ return n; \} return n \+ ([12]); \}", source)
    assert guarded, source
    return tuple(map(int, guarded.groups()))


def independent_overflow(lower, upper, threshold, delta):
    """Find the exact overflow interval for this positive checked addition."""
    assert I64[0] <= lower <= upper <= I64[1] and delta in (1, 2)
    first = max(lower, I64[1] - delta + 1)
    if threshold is not None:
        first = max(first, threshold)
    return [first, upper] if first <= upper else None


def audit_cache(archive):
    """Reconstruct identity hits and check the source overflow boundaries."""
    cache_dir = f"{RT33}/VCG-REGENERATION-CACHE-01"
    data = archive.receipt(f"{cache_dir}/evidence.json")
    archive.read(f"{cache_dir}/check.py")
    archive.check_inputs(data["pin"], data["source_sha256"])
    paired = archive.receipt(f"{RT33}/NATIVE-VCG-PAIRED-01/evidence.json")["subjects"]
    order = ("first", "exact-repeat", "real-wider-contract", "real-body-edit", "restored-exact",
             "alternate-renderer", "alternate-checker", "alternate-policy", "real-other-source", "restore-wider")
    assert set(order) == data["results"].keys()
    module_paths = {"Paths": "NATIVE-VCG-PATHS-01/Paths.lean", "Decoder": "NATIVE-VIR-LEAN-DECODER-01/Decoder.lean",
                    "Symbolic": "NATIVE-VCG-SYMBOLIC-PATHS-01/Symbolic.lean", "Emit": "NATIVE-VCG-SYMBOLIC-PATHS-01/Emit.lean"}
    modules = {key: data["source_sha256"][f"{RT33}/{path}"] for key, path in module_paths.items()}
    generation, proof = {}, {}
    observed = {}
    for name in order:
        row = data["results"][name]
        request, binding = row["request"], row["binding"]
        scope = request["scope"]
        assert any(binding == {key: entry["legacy"].get(key) for key in binding} for entry in paired.values())
        generation_input = {"modules": modules, "lean": data["tool_sha256"]["native"],
                            "schema": "scalar-path-generator/1", "subject": binding}
        generation_key = digest(generation_input)
        proof_key = digest(request)
        assert generation_key == row["generation_key"] == request["generation_key"]
        assert proof_key == row["request_sha256"]
        assert digest(binding) == request["request_subject"]
        assert digest(row["emitted"]) == request["generated_artifact_sha256"]
        assert sha256(row["proof"]["proof"].encode()).hexdigest() == row["proof"]["proof_sha256"]
        assert row["generation_hit"] == (generation_key in generation)
        assert row["proof_hit"] == (proof_key in proof)
        assert generation.get(generation_key, row["emitted"]) == row["emitted"]
        assert proof.get(proof_key, row["proof"]) == row["proof"]
        generation[generation_key] = row["emitted"]
        proof[proof_key] = row["proof"]

        lower, upper = binding["provided_domain"]
        assert (lower, upper) == (scope["lower"], scope["upper"])
        low_smt = f"(- {-lower})"
        expected = ["(set-logic QF_LIA)", "(declare-const n Int)",
                    f"(assert (and (<= {low_smt} n) (<= n {upper})))",
                    f"(assert {render_term(scope['formula'])})", "(check-sat)"]
        assert scope["wire"].splitlines() == ([""] if request["renderer"] == "spaced/1" else []) + expected
        threshold, delta = decode_body(binding["exact_source"])
        interval = independent_overflow(lower, upper, threshold, delta)
        if interval is None:
            assert row["proof"]["status"] == "checked-refutation" and row["witness"] is None
        else:
            lower_witness, upper_witness = interval
            assert row["proof"]["status"] == "checked-witness"
            assert lower_witness <= row["witness"] <= upper_witness
        # The narrow AST is checked against its exact source-derived lowering as well as at every boundary.
        high = I64[1]
        guard = f"(not (and (<= (- {-I64[0]}) (+ n {delta})) (<= (+ n {delta}) {high})))"
        if threshold is not None:
            assert threshold == 0
            guard = f"(and (not (< n {threshold})) {guard})"
        assert render_term(scope["formula"]) == guard
        split_points = [lower, upper, high - delta, high - delta + 1]
        if threshold is not None:
            split_points += [threshold - 1, threshold]
        for value in set(split_points):
            if lower <= value <= upper:
                wanted = interval is not None and interval[0] <= value <= interval[1]
                assert evaluate(scope["formula"], value) == wanted
        observed[name] = {"overflow_interval": interval, "generation_hit": row["generation_hit"],
                          "proof_hit": row["proof_hit"], "witness": row["witness"]}
    exact_hits = {field: sum(row[field] for row in observed.values()) for field in ("generation_hit", "proof_hit")}
    assert exact_hits == {"generation_hit": data["generation_hits"], "proof_hit": data["proof_hits"]}
    narrow, wide = (data["results"][name] for name in ("first", "real-wider-contract"))
    assert narrow["emitted"] == wide["emitted"]
    assert narrow["request"]["scope"]["formula"] == wide["request"]["scope"]["formula"]
    assert narrow["request_sha256"] != wide["request_sha256"]
    assert observed["first"]["overflow_interval"] is None
    assert observed["real-wider-contract"]["overflow_interval"] == [I64[1], I64[1]]
    return {"request_order": order, "exact_hits": exact_hits, "rows": observed,
            "same_formula_changed_domain_false_hit": True}


def compile_probe(archive, tools, padded_size):
    """Relink the tiny probe and parse its sole ELF load program header."""
    as_path, ld_path = [Path(shutil.which(name)).resolve() for name in ("as", "ld")]
    for name, binary in zip(("as", "ld"), (as_path, ld_path), strict=True):
        assert sha256(binary.read_bytes()).hexdigest() == tools[name]
    prefix = f"{RT38}/SEL4-X64-BOOT-QUALIFICATION-01"
    with TemporaryDirectory() as directory:
        root = Path(directory)
        for name in ("probe.S", "probe.ld"):
            (root / name).write_bytes(archive.read(f"{prefix}/{name}"))
        subprocess.run([as_path, "--64", "probe.S", "-o", "probe.o"], cwd=root, check=True)
        subprocess.run([ld_path, "-m", "elf_x86_64", "--build-id=none", "-T", "probe.ld",
                        "-o", "probe.elf", "probe.o"], cwd=root, check=True)
        elf = (root / "probe.elf").read_bytes()
    assert elf[:7] == bytes.fromhex("7f454c46020101")
    machine, = struct.unpack_from("<H", elf, 18)
    entry, program_offset = struct.unpack_from("<QQ", elf, 24)
    header_size, program_count = struct.unpack_from("<HH", elf, 54)
    assert (machine, header_size, program_count) == (62, 56, 1)
    kind, flags, offset, va, pa, file_len, mem_len, align = struct.unpack_from("<IIQQQQQQ", elf, program_offset)
    assert kind == 1 and flags == 5 and va == pa == entry and file_len == mem_len
    code = elf[offset:offset + file_len]
    assert len(code) == 14 and code[:2] == bytes.fromhex("49bf") and code[10:] == bytes.fromhex("f390ebfc")
    marker = int.from_bytes(code[2:10], "little")
    assert len(elf) < padded_size
    hasher = sha256(elf)
    for offset in range(len(elf), padded_size, 4096):
        hasher.update(bytes(min(4096, padded_size - offset)))
    return {"compact_sha256": sha256(elf).hexdigest(), "padded_sha256": hasher.hexdigest(),
            "padded_bytes": padded_size, "code_hex": code.hex(), "entry": entry, "marker": marker,
            "pause_address": entry + 10, "alignment": align}


def raw_boot_projection(raw, probe):
    """Interpret the captured Bochs registers and the two recorded page walks."""
    text = "\n".join(raw["debugger_breakpoint_and_registers"])
    regs = {}
    for key in ("CR0", "CR3", "CR4", "EFER"):
        regs[key.lower()] = int(re.search(rf"(?m)^{key}=0x([0-9a-f]+)", text)[1], 16)
    for key in ("rip", "r15"):
        regs[key] = int(re.search(rf"(?m)^{key}: ([0-9a-f_]+)$", text)[1].replace("_", ""), 16)
    selector = re.search(r"(?m)^cs:0x([0-9a-f]+), dh=0x([0-9a-f]+),", text)
    regs["cs"], regs["cs_access"] = (int(item, 16) for item in selector.groups())
    ring = regs["cs"] & 3
    assert (regs["cs_access"] >> 13) & 3 == ring == 3
    assert regs["cr0"] & (1 << 31)
    assert regs["cr4"] & (1 << 5) and regs["cr4"] & (1 << 17) and regs["efer"] & (1 << 10)
    pcid = regs["cr3"] & 0xFFF
    assert pcid == 1
    assert regs["rip"] == probe["pause_address"] and regs["r15"] == probe["marker"]
    assert {"pcid", "invpcid"} <= {line.split("]", 1)[-1].strip() for line in raw["selected_cpu_log"]}

    match = re.search(r"linear page (0x[0-9a-f]+) maps to physical page (0x[0-9a-f]+)", text)
    linear, physical = (int(item, 16) for item in match.groups())
    entries = [(key, int(value, 16)) for key, value in
               re.findall(r"(?m)^\s*(PML4|PDPE|PDE|PTE): 0x([0-9a-f]+)", text)]
    assert [key for key, _ in entries] == ["PML4", "PDPE", "PDE", "PTE", "PML4", "PDPE", "PDE"]
    assert all(value & 5 == 5 for _, value in entries[:4])
    leaf = entries[3][1]
    null_unmapped = entries[-1][1] & 1 == 0 and "physical address not available for linear 0x0000000000000000" in text
    assert null_unmapped and leaf & 7 == 7 and leaf >> 63 == 0
    assert physical == leaf & ~0xFFF and linear == regs["rip"] & ~0xFFF
    instruction = re.search(r"\[(0x[0-9a-f]+)\] [0-9a-f]+:[0-9a-f]+ .*pause +; f390", text)
    probe_physical = int(instruction[1], 16)
    assert probe_physical == physical + (regs["rip"] & 0xFFF)
    return {"registers": regs, "ring": ring, "pcid": pcid, "probe_physical_address": probe_physical,
            "page_walk": {"linear_page": linear, "physical_page": physical, "leaf_pte": leaf,
                          "null_page_unmapped": null_unmapped}}


def audit_boot(archive):
    """Bind the raw endpoints to the exact kernel and probe receipts."""
    prefix = f"{RT38}/SEL4-X64-BOCHS-BOOT-01"
    boot = archive.receipt(f"{prefix}/evidence.json")
    raw = archive.receipt(f"{prefix}/raw-observation.json")
    build = archive.receipt(f"{RT38}/SEL4-X64-BUILD-SCOPE-01/evidence.json")
    archive.check_inputs(boot["pin"], boot["inputs"])
    padded_sizes = {row["media"]["probe_bytes"] for row in boot["results"].values()}
    assert padded_sizes == {12 * 1024**2}
    probe = compile_probe(archive, boot["tool_artifacts"], padded_sizes.pop())
    assert boot["probe_marker"] == probe["marker"] and boot["probe_breakpoint"] == probe["pause_address"]
    results = {}
    for profile, result in boot["results"].items():
        assert result["kernel_elf"] == result["media"]["kernel_sha256"] == build["profiles"][profile]["elf_sha256"]
        assert result["media"]["unchanged_compact_probe_sha256"] == probe["compact_sha256"]
        assert result["media"]["probe_sha256"] == probe["padded_sha256"]
        for seed, profiles in raw.items():
            observed = raw_boot_projection(profiles[profile], probe)
            assert observed == {key: result[key] for key in observed}
            results[f"{seed}/{profile}"] = observed
    assert boot["proof_sessions_replayed"] == 0
    original = raw["seed_37"]["upstream-default"]
    refused = []
    for label, old, new in (
        ("pcide-cleared", "CR4=0x00170220", "CR4=0x00150220"),
        ("foreign-marker", "r15: 4c4c4d4c_50433939", "r15: 4c4c4d4c_50433938"),
        ("different-physical-frame", "PTE: 0x0000000000a21027", "PTE: 0x0000000000a22027"),
    ):
        modified = deepcopy(original)
        lines = modified["debugger_breakpoint_and_registers"]
        assert sum(old in line for line in lines) == 1
        modified["debugger_breakpoint_and_registers"] = [line.replace(old, new) for line in lines]
        try:
            raw_boot_projection(modified, probe)
        except AssertionError:
            refused.append(label)
        else:
            raise AssertionError(f"accepted mutated breakpoint evidence: {label}")
    return {"probe": probe, "samples": results, "in_memory_projection_controls_refused": refused}


def main():
    """Emit deterministic independent checks without invoking the original runners."""
    archive = Archive()
    checks = {"dimacs_lrat": audit_dimacs(archive), "scalar_cache": audit_cache(archive),
              "bochs_endpoints": audit_boot(archive)}
    docs = (f"{RT33}/RT-33-LLMLANG-LRAT-DIMACS.md", f"{RT33}/RT-33-VCG-REGENERATION-CACHE.md",
            f"{RT38}/RT-38-SEL4-X64-BOCHS-BOOT.md", "draft/adr/082-native-verification-ir-and-vcg.md",
            "draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md",
            "draft/adr/084-sel4-x64-end-to-end-verification.md")
    decision_status = {}
    for path in docs:
        text = archive.read(path).decode()
        if path.startswith("draft/adr/"):
            label = Path(path).name.split("-")[0]
            status = re.search(r"(?m)^- \*\*Status\*\* — (\w+)$", text)[1]
            assert status == {"082": "Accepted", "083": "Accepted", "084": "Proposed"}[label]
            decision_status[label] = status
    versions = {tool: subprocess.check_output([tool, "--version"], text=True).splitlines()[0]
                for tool in ("git", "as", "ld")}
    print(json.dumps({"pin": PIN, "input_sha256": archive.inputs, "python": platform.python_version(),
                      "tool_versions": versions, "decision_status": decision_status,
                      "checks": checks}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
