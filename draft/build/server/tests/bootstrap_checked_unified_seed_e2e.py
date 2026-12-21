"""Emit the current unified compiler using standalone Stage 0."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess

from bootstrap_current_unified_boundary_e2e import COMPILER, probe, source_frame, stored_value
from bootstrap_renderer_reference import render
from bootstrap_stock_launcher_process_e2e import CAPACITY_LSX, execute
from stage0_kernel_e2e import link_kernel

PROFILE = "llmlang.stage0.linux-x86_64.checked-unified.v1"


def select_bindings(interfaces, rows, source_rows):
    chosen = []
    for row in rows:
        if row["package_name"] == COMPILER:
            interface = interfaces[row["interface_hash"]]
            chosen.append({
                "interface": interface["name"],
                "implementation": row["impl_hash"],
                "required_contract": interface["publicContractHash"],
            })
    assert len(chosen) == source_rows
    return {"entry_point": f"{COMPILER}.main", "bindings": chosen}


def project_capacity(compiler, tables, pin, output):
    keys, frame = source_frame(tables, pin)
    symbol = f"pinned_{keys[0]}_{keys[1]}"
    rust = render(CAPACITY_LSX, False, 255)
    prefix = b"pub fn scalar"
    assert rust.startswith(prefix)
    expected = f"fn {symbol}".encode() + rust[len(prefix):]
    controls = {"exact": (keys, frame, 0, expected), "truncated": (keys, frame[:-1], 1, b"")}
    for index, name in enumerate(("implementation", "contract", "signature")):
        controls[f"wrong-{name}"] = (keys[:index] + ("0" * 64,) + keys[index + 1:], frame, 1, b"")
    evidence = {}
    for label, (request, data, status, stdout) in controls.items():
        item, result = probe(compiler, ["project-helper", *request], output, f"capacity-{label}", data)
        assert (result.returncode, result.stdout, result.stderr) == (status, stdout, b""), result
        evidence[label] = item
    return evidence, expected, symbol


def verify_capacity_output(work, rust, symbol, level):
    body = f"""
fn main() {{
    let samples = [i32::MIN, -5, -1, 0, 1, 5, i32::MAX];
    for length in samples {{
        for capacity in samples {{
            assert_eq!({symbol}(length, capacity), Some(i32::from(length <= capacity)));
        }}
    }}
}}
""".encode()
    work.mkdir()
    executable = link_kernel(work, rust + body, level=level)
    subprocess.run([executable], check=True, timeout=10)


def check(stage0, cold, observer, output):
    completed = json.loads((cold / "boundary.json").read_bytes())
    bundle = output / "bundle"
    shutil.copytree(cold / "bundle", bundle)
    index = {**completed["bundle"], "profile": PROFILE}
    wire = bundle / "stage0-bundle.pb"
    bindings = output / "binding-selection.json"
    interfaces = json.loads((cold / "file" / "interfaces.json").read_bytes())
    catalog = select_bindings(interfaces, completed["file"]["O0"]["build_inputs"]["bindings"],
                              completed["source_rows"])
    bindings.write_text(json.dumps(catalog, sort_keys=True) + "\n")
    args = [bundle, "--binding-selection", bindings]

    def refuse(label, candidate, message, command=args):
        wire.write_bytes(stored_value(candidate))
        item, result = probe(stage0, command, output, label)
        assert (result.returncode, result.stdout) == (1, b""), result
        assert message in result.stderr, result
        return item

    failures = {}
    failures["legacy_profile"] = refuse("legacy-profile", completed["bundle"],
                                        b"Stage 0 does not support local constants")
    failures["root"] = refuse("wrong-root", {**index, "package": {**index["package"], "version_hash": "0" * 64}},
                              b"bundle publication pin mismatch")
    providers = index["dependencies"]
    wrong_provider = [{**providers[0], "version_hash": "0" * 64}, *providers[1:]]
    failures["provider"] = refuse("wrong-provider", {**index, "dependencies": wrong_provider},
                                  b"bundle publication pin mismatch")
    failures["duplicate_provider"] = refuse("duplicate-provider", {**index, "dependencies": [providers[0], *providers]},
                                            b"duplicate package in checked Stage 0 bundle")
    failures["missing_provider"] = refuse("missing-provider", {**index, "dependencies": providers[:-1]},
                                          b"stdlib")
    failures["missing_binding_selection"] = refuse("missing-selection", index,
                                                   b"requires an explicit binding selection", [bundle])
    first, *rest = catalog["bindings"]
    bindings.write_text(json.dumps({**catalog, "bindings": [{**first, "implementation": "0" * 64}, *rest]}))
    failures["binding"] = refuse("wrong-binding", index, b"selected binding pin mismatch")
    bindings.write_text(json.dumps(catalog, sort_keys=True) + "\n")
    wire.write_bytes(b"\0")
    malformed, result = probe(stage0, args, output, "malformed-bundle")
    assert (result.returncode, result.stdout) == (1, b"") and result.stderr, result
    failures["malformed"] = malformed
    wire.write_bytes(stored_value(index))
    emission, result = probe(stage0, args, output, "checked-stage0")
    assert (result.returncode, result.stderr) == (0, b""), result.stderr
    rust = result.stdout
    digest = completed["file"]["O0"]["build_inputs"]["generated_source_sha256"]
    assert sha256(rust).hexdigest() == digest
    for store in ("file", "sqlite"):
        assert rust == (cold / store / f"{digest}.rs").read_bytes()
    # The package reader admits the larger named row independently of the
    # stock process's framed command receive window.
    multi, = (row["implementation"] for row in catalog["bindings"]
              if row["interface"] == f"{COMPILER}.command_multi")
    tables = {name: json.loads((cold / "file" / f"{name}.json").read_bytes())
              for name in ("functions", "function_signatures")}
    _, frame = source_frame(tables, multi)
    assert len(frame) >= 98305
    assert f"fn llmlang_source_{multi} (".encode() in rust
    repeated, repeat = probe(stage0, args, output, "checked-stage0-repeat")
    assert (repeat.returncode, repeat.stdout, repeat.stderr) == (0, rust, b""), repeat.stderr
    print("Standalone Stage 0 emitted the exact checked native Rust", digest, flush=True)

    capacity, = (row["implementation"] for row in catalog["bindings"]
                 if row["interface"] == f"{COMPILER}.capacity")
    projected = {}
    for store in ("file", "sqlite"):
        for level in ("O0", "O3"):
            work = output / f"cold-{store}-{level}"
            work.mkdir()
            executable = completed[store][level]["artifact"]
            projected[f"{store}-{level}"], _, _ = project_capacity(executable, tables, capacity, work)

    runs = {}
    for level in (0, 3):
        work = output / f"o{level}"
        work.mkdir()
        compiler = link_kernel(work, rust, level=level, short_diagnostics=True)
        execute(compiler, observer, work)
        projected[f"seed-O{level}"], helper, symbol = project_capacity(compiler, tables, capacity, work)
        verify_capacity_output(work / "emitted-capacity", helper, symbol, level)
        runs[f"O{level}"] = sha256(compiler.read_bytes()).hexdigest()
        print(f"Stage 0-produced compiler passed maintained O{level} process cases", flush=True)
    (output / "checked-seed.json").write_text(json.dumps({
        "publication": index["package"], "bindings": len(catalog["bindings"]), "emission": emission,
        "command_multi": {"implementation": multi, "frame_bytes": len(frame),
                          "frame_sha256": sha256(frame).hexdigest()},
        "capacity": {"implementation": capacity, "projections": projected},
        "repeat": repeated, "refusals": failures, "stage1_executables": runs, "stage2_linked": False,
    }, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("stage0", "cold_replay", "reservation_fault_observer", "output"):
        parser.add_argument(field, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    args.output.mkdir()
    check(args.stage0.resolve(strict=True), args.cold_replay.resolve(strict=True),
          args.reservation_fault_observer.resolve(strict=True), args.output.resolve(strict=True))
