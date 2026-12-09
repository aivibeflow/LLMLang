"""Compare exact C reads with the prepared v24 exporter's original file reads.

Run with --checkout (containing v24_renamed_spg_export.SOURCE), --server,
--rustc, --crypto and --crypto-sha256, as for the renamed exporter fixture.
Only test executables built under a temporary directory use the C reader.
"""

import argparse
from contextlib import closing
from hashlib import sha256
import os
from pathlib import Path
import sys
import tempfile


HERE = Path(__file__).resolve().parent
TOOLS = HERE.parents[1]
SERVER = TOOLS.parent / "draft/build/server"
sys.path[:0] = [str(path) for path in (TOOLS, HERE.parent, SERVER / "tests", SERVER)]

from bootstrap_conformance import digest, executable, require
import v24_renamed_spg_export as exporter


C_READ = "LLMLANG_TEST_C_BUNDLE_READ"
CAPTURE = "LLMLANG_TEST_CAPTURE_BUNDLE_INPUT"
READ_START = "        // Open the exact requested paths with a bounded regular-file read."
READ_END = "        push_bytes(&mut payload, &bytes)?;"
C_BRIDGE = """
extern "C" {
    fn llmlang_bootstrap_read_exact_file(path: *const u8, path_len: u64,
                                        output: *mut u8, len: u64) -> i64;
}

fn read_exact_file(path: &Path, len: usize) -> Option<Vec<u8>> {
    let path = path.as_os_str().as_encoded_bytes();
    let mut bytes = vec![0; len];
    let count = unsafe {
        llmlang_bootstrap_read_exact_file(path.as_ptr(), path.len() as u64,
                                         bytes.as_mut_ptr(), len as u64)
    };
    (count == len as i64).then_some(bytes)
}
"""


def instrument(args, level, artifact, sizes, env):
    source = (args.output / f"prepared-exporter-O{level}.rs").read_text()
    require(source.count(READ_START) == source.count(READ_END) == 1, "changed prepared read block")
    start = source.index(READ_START)
    stop = source.index(READ_END, start)
    original = "".join("    " + line for line in source[start:stop].splitlines(keepends=True))
    source = source[:start] + (
        f'        let bytes = if std::env::var_os("{C_READ}").is_some() {{\n'
        '            read_exact_file(&root.join(relative), EXACT_SIZES[slot])?\n'
        '        } else {\n' + original + '            bytes\n        };\n'
    ) + source[stop:]
    source = exporter.replace_once(source, "    for relative in FILES {",
                                   "    for (slot, relative) in FILES.iter().enumerate() {")
    source = exporter.replace_once(source, "    let row = lower_command_entry(&input);",
        f'    let row = if std::env::var_os("{CAPTURE}").is_some() {{ input }} '
        'else { lower_command_entry(&input) };')
    source += f"\nconst EXACT_SIZES: &[usize] = &{list(sizes)};\n" + C_BRIDGE

    obj = args.output / f"exact-file-O{level}.o"
    exporter.command("cc", "-std=c11", "-D_POSIX_C_SOURCE=200809L", "-Wall", "-Wextra", "-Werror",
                     f"-O{level}", "-fPIC", "-c", HERE / "exact_file_read_probe.c", "-o", obj)
    test = args.output / f"bundle-input-O{level}.rs"
    test.write_text(source)
    binary = test.with_suffix("")
    exporter.command(args.rustc, "--edition=2021", "-C", f"opt-level={level}",
                     "--extern", f"authored={artifact}", "-C", f"link-arg={args.crypto}",
                     "-C", f"link-arg={obj}", test, "-o", binary, env=env)
    return binary


def invoke(binary, bundle, selectors, env, *, status=0):
    result = exporter.command(binary, selectors[0], bundle, *selectors[1:], status=status, env=env)
    require(not result.stderr and (status == 0 or not result.stdout), "unexpected exporter output")
    return result.stdout


def check_level(args, bundle, files, sizes, level, built, selectors, row):
    reference, env = exporter.link(args, bundle, files, level, built)
    env = {name: value for name, value in env.items() if name not in (C_READ, CAPTURE)}
    probe = instrument(args, level, built["artifact"], sizes, env)
    capture = env | {CAPTURE: "1"}
    c_read = env | {C_READ: "1"}
    c_capture = c_read | {CAPTURE: "1"}
    original = invoke(probe, bundle, selectors, capture)
    packet = invoke(probe, bundle, selectors, c_capture)
    require(packet == original, "C reads changed the prepared exporter input")

    # After the counted argv comes its 32-byte catalog digest, then the frames.
    digest_start = 4 + sum(4 + len(os.fsencode(term)) for term in selectors)
    payload = packet[digest_start + 32:]
    require(len(payload) == sum(4 + size for size in sizes)
            and sha256(payload).hexdigest() == exporter.AUTHORITY
            and packet[digest_start:digest_start + 32].hex() == exporter.AUTHORITY,
            "wrong pinned catalog payload")
    result = invoke(probe, bundle, selectors, c_read)
    require(result == invoke(reference, bundle, selectors, env), "C reads changed the authored result")
    require(tuple(exporter.split_fields(result)) == row, "wrong authored exporter row")

    # Refuse at the last file, after the other 128 reads. Capture publishes only
    # after raw_input succeeds, so all these failures must leave stdout empty.
    late = files[-1]
    saved = late.with_name(late.name + ".saved")
    late.rename(saved)
    try:
        contents = saved.read_bytes()
        require(bool(contents), "last pinned file needs a byte for the short control")
        late.write_bytes(contents[:-1])
        invoke(probe, bundle, selectors, c_capture, status=1)
        late.write_bytes(contents + b"\0")
        invoke(probe, bundle, selectors, c_capture, status=1)
        late.unlink()
        invoke(probe, bundle, selectors, c_capture, status=1)
        late.symlink_to(saved.name)
        require(invoke(probe, bundle, selectors, capture) == packet,
                "final symlink control did not resolve to the original bytes")
        invoke(probe, bundle, selectors, c_capture, status=1)
        late.unlink()

        # Exact reads admit same-length bytes. The existing authored exporter
        # still owns rejecting a digest mismatch before it publishes a row.
        late.write_bytes(contents[:-1] + bytes((contents[-1] ^ 1,)))
        require(invoke(probe, bundle, selectors, c_capture) != packet, "same-size change was lost")
        invoke(probe, bundle, selectors, c_read, status=1)
    finally:
        late.unlink(missing_ok=True)
        saved.rename(late)
    print(f"O{level}: {len(sizes)} files, {len(payload)} payload bytes, "
          f"input SHA-256 {sha256(packet).hexdigest()}, exact authored row and 5 silent refusals", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "crypto"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    parser.add_argument("--crypto-sha256", required=True)
    args = parser.parse_args()
    args.server, args.rustc = map(executable, (args.server, args.rustc))
    args.crypto = args.crypto.resolve(strict=True)
    require(digest(args.crypto) == args.crypto_sha256, "wrong C SHA provider")
    with tempfile.TemporaryDirectory() as folder:
        args.output = Path(folder)
        bundle, files = exporter.prepare(args.checkout.resolve(strict=True), args.output)
        sizes = tuple(path.stat().st_size for path in files)
        require(all(size <= exporter.FILE_BOUND for size in sizes), "file exceeds prepared I/O bound")
        authority = exporter.authority(files)
        require(authority == exporter.AUTHORITY, "wrong renamed directory authority")
        entry = exporter.BINDINGS[exporter.PACKAGE + ".main"]
        row = exporter.references(bundle / exporter.PACKAGE)[entry]
        selectors = ("bundle-fields", exporter.SNAPSHOT, exporter.PACKAGE, entry,
                     row[2].decode(), row[3].decode())
        with closing(exporter.publish(args, bundle, exporter.profile(args.output, authority))) as builds:
            for level, _, _, built in builds:
                check_level(args, bundle, files, sizes, level, built, selectors, row)


if __name__ == "__main__":
    main()
