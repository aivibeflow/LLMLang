"""Build the pinned PC99 seL4 source twice with one explicit configuration difference."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import struct
import subprocess
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PIN = "0a51a4fca23a9f9e88472c74ce801059eae9ee68"
UPSTREAM = "62e345c240a15671484530b4e6e069ce266c28d7"
ARCHIVE = "8cb77d4b4966874c51083d120d6ad39c98d62fa684f709ec3ff478b9fb1d05ae"
TREE = "9e5ba7946aa633c1b7af41f2c2e48714c8cd6bde216fe1fdf13c5775ef747143"
KEYS = ("ARCH_X86_64", "ARCH_X86_NEHALEM", "PLAT_PC99", "KERNEL_MCS", "NUM_DOMAINS", "MAX_NUM_NODES",
        "ENABLE_SMP_SUPPORT", "VERIFICATION_BUILD", "VTX", "IOMMU", "HAVE_FPU", "KERNEL_X86_FPU", "FASTPATH",
        "EXCEPTION_FASTPATH")


def sha(data):
    """Identify immutable source inputs and the exact configured build artifacts."""
    return sha256(data).hexdigest()


def checked_source(archive, tree, root):
    """Read the pinned source archive and verify each regular file against the Git tree API."""
    assert sha(archive.read_bytes()) == ARCHIVE and sha(tree.read_bytes()) == TREE
    manifest = json.loads(tree.read_bytes())
    assert manifest["sha"] == UPSTREAM and not manifest["truncated"]
    with tarfile.open(archive, "r:gz") as source:
        source.extractall(root, filter="data")
    source = root / f"seL4-{UPSTREAM}"
    actual = {path.relative_to(source).as_posix(): path for path in source.rglob("*")
              if path.is_file() and not path.is_symlink()}
    expected = {row["path"]: row["sha"] for row in manifest["tree"] if row["mode"] in ("100644", "100755")}
    assert actual.keys() == expected.keys()
    for label, path in actual.items():
        data = path.read_bytes()
        assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == expected[label]
    return source, len(actual)


def tools(root):
    """Prepare a local build environment from separately unpacked tools and system compilers."""
    bin_dir = root / "usr/bin"
    library = root / "usr/lib/x86_64-linux-gnu"
    python = root / "usr/lib/python3/dist-packages"
    env = {"PATH": f"{bin_dir}:/usr/bin:/bin", "LD_LIBRARY_PATH": str(library), "LC_ALL": "C",
           "PYTHONPATH": str(python), "PYTHONDONTWRITEBYTECODE": "1", "TZ": "UTC"}
    commands = {"cmake": bin_dir / "cmake", "ninja": bin_dir / "ninja", "xmllint": bin_dir / "xmllint",
                "gcc": Path("/usr/bin/gcc"), "ld": Path("/usr/bin/ld"), "readelf": Path("/usr/bin/readelf"),
                "python3": Path("/usr/bin/python3")}
    data = {}
    for label, binary in commands.items():
        run = subprocess.run([binary, "--version"], capture_output=True, text=True, env=env, check=True, timeout=15)
        version = (run.stdout or run.stderr).splitlines()[0]
        data[label] = {"version": version, "sha256": sha(binary.read_bytes())}
    for path in (python / "typing_extensions.py", *sorted(library.glob("lib*.so.*"))):
        if not path.is_symlink():
            data[path.name] = {"sha256": sha(path.read_bytes())}
    return commands, env, data


def elf_segments(raw, metadata):
    """Compare the raw ELF load segments with a second parser without booting the image."""
    ident, kind, machine, _, entry, table, _, _, _, entsize, count, *_ = struct.unpack_from("<16sHHIQQQIHHHHHH", raw)
    assert ident[:7] == b"\x7fELF\x02\x01\x01" and (kind, machine, table, entsize, count) == (2, 62, 64, 56, 3)
    independent = re.findall(r"^  LOAD\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+RWE\s+(0x\w+)$",
                             metadata, re.MULTILINE)
    assert len(independent) == count
    rows = []
    for index, printed in enumerate(independent):
        tag, flags, offset, address, physical, filesz, memsz, alignment = struct.unpack_from(
            "<IIQQQQQQ", raw, table + index * entsize)
        assert tag == 1 and flags == 7 and list(map(lambda n: int(n, 16), printed)) == [
            offset, address, physical, filesz, memsz, alignment]
        assert filesz <= memsz and offset + filesz <= len(raw)
        rows.append({"offset": offset, "virtual": address, "physical": physical, "file_bytes": filesz,
                     "memory_bytes": memsz, "alignment": alignment, "elf_flags": "RWE"})
    assert rows[0]["virtual"] <= entry < rows[0]["virtual"] + rows[0]["file_bytes"]
    return entry, rows


def normalize_preprocessed(raw, root):
    """Replace temporary paths only in preprocessor line metadata."""
    root_marker = str(root).encode()
    output = []
    for line in raw.splitlines(keepends=True):
        if root_marker in line:
            assert re.match(rb'^# [0-9]+ "', line), line
            line = line.replace(root_marker, b"<BUILD_ROOT>")
        output.append(line)
    return b"".join(output)


def build(source, profile, root, commands, env):
    """Collect the exact image and normalized C output from one clean configuration."""
    step = profile == "fastpath-disabled"
    name = "build-" + profile
    directory = root / name
    config = source / "configs/X64_verified.cmake"
    flags = ["-G", "Ninja", "-C", str(config), *(["-DKernelFastpath=OFF"] if step else [])]
    configured = subprocess.run([commands["cmake"], "-S", source, "-B", directory, *flags],
                                cwd=root, check=True, env=env, text=True, capture_output=True, timeout=30)
    compiled = subprocess.run([commands["ninja"], "-C", directory, "-j2", "kernel.elf", "kernel_all_pp_wrapper"],
                              cwd=root, env=env, check=True, text=True, capture_output=True, timeout=90)
    assert not configured.stderr
    config_bytes = (directory / "gen_config/kernel/gen_config.json").read_bytes()
    settings = json.loads(config_bytes)
    selected = {key: settings[key] for key in KEYS}
    assert selected["FASTPATH"] == (not step) and selected["HAVE_FPU"] is True and selected["VTX"] is False
    assert selected["KERNEL_MCS"] is selected["ENABLE_SMP_SUPPORT"] is selected["IOMMU"] is False
    assert selected["VERIFICATION_BUILD"] is selected["ARCH_X86_64"] is selected["PLAT_PC99"] is True
    assert selected["MAX_NUM_NODES"] == "1" and selected["NUM_DOMAINS"] == "16"
    assert "KernelIOMMU:INTERNAL=OFF" in (directory / "CMakeCache.txt").read_text()
    actual = (directory / "kernel.elf").read_bytes()
    view = subprocess.check_output([commands["readelf"], "-W", "-l", "kernel.elf"], cwd=directory,
                                   env=env, text=True, timeout=15)
    entry, segments = elf_segments(actual, view)
    preprocessed = normalize_preprocessed((directory / "kernel_all_pp.c").read_bytes(), root)
    warning = "kernel.elf has a LOAD segment with RWX permissions"
    assert warning in (compiled.stdout + compiled.stderr)
    return {"overrides": flags[4:], "configuration": selected, "generated_configuration_sha256": sha(config_bytes),
            "elf_sha256": sha(actual), "elf_bytes": len(actual), "entry": entry,
            "segments": segments, "binutils_view": view, "linker_warning": warning,
            "normalized_preprocessed_sha256": sha(preprocessed), "normalized_preprocessed_bytes": len(preprocessed)}


def main():
    """Verify input provenance and compare both fresh build variants without executing them."""
    cli = argparse.ArgumentParser(description=__doc__)
    for label in ("source_archive", "tree_metadata", "tool_root"):
        cli.add_argument(label, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    commands, env, version = tools(args.tool_root)
    with TemporaryDirectory(prefix="llmlang-sel4-build-scope-") as scratch:
        root = Path(scratch)
        source, checked = checked_source(args.source_archive, args.tree_metadata, root)
        records = {profile: build(source, profile, root, commands, env)
                   for profile in ("upstream-default", "fastpath-disabled")}
    before, after = (records[key] for key in ("upstream-default", "fastpath-disabled"))
    assert before["elf_sha256"] != after["elf_sha256"] and before["entry"] == after["entry"]
    assert {key for key in KEYS if before["configuration"][key] != after["configuration"][key]} == {"FASTPATH"}
    print(json.dumps({
        "base_revision": PIN, "upstream_kernel_revision": UPSTREAM, "python": platform.python_version(),
        "source_archive_sha256": ARCHIVE, "github_tree_sha256": TREE, "verified_source_files": checked,
        "tools": version, "profiles": records, "native_executions": 0, "proof_sessions_replayed": 0,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
