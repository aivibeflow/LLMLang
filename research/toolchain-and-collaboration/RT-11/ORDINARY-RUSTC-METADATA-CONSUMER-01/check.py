"""Reproduce exact ordinary archives and exercise stock downstream Rust consumers."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import re
from shutil import copyfile
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

from header import extract

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "ORDINARY-RUSTC-INCREMENTAL-01"
KEPT = ("warm_base", "warm_edited", "fresh_edited")
STATES = (0, 0, 7, 0, 0, 7, 1, 2, 7, 0, 0, 7, 1, 2, 7)
STATE_OUTPUT = ",".join(map(str, STATES)) + "\n"


def load():
    """Load exact prior runner and archived observations."""
    spec = importlib.util.spec_from_file_location("ordinary_incremental", PRIOR / "check.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module, json.loads((PRIOR / "replay-37.json").read_bytes())


def capture(args, module, archived, scratch):
    """Copy complete ordinary outputs without modifying tool or selected build request."""
    prior, author, _, _ = module.load(args.checkout, args.server)
    import mcp_e2e as mcp
    original = module.run_build
    kept = {}
    exports = {}
    next_routes = iter(module.ROUTES)

    def intercepted(client, *arguments):
        label = next(next_routes)
        normal_call = client.call

        def record_call(name, request):
            response = normal_call(name, request)
            assert name == "build_package"
            if label in KEPT:
                dest = scratch / label
                dest.mkdir()
                kept[label] = dest / "libllmlang_native.rlib"
                copyfile(response["artifact"], kept[label])
                exports[label] = response["exports"]
            return response

        with patch.object(client, "call", side_effect=record_call):
            return original(client, *arguments)

    source = scratch / "upstream"
    source.mkdir()
    try:
        with patch.object(module, "run_build", side_effect=intercepted):
            versions, refusal, observed = module.one_seed(args, prior, author, mcp, source)
    finally:
        mcp.shutdown_suite_daemons()
    for version, expected in archived["versions"].items():
        actual = json.loads(json.dumps(versions[version]))
        excluded = {"consumer_snapshot", "provider_snapshot", "published_state_obligations"}
        for key in expected.keys() - excluded:
            assert actual[key] == expected[key], (version, key, actual[key], expected[key])
        shape = ("kind", "callerImplHash", "structImplHash")
        for row in (actual, expected):
            row["obligation_shape"] = sorted(tuple(item[key] for key in shape)
                                             for item in row["published_state_obligations"])
        assert actual["obligation_shape"] == expected["obligation_shape"], "ordinary obligation structure"
    assert json.loads(json.dumps(refusal)) == archived["initial_rejected"], "ordinary refusal"
    for label, route in observed.items():
        expected = archived["observations"][label]
        assert all(route[key] == expected[key] for key in ("archive", "archive_members", "probe"))
        assert route["compiler"]["source_sha256"] == expected["compiler"]["source_sha256"]
    for label, path in kept.items():
        assert prior.identity(path) == archived["observations"][label]["archive"]
    assert exports["warm_edited"] == exports["fresh_edited"] and exports["warm_base"] != exports["warm_edited"]
    snapshots = {v: {key: {"prior": archived["versions"][v][key], "replay": actual[key]}
                     for key in ("consumer_snapshot", "provider_snapshot")}
                 for v, actual in versions.items()}
    return kept, exports, prior.identity, snapshots


def names(exports):
    """Read only the two exact public names exported by the ordinary fixture."""
    result = {}
    for name in ("make", "update"):
        selected = exports[f"state_migrate_consumer.{name}"]
        assert re.fullmatch(r"[A-Za-z_]\w*", selected)
        result[name] = selected
    return result


def source_for(exports):
    """Create one downstream metadata-visible API and a stateful generic exercise."""
    selected = names(exports)
    generic = """use llmlang_native::{$MAKE as make, $UPDATE as update};

fn exercise<T, Make, Update, Observe>(make: Make, update: Update, observe: Observe) -> [i64; 15]
where
    Make: Fn() -> T,
    Update: Fn(&mut T),
    Observe: Fn(&T) -> [i64; 3],
{
    let (mut a, mut b) = (make(), make());
    let a0 = observe(&a);
    let b0 = observe(&b);
    update(&mut a);
    let a1 = observe(&a);
    let b1 = observe(&b);
    update(&mut b);
    let b2 = observe(&b);
    [a0, b0, a1, b1, b2].concat().try_into().unwrap()
}

pub fn run() -> [i64; 15] {
    exercise(make, update, |owner| [owner.left.base.lower, owner.left.base.upper, owner.reserve])
}
"""
    return generic.replace("$MAKE", selected["make"]).replace("$UPDATE", selected["update"])


def emit_driver(function):
    """Print the checked states from either a direct or a transitive dependency."""
    return f"""
fn main() {{
    let values = {function}();
    println!("{{}}", values.iter().map(i64::to_string).collect::<Vec<_>>().join(","));
}}
"""


def compile_case(rustc, workspace, identity, source, flags, binary, expected_diagnostic=None):
    """Compile at one stable path and record aligned diagnostics and exact outputs."""
    path = workspace / "consumer.rs"
    path.write_text(source, encoding="utf-8")
    dest = workspace / "consumer-output"
    dest.unlink(missing_ok=True)
    fixed = ["--edition=2021", "--target", "x86_64-unknown-linux-gnu", "--color", "never",
             "--error-format=json", "--remap-path-prefix", f"{workspace}=/consumer", "-C", "opt-level=3"]
    result = subprocess.run([rustc, *fixed, *flags, path.name, "-o", dest.name],
                            cwd=workspace, capture_output=True, text=True, timeout=60)
    diagnostics = [json.loads(line) for line in result.stderr.splitlines() if line.startswith("{")]
    errors = [{"code": item["code"]["code"] if item.get("code") else None, "message": item["message"]}
              for item in diagnostics if item.get("level") == "error"]
    if expected_diagnostic is None:
        assert result.returncode == 0 and dest.is_file() and not errors, result.stderr
    else:
        observed_codes = {error["code"] for error in errors}
        assert result.returncode != 0 and observed_codes.intersection(expected_diagnostic), result.stderr
    record = {"source": source, "source_sha256": sha256(source.encode()).hexdigest(),
              "exit": result.returncode, "errors": errors,
              "compiled": identity(dest) if dest.exists() else None}
    if binary and result.returncode == 0:
        record["stdout"] = subprocess.check_output([dest], cwd=workspace, text=True, timeout=20)
        assert record["stdout"] == STATE_OUTPUT, record
    return record, dest


def finish(args, scratch, kept, exports, identity):
    """Exercise direct and transitive API semantic boundaries and negative revisions."""
    work = scratch / "consumer"
    work.mkdir()
    edited = ("warm_edited", "fresh_edited")
    source = source_for(exports["warm_edited"])
    clauses = {}
    bridges = {}

    def run(name, lib, actual_source, flags, diags=None, bridge=None):
        rustflags = ["--extern", f"llmlang_native={lib}"]
        if bridge is not None:
            rustflags = ["--extern", f"bridge={bridge}", "-L", f"dependency={lib.parent}"]
        is_binary = "--crate-type" not in flags
        row, binary = compile_case(args.rustc, work, identity, actual_source, [*flags, *rustflags], is_binary, diags)
        row["provider"] = identity(lib)
        if bridge is not None:
            row["bridge"] = identity(bridge)
        clauses[name] = row
        return binary

    metadata_flags = ["--crate-name", "type_probe", "--crate-type", "rlib", "--emit", "metadata"]
    bridge_flags = ["--crate-name", "bridge", "--crate-type", "rlib"]
    for route in edited:
        library = kept[route]
        run("type_" + route, library, source, metadata_flags)
        run("direct_" + route, library, source + emit_driver("run"), ["--crate-name", "direct_probe"])
        bridge = run("bridge_" + route, library, source, bridge_flags)
        bridges[route] = library.parent / "libbridge.rlib"
        copyfile(bridge, bridges[route])

    baseline = kept["warm_base"]
    run("type_v1_symbols_v1_archive", baseline, source_for(exports["warm_base"]), metadata_flags)
    run("type_v2_symbols_v1_archive", baseline, source, metadata_flags, {"E0432"})
    for bridge_name, bridge in bridges.items():
        for provider_name in edited:
            run(f"transitive_{bridge_name}_with_{provider_name}", kept[provider_name], emit_driver("bridge::run"),
                ["--crate-name", "transitive_probe"], bridge=bridge)
        run(f"transitive_{bridge_name}_with_v1", baseline, emit_driver("bridge::run"),
            ["--crate-name", "transitive_probe"], {"E0460", "E0463"}, bridge=bridge)
    return clauses


def main():
    """Capture exact archived inputs before checking any downstream outcomes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--rustc", type=Path, required=True)
    parser.add_argument("--ar", type=Path, default=Path("/usr/bin/ar"))
    parser.add_argument("--nm", type=Path, default=Path("/usr/bin/nm"))
    args = parser.parse_args()
    for name in vars(args):
        setattr(args, name, getattr(args, name).resolve())
    module, archived = load()
    with TemporaryDirectory(prefix="rt11-downstream-") as directory:
        scratch = Path(directory)
        kept, exports, identity, snapshots = capture(args, module, archived, scratch)
        compiler = identity(args.rustc)
        assert all(compiler[k] == archived["tools"]["rustc"][k] for k in compiler)
        compiler["version"] = subprocess.check_output([args.rustc, "-vV"], text=True)
        headers = {label: extract(args.ar, path) for label, path in kept.items()}
        clauses = finish(args, scratch, kept, exports, identity)
    print(json.dumps({"experiment": "ORDINARY-RUSTC-METADATA-CONSUMER-01", "source_baseline": archived["baseline"],
                      "prior_ledger_sha256": sha256((PRIOR / "replay-37.json").read_bytes()).hexdigest(),
                      "compiler": compiler, "routes": {route: archived["observations"][route]["archive"] for route in KEPT},
                      "exports": exports, "snapshots": snapshots, "headers": headers, "cases": clauses}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
