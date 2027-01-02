"""Retain exact ISO layout bytes separately from the pinned, regenerable ELF payloads."""

import argparse
from base64 import b64decode, b64encode
from hashlib import sha256
import json
from pathlib import Path
import struct
import subprocess
from zlib import compress, decompress

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())


def sha(raw):
    """Identify the exact bytes used to provision the emulator."""
    return sha256(raw).hexdigest()


def extract(path, tool, filename):
    """Use the previously pinned ISO tool to read a complete payload."""
    return subprocess.check_output([tool, "-R", "-i", path, "-x", f"/boot/{filename}"])


def ranges(image, tool, subject):
    """Record exact layout geometry by subtracting verified, unique payloads."""
    config = PLAN["subjects"][subject]
    iso = bytearray(image.read_bytes())
    assert sha(iso) == config["iso_sha256"]
    payloads = {}
    for name in ("kernel", "module"):
        file = "kernel.elf" if name == "kernel" else "probe.elf"
        raw = extract(image, tool, file)
        assert sha(raw) == config[f"{name}_sha256"]
        start = iso.find(raw)
        assert start >= 0 and iso.find(raw, start + 1) == -1 and start % 2048 == 0
        if name == "module":
            table = struct.unpack_from("<Q", raw, 40)[0]
            width, count = struct.unpack_from("<HH", raw, 58)
            compact_size = table + width * count
        else:
            compact_size = len(raw)
        assert 0 < compact_size <= len(raw) and not any(raw[compact_size:])
        payloads[name] = {"offset": start, "bytes": len(raw), "compact_bytes": compact_size,
                          "compact_sha256": sha(raw[:compact_size]), "sha256": sha(raw)}
        iso[start:start + len(raw)] = bytes(len(raw))
    core = extract(image, tool, "grub/core.img")
    core_position = iso.find(core)
    assert core_position >= 0 and iso.find(core, core_position + 1) == -1 and core_position % 2048 == 0
    # Keep the first 64 bytes, including El Torito changes made by genisoimage.
    iso[core_position + 64:core_position + len(core)] = bytes(len(core) - 64)
    return {"core": {"offset": core_position, "bytes": len(core), "tail_sha256": sha(core[64:])},
            "iso_bytes": len(iso), "layout_sha256": sha(iso), "layout_zlib_base64": b64encode(compress(iso, 9)).decode(),
            "payloads": payloads}


def restore(layout, subject, kernel, module, core):
    """Recover the bit-identical medium from the verified input binaries."""
    medium = bytearray(decompress(b64decode(layout["layout_zlib_base64"], validate=True)))
    assert len(medium) == layout["iso_bytes"] and sha(medium) == layout["layout_sha256"]
    expected = PLAN["subjects"][subject]
    for name, artifact in (("kernel", kernel), ("module", module)):
        row = layout["payloads"][name]
        prefix = artifact[:row["compact_bytes"]]
        assert sha(prefix) == row["compact_sha256"] and not any(artifact[row["compact_bytes"]:])
        assert len(prefix) == row["compact_bytes"] and len(artifact) in (len(prefix), row["bytes"])
        raw = prefix.ljust(row["bytes"], b"\0")
        assert sha(raw) == row["sha256"] == expected[f"{name}_sha256"]
        start = row["offset"]
        assert not any(medium[start:start + len(raw)])
        medium[start:start + len(raw)] = raw
    geometry = layout["core"]
    assert len(core) == geometry["bytes"] and sha(core[64:]) == geometry["tail_sha256"]
    start = geometry["offset"]
    assert not any(medium[start + 64:start + len(core)])
    medium[start + 64:start + len(core)] = core[64:]
    assert sha(medium) == expected["iso_sha256"]
    return medium


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("subject", choices=tuple(PLAN["subjects"]))
    modes = cli.add_subparsers(dest="command", required=True)
    capture = modes.add_parser("capture")
    capture.add_argument("original", type=Path)
    capture.add_argument("isoinfo", type=Path)
    build = modes.add_parser("restore")
    build.add_argument("kernel", type=Path)
    build.add_argument("module", type=Path)
    build.add_argument("core", type=Path)
    build.add_argument("output", type=Path)
    args = cli.parse_args()
    if args.command == "capture":
        print(json.dumps(ranges(args.original, args.isoinfo, args.subject), indent=2, sort_keys=True))
    else:
        layout = json.loads((HERE / f"{args.subject}-iso-layout.json").read_bytes())
        args.output.write_bytes(restore(layout, args.subject, args.kernel.read_bytes(), args.module.read_bytes(), args.core.read_bytes()))


if __name__ == "__main__":
    main()
