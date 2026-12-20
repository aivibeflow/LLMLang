"""Reconstruct the exact ELF-to-flash-image relation for three archived ESP32 SDK applications."""

import argparse
from hashlib import sha256
from io import BytesIO
from itertools import permutations
import json
from pathlib import Path
import struct
import subprocess
import tarfile

BASE = "8f7706cee61229491b278cf917d22e83fbd6c400"
ROOT = Path("research/runtime-and-systems/RT-37")
STUDY = ROOT / "ESP32-DMA-SDK-LINK-01"
LABELS = ("37", "91", "fresh-locked")


def pinned(checkout, path):
    """Read the file by exact Git identity and discard any worktree overlay."""
    object_id = subprocess.check_output(["git", "-C", checkout, "rev-parse", f"{BASE}:{path}"],
                                        text=True).strip()
    data = subprocess.check_output(["git", "-C", checkout, "cat-file", "blob", object_id])
    return data, {"git_blob": object_id, "sha256": sha256(data).hexdigest()}


def bundle(checkout, label):
    """Check all archived member bytes before using the app, ELF and partition."""
    raw, archive = pinned(checkout, STUDY / f"sdk-artifacts-{label}.tar.gz")
    receipt_raw, reference = pinned(checkout, STUDY / f"receipt-{label}.json")
    receipt = json.loads(receipt_raw)
    data = {}
    with tarfile.open(fileobj=BytesIO(raw), mode="r:gz") as readable:
        for member in readable:
            if member.isdir() and member.name == ".":
                continue
            assert member.isfile(), member.name
            name = Path(member.name).name
            assert name not in data
            with readable.extractfile(member) as stream:
                data[name] = stream.read()
    observed = {k: {"bytes": len(v), "sha256": sha256(v).hexdigest()} for k, v in data.items()}
    assert observed == receipt["artifacts"]
    assert len(data) == 7
    return data, receipt, {"archive": archive, "receipt": reference, "member_identities": observed}


def cstring(raw, offset):
    """Return the one null-terminated ASCII ELF string."""
    return raw[offset:raw.index(0, offset)].decode("ascii")


def elf_records(data):
    """Decode sections and the exact local buffer symbol directly from ELF32."""
    header = struct.unpack_from("<16sHHIIIIIHHHHHH", data)
    ident, kind, machine, _, entry, _, section_offset, _, _, _, _, size, count, strings = header
    assert ident[:7] == b"\x7fELF\x01\x01\x01" and (kind, machine, size) == (2, 94, 40)
    rows = [struct.unpack_from("<10I", data, section_offset + i * size) for i in range(count)]
    names = rows[strings]
    table = data[names[4]:names[4] + names[5]]
    sections = []
    for name, tag, flags, address, offset, length, link, _, align, record in rows:
        section = cstring(table, name)
        contents = b"" if tag == 8 else data[offset:offset + length]
        assert tag == 8 or len(contents) == length
        sections.append({"name": section, "tag": tag, "flags": flags, "address": address,
                         "offset": offset, "size": length, "link": link, "alignment": align,
                         "stride": record, "data": contents})

    symtab, = [section for section in sections if section["tag"] == 2]
    strings = sections[symtab["link"]]["data"]
    assert symtab["stride"] == 16
    objects = []
    for name, address, width, info, visibility, index in struct.iter_unpack("<IIIBBH", symtab["data"]):
        if cstring(strings, name) == "buffers":
            assert info == 1 and visibility == 0
            owner = sections[index]
            assert owner["tag"] == 1 and owner["flags"] & 3 == 3
            assert owner["address"] <= address < address + width <= owner["address"] + owner["size"]
            first = address - owner["address"]
            objects.append({"name": "buffers", "address": address, "bytes": width, "section": owner["name"],
                            "data": owner["data"][first:first + width]})
    buffer, = objects
    assert (buffer["address"], buffer["bytes"], buffer["section"]) == (0x3FFB176C, 72, ".dram0.data")
    assert buffer["address"] % 4 == 0
    return entry, sections, buffer


def image_records(data):
    """Read the standard 24-byte ESP32 application header and each segment record."""
    magic, count, flash_mode, frequency_size, entry = struct.unpack_from("<BBBBI", data)
    chip, = struct.unpack_from("<H", data, 12)
    assert magic == 0xE9 and count and chip == 0 and flash_mode == 2
    assert data[23] in (0, 1)
    offset = 24
    rows = []
    for number in range(count):
        address, length = struct.unpack_from("<II", data, offset)
        offset += 8
        contents = data[offset:offset + length]
        assert len(contents) == length and length and length % 4 == 0
        rows.append({"index": number, "address": address, "bytes": length, "file_offset": offset,
                     "data": contents})
        offset += length
    intervals = sorted((row["address"], row["address"] + row["bytes"]) for row in rows)
    assert all(a[1] <= b[0] for a, b in zip(intervals, intervals[1:]))
    integrity_trailer = (offset // 16 + 1) * 16
    assert len(data) == integrity_trailer + 32 * data[23]
    return {"entry": entry, "chip_id": chip, "mode": flash_mode, "frequency_size_byte": frequency_size,
            "segments_end": offset, "bytes_after_segments": len(data) - offset}, rows


def placement(flash, table, image_length):
    """Locate the one factory app entry and require exact offsets and extent."""
    manifest = json.loads(flash)
    reference = manifest["app"]
    assert reference["file"] == "mcu_dma_replay.bin"
    assert manifest["flash_files"][reference["offset"]] == reference["file"]
    assert manifest["extra_esptool_args"]["chip"] == "esp32"
    partitions = []
    for magic, kind, subtype, offset, length, label, flags in struct.iter_unpack("<HBBII16sI", table):
        if magic != 0x50AA:
            assert magic in (0xEBEB, 0xFFFF)
            break
        partitions.append({"kind": kind, "subtype": subtype, "offset": offset,
                           "size": length, "label": cstring(label, 0), "flags": flags})
    ordered = sorted((row["offset"], row["offset"] + row["size"]) for row in partitions)
    assert all(a[1] <= b[0] for a, b in zip(ordered, ordered[1:]))
    slot, = [row for row in partitions if (row["kind"], row["subtype"]) == (0, 0)]
    assert slot["label"] == "factory" and int(reference["offset"], 16) == slot["offset"]
    assert 0 < image_length <= slot["size"]
    assert reference["encrypted"] == "false" and slot["flags"] == 0
    return slot | {"file": reference["file"], "image_bytes": image_length,
                   "unused_partition_bytes": slot["size"] - image_length}


def compare(elf, image):
    """Compare initialized bytes by virtual address and expose padding separately."""
    elf_entry, sections, buffer = elf
    header, segments = image
    assert elf_entry == header["entry"]
    initialized = [row for row in sections if row["tag"] == 1 and row["flags"] & 2 and row["size"]]
    nobits = [row for row in sections if row["tag"] == 8 and row["flags"] & 2 and row["size"]]
    coverage = {row["index"]: set() for row in segments}
    decoded = []
    mismatches = []
    for section in initialized:
        first, size = section["address"], section["size"]
        indices = []
        covered = 0
        for segment in segments:
            start = segment["address"]
            low, high = max(first, start), min(first + size, start + segment["bytes"])
            if low >= high:
                continue
            left = section["data"][low - first:high - first]
            right = segment["data"][low - start:high - start]
            mismatches.extend(low + offset for offset, (a, b) in enumerate(zip(left, right, strict=True)) if a != b)
            coverage[segment["index"]].update(range(low - start, high - start))
            indices.append(segment["index"])
            covered += high - low
        decoded.append({"name": section["name"], "address": first, "bytes": size, "covered": covered,
                        "image_segments": indices, "elf_file_offset": section["offset"]})
    extra = []
    for segment in segments:
        index = segment["index"]
        for i, value in enumerate(segment["data"]):
            if i not in coverage[index]:
                address = segment["address"] + i
                owner = [row["name"] for row in nobits if row["address"] <= address < row["address"] + row["size"]]
                extra.append({"address": address, "value": value, "file_offset": segment["file_offset"] + i,
                              "nobits_sections": owner})
    address, width = buffer["address"], buffer["bytes"]
    location, = [one for one in segments if one["address"] <= address and
                 address + width <= one["address"] + one["bytes"]]
    relative = address - location["address"]
    payload = location["data"][relative:relative + width]
    descriptor, = [row for row in initialized if row["name"] == ".flash.appdesc"]
    field = descriptor["address"] + 144
    owner, = [row for row in segments if row["address"] <= field and
              field + 32 <= row["address"] + row["bytes"]]
    field_offset = field - owner["address"]
    assert descriptor["data"][144:176] == bytes(32)
    digest_bytes = owner["data"][field_offset:field_offset + 32]
    return {"entry": elf_entry, "sections": decoded, "mismatch_addresses": sorted(mismatches),
            "other_mismatch_addresses": sorted(address for address in mismatches if not field <= address < field + 32),
            "app_descriptor_field": {"address": field, "image_file_offset": owner["file_offset"] + field_offset,
                                     "bytes": 32, "value": digest_bytes.hex()},
            "nobits": [{k: row[k] for k in ("name", "address", "size")} for row in nobits],
            "extra_image_bytes": extra, "buffer": {k: v for k, v in buffer.items() if k != "data"} | {
                "file_offset": location["file_offset"] + relative, "matches": buffer["data"] == payload,
                "bytes_hex": payload.hex(), "image_segment": location["index"]}}


def run(checkout):
    """Replay the three exact pairs and all six real cross-pair controls."""
    elf, image, results, digests = {}, {}, {}, {}
    for label in LABELS:
        data, receipt, provenance = bundle(checkout, label)
        digests[label] = sha256(data["mcu_dma_replay.elf"]).hexdigest()
        elf[label] = elf_records(data["mcu_dma_replay.elf"])
        image[label] = image_records(data["mcu_dma_replay.bin"])
        bound = compare(elf[label], image[label])
        assert bound["entry"] == receipt["entry"]
        assert all(bound["buffer"][key] == value for key, value in receipt["buffer"].items())
        assert bound["buffer"]["matches"] and not bound["other_mismatch_addresses"]
        assert bound["app_descriptor_field"]["value"] == digests[label]
        assert all(section["bytes"] == section["covered"] for section in bound["sections"])
        assert all(byte["value"] == 0 for byte in bound["extra_image_bytes"])
        header, segments = image[label]
        results[label] = {"identities": provenance, "header": header, "segments": [
            {k: v for k, v in segment.items() if k != "data"} for segment in segments],
            "elf_image": bound, "partition": placement(data["flasher_args.json"], data["partition-table.bin"],
                                                        len(data["mcu_dma_replay.bin"]))}
    controls = {}
    for left, right in permutations(LABELS, 2):
        result = compare(elf[left], image[right])
        controls[f"{left} ELF against {right} image"] = {
            "mismatch_addresses": result["mismatch_addresses"],
            "other_mismatch_addresses": result["other_mismatch_addresses"],
            "buffer_equal": result["buffer"]["matches"],
            "expected_elf_digest": digests[left],
            "observed_image_descriptor_digest": result["app_descriptor_field"]["value"],
            "exact_pair": result["app_descriptor_field"]["value"] == digests[left] and
                          not result["other_mismatch_addresses"],
        }
    sources = {}
    for path in (ROOT / "RT-37-ESP32-DMA-SDK-LINK.md", STUDY / "compare-archives.py",
                 STUDY / "archive-comparison.json", Path("research/research-management/registry/stage-5.json"),
                 Path("draft/adr/036-canonical-platform-identifiers.md"),
                 Path("draft/adr/076-target-profile-capability-bitset.md")):
        _, sources[str(path)] = pinned(checkout, path)
    return {"baseline": BASE, "experiment": "ESP32-APP-IMAGE-CLAIM-01",
            "sources": sources, "matched_pairs": results, "cross_pairs": controls}


def main():
    """Emit evidence without extracting archives or running the contained programs."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    args = parser.parse_args()
    print(json.dumps(run(args.checkout.resolve()), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
