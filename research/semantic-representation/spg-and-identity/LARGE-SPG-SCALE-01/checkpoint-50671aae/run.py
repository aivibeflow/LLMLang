"""Run from a clean repository with the server verification tools activated."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]
BUILD = ROOT / "draft/build"
sys.path.insert(0, str(BUILD / "server/tests"))
from large_spg_scale import machine_description, source_revision

BASE = "50671aae5615bd80af067419c2546ba82904aa4e"
PREFIX = "LLMLANG_LARGE_SPG_"
ENV = {k: v for k, v in os.environ.items() if not k.startswith(PREFIX)
       and k != "LLMLANG_CI_CACHE_JOURNAL"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def once(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


def overlay():
    markers = (BUILD / "library/tests/support/large_spg_markers.rs").read_text()
    markers = once(markers, "timings: BTreeMap", "heap: BTreeMap<String, [usize; 2]>, timings: BTreeMap")
    markers = once(markers, "let start = Instant::now();",
                   "let base = reset_peak(); let start = Instant::now();")
    markers = once(markers, "if let (Some(markers)", """
        let peak = PEAK.load(SeqCst);
        self.heap.insert(stage.into(), [base, peak]);
        if let (Some(markers)""")
    markers = once(markers, 'record["stages_ns"]', 'record["heap_bytes"] = json!(self.heap); record["stages_ns"]')
    markers += (HERE / "heap.rs").read_text().replace("fn control()", "pub fn control()")
    test = (BUILD / "server/tests/large_spg_migration.rs").read_text()
    test = once(test, '#[path = "../../library/tests/support/large_spg_markers.rs"]\nmod large_spg_markers;',
                "mod large_spg_markers {\n" + markers + "\n}")
    test = once(test, "let mut stages = StageMeasurements::from_env(7);",
                "large_spg_markers::control(); let mut stages = StageMeasurements::from_env(22);")
    block = test[test.index("    let verified = stages.timed"):test.index("    drop(submitted);")]
    repeat = once(block, '"verification"', '"verification2"')
    test = once(test, block, block + "    let cold = proof;\n" + repeat + "    assert_eq!(cold, proof);\n")
    test = once(test, "let mut result = json!({", """
    surfaces(&converted, &manifest, version, &mut stages);
    let mut result = json!({
        "selected": manifest.implementations.len(),""")
    return test + (HERE / "surfaces.rs").read_text()


def compile_test(crate, name):
    cmd = ["cargo", "test", "--locked", "--release", "--manifest-path",
           str(BUILD / crate / "Cargo.toml"), "--test", name, "--no-run", "--message-format=json"]
    result = subprocess.run(cmd, env=ENV, text=True, timeout=1800, stdout=subprocess.PIPE)
    output = result.stdout
    messages = list(map(json.loads, output.splitlines()))
    for msg in messages:
        if msg.get("message", {}).get("level") == "error":
            print(msg["message"]["rendered"])
    result.check_returncode()
    binary, = [Path(m["executable"]) for m in messages if m.get("executable") and m["target"]["name"] == name and m["target"]["kind"] == ["test"]]
    return binary


def binaries():
    test = BUILD / "server/tests/u135_checkpoint.rs"
    with test.open("x") as out:
        out.write(overlay())
    try:
        migration = compile_test("server", test.stem)
    finally:
        test.unlink()
    return {"migration": migration, "audit": compile_test("library", "large_spg_package_audit"),
            "scale": compile_test("library", "large_spg_scale")}


def tool_info():
    tools = {}
    for role, path, flag in [("Boogie", ENV["BOOGIE"], "/version"), ("Z3", ENV["Z3"], "--version"),
                             ("dotnet", Path(ENV["DOTNET_ROOT"]) / "dotnet", "--list-runtimes")]:
        tools[role] = {"sha256": digest(Path(path)), "version": subprocess.check_output(
            [path, flag], text=True, stderr=subprocess.STDOUT).strip()}
    return tools


def lines(file):
    return list(map(json.loads, file.read_text().splitlines()))


def execute(binary, test, env):
    print(test, env.get(PREFIX + "N"), env.get(PREFIX + "WORKLOAD"), flush=True)
    command = [binary, "--ignored", "--exact", test, "--test-threads=1", "--nocapture"]
    result = subprocess.run(command, env=ENV | env, capture_output=True, text=True, timeout=300)
    if result.returncode or "1 passed" not in result.stdout:
        raise RuntimeError(result.stdout + result.stderr)
    return result.stdout


def attempt(bins, directory, n, proof):
    env = {PREFIX + k: str(v) for k, v in dict(
        N=n, SEED=0, REVISION=BASE, SUITE="migration", MARKERS=directory/"markers",
        RESULTS=directory/"result", AUDIT_PACKAGE=directory/"package",
        AUDIT_MAPPING=directory/"mapping").items()}
    env["LLMLANG_CI_CACHE_JOURNAL"] = str(directory/"cache")
    if proof:
        env[PREFIX+"WORKLOAD"] = "literal-shared-postcondition"
    execute(bins["migration"], "large_spg_migration_scale", env)
    out = execute(bins["audit"], "audit_saved_package", env)
    timings, = lines(directory/"result")
    row = dict(package=json.loads(out.split("U135 package audit ")[1].splitlines()[0]),
               timings=timings, markers=lines(directory/"markers"), cache=lines(directory/"cache"))
    if proof:
        row["mapping_hex"] = (directory/"mapping").read_bytes().hex()
    return row


def controls(bins, directory):
    env = {PREFIX+"SEED": "4", PREFIX+"REVISION": BASE}
    boundary = execute(bins["scale"], "version_record_boundary", env)
    records = [json.loads(line[line.index("{"):]) for line in boundary.splitlines() if "{" in line]
    assert len(records) == 3 and records[-1]["saved"]["raw_bytes"] == 2**20
    assert records[-1]["rejected"]["raw_bytes"] == 2**20 + 1
    for n in (100, 1000, 5000):
        env[PREFIX+"N"] = str(n)
        env[PREFIX+"RESULTS"] = str(directory/"chain")
        execute(bins["scale"], "large_spg_scale_surfaces", env)
        wide = execute(bins["scale"], "many_version_stamped_bindings", env)
        records.append(json.loads(wide[wide.index("{"):].splitlines()[0]))
    return dict(boundary=records[:3], wide=records[3:], chain=lines(directory/"chain"))


def main(output):
    import gzip
    from check import check_arm, schedule, replay, negatives
    if not __debug__:
        raise RuntimeError("assertions required")
    subprocess.run(["git", "diff", "--exit-code", BASE, "--", "draft"], cwd=ROOT, check=True)
    assert not subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)
    bins = binaries()
    machine = machine_description()
    machine.pop("host")
    data = dict(base=BASE, harness=source_revision(), machine=machine, tools=tool_info(),
                executables={k: digest(v) for k, v in bins.items()}, rows=[])
    data["limits"] = {name: (Path("/sys/fs/cgroup") / name).read_text().strip()
                      for name in ("cpu.max", "memory.max")}
    start = time.monotonic()
    with tempfile.TemporaryDirectory() as scratch:
        directory = Path(scratch)
        try:
            for i, (n, proof) in enumerate(schedule()):
                arm = directory/str(i)
                arm.mkdir()
                row = attempt(bins, arm, n, proof)
                data["rows"].append(row)
                check_arm(row, n, proof, data["tools"])
                assert time.monotonic() - start < 2700
            data["controls"] = controls(bins, directory)
            replay(data)
            negatives(data)
        except Exception as exc:
            data["failure"] = repr(exc)
            raise
        finally:
            data["seconds"] = time.monotonic() - start
            with gzip.open(output, "xt") as stream:
                json.dump(data, stream, separators=(",", ":"))
    assert data["seconds"] <= 2700


if __name__ == "__main__":
    main(sys.argv[1])
