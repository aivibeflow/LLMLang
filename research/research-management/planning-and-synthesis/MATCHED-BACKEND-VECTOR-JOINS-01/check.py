"""Evaluate evidence joins over exact native and emulated checked-add profiles."""

import argparse
import ast
from base64 import b64decode
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
from random import Random
import re
import struct
import subprocess
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
RT = Path("research/compiler-and-translation/RT-13")
DOCS = Path("research/research-management")
ORACLE = RT.parent / "PROTOTYPES/LLVM-PRESERVATION-01"
HOST = "linux-x86_64-native"
GUEST = "linux-aarch64-user-guest"
MODES = {"aot_O0": "shared-llvm-debug-O0", "aot_O3": "shared-llvm-release-O3",
         "gnu_debug": "gcc-cpp-debug-Og", "rust_release": "rust-release-O3",
         "orc_O3": "llvm-orc-O3", "cranelift_speed": "cranelift-speed"}
WARM = ("aot_O0", "aot_O3", "orc_O3", "cranelift_speed")
RUNS = {
    "MATCHED-BACKEND-MODES-01": ("evidence", "replay"),
    "MODE-AARCH64-PORTABILITY-01": ("replay37", "replay91"),
    "CRANELIFT-AARCH64-PORTABILITY-01": ("replay37", "replay91"),
    "SEPARATE-AOT-AARCH64-01": ("replay37", "replay91"),
    "MODE-WARM-LOOP-01": ("37", "91"),
    "CRANELIFT-MATCHED-WARM-LOOP-01": ("37", "91"),
    "MODE-ORC-REGISTERED-ORIGINS-01": ("replay-37", "replay-91"),
    "MODE-ORIGIN-REFRESH-01": ("evidence",),
    "JIT-SHARED-CONFORMANCE-01": ("evidence",),
}
EDGES = {
    "DEP-007": "independent finite observation and stated policy",
    "DEP-012": "exact inputs and subject boundaries for reuse",
    "DEP-016": "preservation of status, value and ordered calls",
    "DEP-023": "lowering and checked source correspondence",
    "DEP-024": "runtime, ABI and loaded dependency boundaries",
    "DEP-035": "separate native and emulated portability scope",
    "DEP-039": "observation scope for conformance and compatibility",
}
ELF_HEADER = struct.Struct("<16sHHIQQQIHHHHHH")
ELF_SECTION = struct.Struct("<IIQQQQIIQQ")


def fingerprint(data):
    """Identify exact retained bytes."""
    return {"sha256": sha256(data).hexdigest(), "bytes": len(data)}


def archive(checkout):
    """Pin original evidence, existing completion ledger and dependency material to Git blobs."""
    paths = [RT / name / f"{run}.json" for name, names in RUNS.items() for run in names]
    paths += [ORACLE / name for name in ("integer_fixture.py", "llvm_integer_probe.py", "checked_add_replay.py")]
    paths += [RT / "cranelift-checked-add/run.py", RT / "MODE-AARCH64-PORTABILITY-01/run.py",
              RT / "CRANELIFT-AARCH64-PORTABILITY-01/build.sh", RT / "SEPARATE-AOT-AARCH64-01/run.py",
              RT / "MODE-COMPARISON-COMPLETION-01/evidence.json", RT / "MATCHED-BACKEND-MODES-01/criteria.json",
              DOCS / "RESEARCH-DEPENDENCY-MAP.md", DOCS / "RESEARCH-OPTION-MATRIX-01.md",
              DOCS / "registry/synthesis.json", Path("draft/src/server/main.rs")]
    records, pinned = {}, {}
    for path in paths:
        key = f"{PROTOCOL['baseline']}:{path}"
        oid = subprocess.check_output(["git", "-C", checkout, "rev-parse", key], text=True, timeout=20).strip()
        content = subprocess.check_output(["git", "-C", checkout, "cat-file", "blob", oid], timeout=20)
        records[str(path)] = json.loads(content) if path.suffix == ".json" else content.decode()
        pinned[str(path)] = fingerprint(content) | {"git_blob": oid}
    dependencies = records[str(DOCS / "RESEARCH-DEPENDENCY-MAP.md")]
    for edge in EDGES:
        assert re.search(r"^\| " + edge + r" \|", dependencies, re.MULTILINE)
    vectors = records[str(DOCS / "RESEARCH-OPTION-MATRIX-01.md")]
    assert all(tag in vectors for tag in ("C1 —", "C2 —", "C3 —", "C4 —", "B-A", "B-B", "B-C"))
    return records, pinned


def arithmetic_oracle(read, files, pins):
    """Regenerate the finite ordinary integer and ordered-effect reference independently."""
    original, = read("JIT-SHARED-CONFORMANCE-01")
    for source, digest in original["oracle_sources_sha256"].items():
        assert pins[str(ORACLE / source)]["sha256"] == digest
    syntax = ast.parse(files[str(ORACLE / "integer_fixture.py")])
    source, = [node.value for node in syntax.body if isinstance(node, ast.Assign)
               and isinstance(node.targets[0], ast.Name) and node.targets[0].id == "SOURCE"]
    fixture = ast.literal_eval(source).replace("operation", "checked_sadd")
    assert sha256(fixture.encode()).hexdigest() == original["fixture_source_sha256"]
    edges = (0, 1, 2, 3, 0x7ffffffe, 0x7fffffff, 0x80000000, 0x80000001, 0xfffffffe, 0xffffffff)
    enables = (0, 1, 2, 0x80000000, 0xffffffff)
    vectors = list(product(edges, edges, enables))
    random = Random(20261124)
    vectors.extend((random.getrandbits(32), random.getrandbits(32), random.choice(enables)) for _ in range(4096))
    inputs = "".join(f"{a} {b} {flag}\n" for a, b, flag in vectors)
    assert len(vectors) == original["vectors_per_policy_and_profile"] == 4596
    assert sha256(inputs.encode()).hexdigest() == original["input_sha256"]

    def signed(word):
        return word if word < 2 ** 31 else word - 2 ** 32

    outputs = []
    for a, b, mode in vectors:
        total = signed(a) + signed(b) if mode else signed(b)
        if not -(2 ** 31) <= total < 2 ** 31:
            outputs.append({"status": 1, "out_slot": 0xabad1234, "effects": [a]})
        else:
            value = total % (2 ** 32)
            outputs.append({"status": 0, "out_slot": value, "effects": [a, value]})
    encoded = json.dumps(outputs, sort_keys=True, separators=(",", ":")).encode()
    checked = sha256(encoded).hexdigest()
    reverse_differences = sum(output["effects"] != output["effects"][::-1] for output in outputs)
    assert checked == original["reference_sha256"] and reverse_differences == 3661
    return [original["fixture_source_sha256"], original["input_sha256"], checked, len(outputs), reverse_differences]


def ordinary_boundary(files):
    """Extract actual build-package public argument and variant fields."""
    source = files["draft/src/server/main.rs"]
    request = source.split('            "build_package",', 1)[1].split("                false,", 1)[0]
    fields = sorted(set(re.findall(r'\("([a-z_]+)",', request)))
    assert {"snapshot_id", "target", "artifact_kind", "runtime_profile", "optimize"} <= set(fields)
    assert not {"backend", "jit", "llvm", "cranelift"} & set(fields)
    return {"request_fields": fields, "backend_mode_selector": None}


def field(rows, key):
    """Return a named value only after both build-root observations agree."""
    first, second = (row[key] for row in rows)
    assert first == second, key
    return first


def origin(artifact, sidecar, positions, source_map=None):
    """Preserve selected ELF, debug companion and origin observation as exact roles."""
    assert [position["origin"] for position in positions] == [2, 7]
    return {"artifact_sha256": artifact, "sidecar": sidecar, "positions": positions, "source_map": source_map}


def load_native(read):
    """Separate whole-process native receipts from the exact warm driver cohort."""
    runs = read("MATCHED-BACKEND-MODES-01")
    warm = read("CRANELIFT-MATCHED-WARM-LOOP-01")
    earlier_warm = read("MODE-WARM-LOOP-01")
    source = field(runs, "source_sha256")
    trace = field(runs, "oracle_sha256")
    inputs = field(runs, "inputs_sha256")
    assert field(warm, "input_sha256") == field(earlier_warm, "input_sha256") == inputs
    assert field(warm, "reference_sha256") == field(earlier_warm, "reference_sha256") == trace
    for value, earlier in zip(warm, earlier_warm, strict=True):
        assert value["oracle_table_sha256"] == earlier["oracle_table_sha256"]
        assert value["shared_driver_sha256"] == earlier["shared_driver_object_sha256"]
        assert value["host"] == earlier["host"] and value["affinity"] == earlier["affinity"]
        assert value["timed_calls"] == earlier["calls_per_timed_sample"] == 4596000
        assert value["negative_controls"] == dict.fromkeys(WARM, 3661)
    context = {"execution": HOST, "driver_sha256": field(warm, "shared_driver_sha256"),
               "oracle_table_sha256": field(warm, "oracle_table_sha256"),
               "host_kernel": field(warm, "host"), "cpu": field(warm, "cpu_model"),
               "affinity": field(warm, "affinity"), "calls": field(warm, "timed_calls"),
               "warmup_calls": field(warm, "warm_calls"), "interval": "in-process-common-driver"}
    result = {}
    for name, profile in MODES.items():
        parts = [row["profiles"][profile] for row in runs]
        for run in runs:
            samples = [row for row in run["samples"] if row["profile"] == profile]
            assert len(samples) == 5 and all(row["cases"] == 4596 and row["trace_sha256"] == trace for row in samples)
            assert run["diagnostics"][profile]["mismatches"] == 3661
        if name.startswith(("aot_", "gnu_", "rust_")):
            elf = field(parts, "elf")["sha256"]
            generated = field(parts, "generated_input_sha256")
            origins = origin(elf, field(parts, "debug_link"), field(parts, "callback_locations"),
                             field(parts, "sidecar_source_map"))
            loads = field(parts, "needed")
        else:
            key = "orc" if name == "orc_O3" else "cranelift"
            tool = field([row["tools"] for row in runs], key)
            elf, loads = tool["sha256"], tool["needed"]
            generated, origins = parts[0].get("input_sha256"), None
        artifact = None
        if name in WARM:
            artifacts = [row["artifacts"][name] for row in warm]
            artifact = {key: field(artifacts, key) for key in ("file_sha256", "loaded_dependencies")}
            if name in earlier_warm[0]["reference_artifacts"]:
                previous = [row["reference_artifacts"][name] for row in earlier_warm]
                assert field(previous, "files") == artifact["file_sha256"]
        result[profile] = {"target": HOST, "finite": [source, inputs, trace, 4596, 3661],
                           "fresh_executable_or_launcher": elf, "generated_input": generated, "origin": origins,
                           "declared_needed": loads, "warm": context if artifact else None,
                           "exact_loaded": artifact["loaded_dependencies"] if artifact else None,
                           "warm_executable_or_launcher": artifact["file_sha256"][0] if artifact else None}
    return result


def load_guest(read, native):
    """Match all six guest records against exact driver, QEMU, loader and semantic targets."""
    shared = read("MODE-AARCH64-PORTABILITY-01")
    separate = read("SEPARATE-AOT-AARCH64-01")
    crane = read("CRANELIFT-AARCH64-PORTABILITY-01")
    driver = field(shared, "common_driver_sha256")
    tool = field(shared, "tool_hashes")["qemu-aarch64"]
    loader = field(shared, "guest_loader_sha256")
    same_corpus = next(iter(native.values()))["finite"]
    assert (field(shared, "case_sha256"), field(shared, "reference_sha256")) == tuple(same_corpus[1:3])
    assert (field(separate, "fixture_sha256"), field(separate, "oracle_sha256")) == tuple(same_corpus[1:3])
    assert (field(crane, "fixture_sha256"), field(crane, "oracle_sha256")) == tuple(same_corpus[1:3])
    warm_checksum, timed_checksum = 82724185366951500, 165448370733903000
    result = {}
    for row, aot, jit in zip(shared, separate, crane, strict=True):
        assert row["tool_hashes"]["qemu-aarch64"] == aot["tools"]["qemu-aarch64"] == jit["qemu_sha256"] == tool
        assert aot["guest_loader_sha256"] == jit["loader_sha256"] == loader
        assert aot["driver_sha256"] == jit["driver_sha256"] == driver
        assert aot["target"] == jit["target"] == row["emulated_abi"] == "aarch64-unknown-linux-gnu"
        assert aot["calls"] == jit["calls"] == 4596000
        assert aot["cases"] == jit["cases"] == 4596
        for sample in row["samples"].values():
            assert sample["retained_reference_cases"] == 4596 and sample["reversed_effect_mismatches"] == 3661
            assert (sample["warm_checksum"], sample["timed_checksum"]) == (warm_checksum, timed_checksum)
        for name, sample in aot["profiles"].items():
            assert aot["controls"][name]["reverse_mismatches"] == 3661
            assert (sample["warm_checksum"], sample["timed_checksum"]) == (warm_checksum, timed_checksum)
        assert jit["observations"]["reverse"]["mismatches"] == 3661
        reference = jit["observations"]["reference"]
        assert (reference["warm_checksum"], reference["timed_checksum"]) == (warm_checksum, timed_checksum)
    context = {"execution": GUEST, "driver_sha256": driver, "qemu_sha256": tool, "loader_sha256": loader,
               "guest_triple": field(shared, "emulated_abi"), "calls": 4596000, "warmup_calls": 2298000,
               "interval": "in-process-common-driver"}
    assert set(shared[0]["runtimes"]) == set(shared[1]["runtimes"])
    for name, profile in MODES.items():
        origins, generated = None, None
        if name in shared[0]["runtimes"]:
            artifacts = [replay["runtimes"][name] for replay in shared]
            elf = [row["binary_sha256"] for row in artifacts]
            dependencies = field(artifacts, "dependencies")
        elif name == "cranelift_speed":
            elf, dependencies = [field(crane, "elf_sha256")] * 2, field(crane, "guest_dependencies")
        else:
            left, right = (data["profiles"][name] for data in separate)
            stable = ("debug_link", "callback_pcs", "llmlang_origin_lines", "origins",
                      "runtime_dependencies", "source_sha256")
            assert all(left[key] == right[key] for key in stable)
            elf, dependencies = [left["binary_sha256"], right["binary_sha256"]], left["runtime_dependencies"]
            generated = left["source_sha256"]
            assert generated == native[profile]["generated_input"] and elf[0] != native[profile]["fresh_executable_or_launcher"]
            positions = [{"pc": pc, "recorded": recorded, "origin": line}
                         for pc, recorded, line in zip(left["callback_pcs"], left["origins"], left["llmlang_origin_lines"],
                                                       strict=True)]
            origins = [origin(item, left["debug_link"], positions) for item in elf]
        assert dependencies["/lib/ld-linux-aarch64.so.1"] == loader
        result[profile] = {"target": GUEST, "finite": same_corpus, "warm": context,
                           "warm_executable_or_launcher": elf, "exact_loaded": dependencies, "origin": origins,
                           "generated_input": generated}
    return result


def outcome(left, right, key):
    """Classify exact bounded evidence independently for one named request kind."""
    a, b = left[key], right[key]
    if a is None or b is None:
        return "missing-evidence"
    if key != "finite" and left["target"] != right["target"]:
        return "incompatible-context"
    return "bounded-match" if a == b else "incompatible-context"


def joins(native, guest):
    """Test all ordered pairs with no inference from a successful unrelated requirement."""
    subjects = {f"{target}/{profile}": row for target, data in ((HOST, native), (GUEST, guest))
                for profile, row in data.items()}
    requirements = ("finite", "warm", "exact_loaded", "origin")
    rows = []
    for (left, a), (right, b) in product(subjects.items(), repeat=2):
        rows.append({"left": left, "right": right, **{key: outcome(a, b, key) for key in requirements}})
    return subjects, rows, {key: dict(Counter(row[key] for row in rows)) for key in requirements}


def sections(content):
    """Independent little-endian ELF64 parsing for original ORC symbol carriers."""
    header = ELF_HEADER.unpack_from(content)
    assert header[0][:6] == b"\x7fELF\x02\x01" and header[-3] == ELF_SECTION.size
    entries = [ELF_SECTION.unpack_from(content, header[6] + index * ELF_SECTION.size) for index in range(header[-2])]
    names = entries[header[-1]]
    table = content[names[4]:names[4] + names[5]]
    result = {table[name:table.index(b"\0", name)].decode(): content[offset:offset + size]
              for name, kind, flags, addr, offset, size, *_ in entries if kind != 8}
    return header[2], result


def actual_symbol_files(read, native, readelf):
    """Re-open real recorded registered ELFs and inspect their decoded line origins."""
    registered = read("MODE-ORC-REGISTERED-ORIGINS-01")
    launcher = field([row["tools"] for row in registered], "probe")["sha256"]
    timed = native["llvm-orc-O3"]["warm_executable_or_launcher"]
    fresh = native["llvm-orc-O3"]["fresh_executable_or_launcher"]
    assert launcher not in (timed, fresh)
    rows = []
    with TemporaryDirectory(prefix="rt13-origin-") as directory:
        for replay in registered:
            decoded = {}
            for phase, item in replay["phases"].items():
                archive = b64decode(item["registered_elf_base64"], validate=True)
                machine, segments = sections(archive)
                assert machine == 62 and fingerprint(archive) == item["symbol_file"]
                assert fingerprint(segments[item["text_section"]]) == item["text"]
                assert fingerprint(segments[".debug_line"]) == item["dwarf_line_table"]
                path = Path(directory) / "symbol.elf"
                path.write_bytes(archive)
                lines = subprocess.check_output([readelf, "--debug-dump=decodedline", path], text=True, timeout=10)
                rows_at_addresses = sorted((int(row[2], 0), int(row[1])) for row in re.finditer(
                    r"checked_add\.fixture\s+(\d+)\s+(0x[0-9a-f]+|0)(?:\s|$)", lines
                ))
                expected = [site["line"] for site in item["callback_sites"]]
                offsets = [site["offset"] for site in item["callback_sites"]]
                decoded_lines = [max(row for row in rows_at_addresses if row[0] <= offset)[1] for offset in offsets]
                assert expected == decoded_lines == ([2, 7] if phase == "base" else [2, 9])
                assert item["register_action"] == 1 and item["unregister_action"] == 2 and item["removed"]
                decoded[phase] = {"elf": item["symbol_file"], "machine": machine, "text": item["text"],
                                  "line_table": item["dwarf_line_table"], "callback_origins": expected,
                                  "checked_callback_offsets": offsets, "decoded_dwarf_lines": decoded_lines}
            assert decoded["base"]["text"] == decoded["edit"]["text"]
            assert decoded["base"]["line_table"] != decoded["edit"]["line_table"]
            assert decoded["base"]["elf"] != decoded["edit"]["elf"]
            rows.append(decoded)
    return {"observed_registration_launcher": launcher, "native_fresh_launcher": fresh,
            "native_timed_warm_launcher": timed, "exact_archived_symbol_files": rows}


def stale_origin(read):
    """Show equal compiled bytes cannot qualify an older external origin mapping."""
    recorded, = read("MODE-ORIGIN-REFRESH-01")
    expected = recorded["expected_positions"]
    row = recorded["aot"]["rust-release-O3"]
    base, edit = (row["builds"][phase] for phase in ("base", "edit"))
    for name in ("generated_input", "elf", "detached", "object", "text", "observations"):
        assert base[name] == edit[name]
    assert base["source_map"] != edit["source_map"]
    assert [item["origin"] for item in base["locations"]] == expected["base"]
    assert [item["origin"] for item in edit["locations"]] == expected["edit"]
    assert row["stale_positions"] == expected["base"] and not row["stale_matches"]
    return {"same_executable_and_debug_sidecar": True, "equal_full_finite_observation": True,
            "base": base["source_map"], "edit": edit["source_map"], "stale_rejected": True}


def disk_cranelift(path, native, readelf):
    """Read, without executing, the optional exact retained native launcher."""
    if path is None:
        return None
    profile = native["cranelift-speed"]
    contents = path.read_bytes()
    identity = fingerprint(contents)
    assert identity["sha256"] == profile["fresh_executable_or_launcher"]
    elf_machine, _ = sections(contents)
    needed = subprocess.check_output([readelf, "-Wd", path], text=True, timeout=10)
    dependencies = re.findall(r"Shared library: \[([^]]+)\]", needed)
    assert elf_machine == 62 and dependencies == profile["declared_needed"]
    return {"identity": identity, "elf_machine": elf_machine, "dt_needed": dependencies}


def main():
    """Emit exact subject matrices, independent artefact observations and counters."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--readelf", type=Path, required=True)
    parser.add_argument("--native-cranelift", type=Path)
    args = parser.parse_args()
    records, pinned = archive(args.checkout.resolve())

    def read(family):
        return [records[str(RT / family / f"{name}.json")] for name in RUNS[family]]

    measured = arithmetic_oracle(read, records, pinned)
    native = load_native(read)
    assert all(row["finite"] == measured for row in native.values())
    guest = load_guest(read, native)
    subjects, comparisons, summary = joins(native, guest)
    material = actual_symbol_files(read, native, args.readelf)
    output = {"sources": pinned, "edges": EDGES, "subjects": subjects, "joins": comparisons, "summary": summary,
              "registered_elf_control": material, "stale_origin_control": stale_origin(read),
              "ordinary_request": ordinary_boundary(records), "independent_finite_oracle": measured,
              "retained_native_probe": disk_cranelift(args.native_cranelift, native, args.readelf),
              "readelf": fingerprint(args.readelf.read_bytes())}
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
