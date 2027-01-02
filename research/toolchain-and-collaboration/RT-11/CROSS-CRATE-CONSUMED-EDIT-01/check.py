"""Compare warm and clean dependent-crate rustc output after changed consumed artifacts."""

import argparse
from contextlib import ExitStack
from hashlib import sha256
import importlib.util
import json
import re
from pathlib import Path
from shutil import copyfile, rmtree
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

BASE = "8b162e7541b5c85ab3c05909d80cb536e8c660c5"
RT = Path("research/toolchain-and-collaboration/RT-11")
PREVIOUS = RT / "ORDINARY-RUSTC-METADATA-CONSUMER-01"
INCREMENTAL = RT / "ORDINARY-RUSTC-INCREMENTAL-01"
DRIVER = """fn main() {
    let values = bridge::run();
    println!("{} {:?}", bridge::REVISION, values);
}
"""
OPTIONAL = "fn main() { assert_eq!(bridge::optional(), 17); }\n"
ORACLE = "[0, 0, 7, 0, 0, 7, 1, 2, 7, 0, 0, 7, 1, 2, 7]"


def module(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def pins(checkout):
    paths = [PREVIOUS / name for name in ("check.py", "header.py", "replay.json")]
    paths.extend(INCREMENTAL / name for name in ("check.py", "compile.py", "replay-37.json"))
    result = {}
    for path in paths:
        contents = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
        assert contents == (checkout / path).read_bytes()
        result[str(path)] = sha256(contents).hexdigest()
    return result


def make_bridges(args, root, archive, exports, identity, earlier):
    """Compile equivalent stable Rust bridge APIs with one explicit v2 removal."""
    root.mkdir()
    bridge = root / "bridge.rs"
    result = {}
    for version, route in ((1, "warm_base"), (2, "fresh_edited")):
        header = f"pub const REVISION: i64 = {version};\n"
        if version == 1:
            header += "pub fn optional() -> i64 { 17 }\n"
        bridge.write_text(header + earlier.source_for(exports[route]))
        stable = root / "libllmlang_native.rlib"
        copyfile(archive[route], stable)
        output = root / "libbridge.rlib"
        subprocess.run([args.rustc, "--edition=2021", "--crate-type", "rlib", "--crate-name", "bridge",
                        "-C", "opt-level=3", "--remap-path-prefix", f"{root}=/bridge",
                        "--extern", "llmlang_native=libllmlang_native.rlib", bridge.name, "-o", output.name],
                       cwd=root, check=True, timeout=50)
        separate = root / str(version)
        separate.mkdir()
        copyfile(output, separate / "libbridge.rlib")
        copyfile(stable, separate / "libllmlang_native.rlib")
        result[version] = {"files": separate, "bridge_source": bridge.read_text(),
                           "inputs": {path.name: identity(path) for path in sorted(separate.iterdir())}}
    assert all(result[1]["inputs"][name] != result[2]["inputs"][name] for name in result[1]["inputs"])
    return result


def stage(root, item, identity):
    """Replace only the selected cross-crate artifacts at stable logical paths."""
    for key, content in item["inputs"].items():
        destination = root / key
        copyfile(item["files"] / key, destination)
        assert identity(destination) == content


def optional(args, root, expected):
    """Exercise real removal through the stable dependency path."""
    path = root / "optional.rs"
    path.write_text(OPTIONAL)
    result = subprocess.run([args.rustc, "--edition=2021", "--error-format=json", "--extern",
                             "bridge=libbridge.rlib", "-L", "dependency=.", path.name, "-o", "optional"],
                            cwd=root, capture_output=True, text=True, timeout=50)
    diagnostics = [json.loads(line) for line in result.stderr.splitlines() if line.startswith("{")]
    codes = [item["code"]["code"] for item in diagnostics if item.get("code")]
    if expected:
        assert result.returncode == 0 and not codes
        subprocess.run([root / "optional"], check=True, timeout=20)
        (root / "optional").unlink()
    else:
        assert result.returncode != 0 and codes == ["E0425"], result.stderr
        assert not (root / "optional").exists()
    return {"exit": result.returncode, "codes": codes}



def inspect_elf(root, identity):
    """Locate byte discrepancies outside the exact code section."""
    executable = root / "consumer"
    raw = executable.read_bytes()
    listing = subprocess.check_output(["/usr/bin/readelf", "-SW", executable], text=True, env={"LC_ALL": "C"})
    sections = {}
    pattern = r"^\s*\[\s*\d+\]\s+(\.\S+)\s+(\S+)\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)"
    for match in re.finditer(pattern, listing, flags=re.MULTILINE):
        name, kind, off, size = match.groups()
        if kind != "NOBITS":
            begin, count = int(off, 16), int(size, 16)
            assert begin + count <= len(raw)
            sections[name] = sha256(raw[begin:begin + count]).hexdigest()
    projections = {}
    for key, flags in (("stripped", ["--strip-all"]),
                       ("stripped_without_build_id", ["--strip-all", "--remove-section", ".note.gnu.build-id"])):
        target = root / "projected"
        subprocess.run(["/usr/bin/objcopy", *flags, executable, target], check=True, timeout=30)
        projections[key] = identity(target)
        target.unlink()
    return {"file_backed_section_sha256": sections, "file_projections": projections}

def native(args, root, identity, work_products, source_version):
    """Time stock compilation and line up on-disk codegen work with standalone execution."""
    cache = root / "cache"
    options = ["--edition=2021", "--crate-name", "consumer", "-C", "opt-level=3", "-C", "incremental=cache",
               "-C", "codegen-units=4", "--remap-path-prefix", f"{root}=/consumer",
               "--extern", "bridge=libbridge.rlib", "-L", "dependency=.", "consumer.rs", "-o", "consumer"]
    with ExitStack() as held:
        before = work_products(cache, held)
        start = perf_counter_ns()
        subprocess.run([args.rustc, *options], cwd=root, check=True, timeout=80)
        elapsed = perf_counter_ns() - start
        with ExitStack() as later:
            after = work_products(cache, later)
    kept = []
    for item in after:
        if any(all(item[k] == old[k] for k in ("device", "inode", "bytes", "sha256", "mtime_ns")) for old in before):
            kept.append(Path(item["path"]).name)
    output = subprocess.check_output([root / "consumer"], text=True, timeout=20).strip()
    assert output == f"{source_version} {ORACLE}", output
    whole = identity(root / "consumer")
    subprocess.run(["/usr/bin/objcopy", "--dump-section", ".text=consumer.text", "consumer", "copy.exe"],
                   cwd=root, check=True, timeout=30)
    text = identity(root / "consumer.text")
    (root / "copy.exe").unlink()
    return {"compiler_ns": elapsed, "whole": whole, "text": text, "exec": output, "before": before,
            "after": after, "reused": kept, "elf_diagnostic": inspect_elf(root, identity), "input_sha256": identity(root / "consumer.rs")["sha256"]}


def driver(args, root, bridge, identity, work_products):
    """Measure same-path consumed byte replacement, exact repetitions and empty-cache output."""
    root.mkdir()
    (root / "consumer.rs").write_text(DRIVER)
    stage(root, bridge[1], identity)
    first_optional = optional(args, root, True)
    rows = {"base": native(args, root, identity, work_products, 1),
            "base_repeat": native(args, root, identity, work_products, 1)}
    stage(root, bridge[2], identity)
    rows["edited"] = native(args, root, identity, work_products, 2)
    warm_optional = optional(args, root, False)
    rows["edited_repeat"] = native(args, root, identity, work_products, 2)
    rmtree(root / "cache")
    rows["edited_empty"] = native(args, root, identity, work_products, 2)
    clean_optional = optional(args, root, False)
    return rows, {"base": first_optional, "edited": warm_optional, "edited_empty": clean_optional}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--research-root", type=Path, default=Path.cwd())
    parser.add_argument("--checkout", type=Path, required=True)
    for name in ("server", "rustc"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--ar", type=Path, default=Path("/usr/bin/ar"))
    parser.add_argument("--nm", type=Path, default=Path("/usr/bin/nm"))
    args = parser.parse_args()
    for name, value in vars(args).items():
        setattr(args, name, value.resolve())
    named = pins(args.research_root)
    sys.path.insert(0, str(args.research_root / PREVIOUS))
    earlier = module(args.research_root / PREVIOUS / "check.py", "prior_rust_metadata")
    files = module(args.research_root / INCREMENTAL / "compile.py", "prior_work_products")
    old, archive = earlier.load()
    with TemporaryDirectory(prefix="rt11-cross-crate-") as temporary:
        root = Path(temporary)
        source = root / "ordinary"
        source.mkdir()
        packages, exports, identity, snapshots = earlier.capture(args, old, archive, source)
        bridges = make_bridges(args, root / "bridge", packages, exports, identity, earlier)
        rows, removed = driver(args, root / "app", bridges, identity, files.work_products)
        tool = identity(args.rustc)
        objcopy = identity(Path("/usr/bin/objcopy"))
    bridges = {version: {key: value for key, value in row.items() if key != "files"} for version, row in bridges.items()}
    print(json.dumps({"baseline": BASE, "pins": named, "tool": tool, "objcopy": objcopy, "snapshots": snapshots,
                      "bridge": bridges, "source": DRIVER, "negative_source": OPTIONAL,
                      "cases": rows, "removed_api": removed}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
