"""Verify preserved ESP32 build outputs and compare their linked memory scopes."""

from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import tarfile

HERE = Path(__file__).resolve().parent


def archive(seed):
    """Open only the regular artifact members named in the retained receipt."""
    receipt = json.loads((HERE / f"receipt-{seed}.json").read_text())
    path = HERE / f"sdk-artifacts-{seed}.tar.gz"
    artifacts = {}
    with tarfile.open(path, "r:gz") as bundle:
        for member in bundle.getmembers():
            if not member.isfile():
                continue
            name = Path(member.name).name
            assert name not in artifacts and name in receipt["artifacts"]
            with bundle.extractfile(member) as stream:
                content = stream.read()
            expected = receipt["artifacts"][name]
            assert {"bytes": len(content), "sha256": sha256(content).hexdigest()} == expected
            artifacts[name] = content
    assert artifacts.keys() == receipt["artifacts"].keys()
    return receipt, artifacts, sha256(path.read_bytes()).hexdigest()


def loads(data):
    """Read exact ranges through a separate compact ELF32 decoder."""
    offset = int.from_bytes(data[28:32], "little")
    stride, count = struct.unpack_from("<HH", data, 42)
    assert stride == 32
    ranges = []
    for i in range(count):
        base = offset + stride * i
        values = tuple(int.from_bytes(data[base + 4 * j:base + 4 * (j + 1)], "little") for j in range(8))
        if values[0] == 1:
            _, begin, address, _, size, _, _, _ = values
            ranges.append((begin, address, size))
    return ranges


def main():
    """Confirm stable buffer placement and locate loadable byte variation exactly."""
    a, files_a, digest_a = archive(37)
    b, files_b, digest_b = archive(91)
    fresh, files_fresh, digest_fresh = archive("fresh-locked")
    for name in ("target", "entry", "buffer", "map_region", "containing_load_region"):
        assert a[name] == b[name] == fresh[name]
    assert files_a["sdkconfig"] == files_fresh["sdkconfig"]
    assert len({path for path in files_a}) == 7
    symbol = a["buffer"]
    first, width = symbol["address"], symbol["bytes"]
    origin = a["map_region"]["origin"]
    limit = origin + a["map_region"]["bytes"]
    assert (first, first + width, origin, limit) == (0x3FFB176C, 0x3FFB17B4, 0x3FFB0000, 0x3FFDC200)

    raw_a, raw_b = (files["mcu_dma_replay.elf"] for files in (files_a, files_b))
    assert len(raw_a) == len(raw_b) and loads(raw_a) == loads(raw_b)
    changes = {i for i, (x, y) in enumerate(zip(raw_a, raw_b, strict=True)) if x != y}
    load_changes = []
    for start, address, size in loads(raw_a):
        segment = sorted(i for i in changes if start <= i < start + size)
        assert not (address <= first < address + size and
                    any(start + first - address <= i < start + first - address + width for i in segment))
        if segment:
            time = []
            for data in (raw_a, raw_b):
                stamp, = [match for match in re.finditer(rb"\b\d{2}:\d{2}:\d{2}\b", data[segment[0] - 64:segment[-1] + 64])
                          if segment[0] - 64 + match.start() <= segment[0] and
                          segment[0] - 64 + match.end() > segment[-1]]
                time.append(stamp.group().decode("ascii"))
            load_changes.append({"address": address, "changed_file_offsets": segment, "time_strings": time})
    assert len(load_changes) == 1
    assert b"CONFIG_APP_COMPILE_TIME_DATE=y" in files_a["sdkconfig"] == files_b["sdkconfig"]
    print(json.dumps({"archives": {"37": digest_a, "91": digest_b, "fresh_locked": digest_fresh},
                      "fresh_locked_scope_equal": True,
                      "same_contents": sorted(key for key in files_a if files_a[key] == files_b[key]),
                      "different_contents": sorted(key for key in files_a if files_a[key] != files_b[key]),
                      "buffer_interval": {"start": first, "end_exclusive": first + width},
                      "dram_interval": {"start": origin, "end_exclusive": limit},
                      "changed_elf_bytes": len(changes), "load_changes": load_changes},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
