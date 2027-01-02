"""Reconstruct the mounted subject, CSpace fixture, and guard outcome from raw receipts."""

import argparse
from copy import deepcopy
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import runpy
import struct
import tarfile

HERE = Path(__file__).resolve().parent
RT = HERE.parent
WORD_BITS = 64
SLOT_BYTES = 32


def parse_stops(trace):
    text = "\n".join(trace)
    stops = list(re.finditer(r"(?m)^\(0\) Breakpoint (\d+),", text))
    expected = [1, 2, 3, 4, 2, 3, 4, 2, 4, 2, 3, 4]
    assert [int(stop[1]) for stop in stops] == expected
    points = []
    for index, stop in enumerate(stops):
        block = text[stop.end():stops[index + 1].start() if index + 1 < len(stops) else None]
        ip = re.search(
            r"(?m)^\(0\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*?; ([0-9a-f]+)$",
            block,
        )
        fields = {"physical": int(ip[1], 16), "ring": int(ip[2], 16) & 3,
                  "entry": int(ip[3], 16), "bytes": ip[4]}
        if index:
            for register in ("rip", "rdi", "rsi", "rdx", "rcx", "r8"):
                found = re.search(rf"(?m)^{register} *: ([0-9a-f_]+)$", block)
                fields[register] = int(found[1].replace("_", ""), 16)
            assert fields["rip"] == fields["entry"]
            selector = re.search(r"(?m)^cs:0x([0-9a-f]+),", block)
            assert int(selector[1], 16) & 3 == fields["ring"]
        points.append(fields)
    return points


def expect_site(point, linked):
    assert point["ring"] == 0
    for field in ("bytes", "entry", "physical"):
        assert point[field] == linked[field]


def guard_cases(points, sites, memory, user_sites):
    assert points[0]["entry"] == user_sites["start_guard_fixture"] and points[0]["ring"] == 3
    width = WORD_BITS
    call = sites["sourceLookupCall"]
    jump = bytes.fromhex(call["bytes"])
    assert len(jump) == 5 and jump[0] == 0xe8
    assert call["entry"] + len(jump) + int.from_bytes(jump[1:], "little", signed=True) == sites["lookupTarget"]
    assert memory["lookup-opcode"] == call["bytes"]
    assert memory["insert-opcode"] == sites["cteInsert"]["bytes"] == "53"
    raw_mint = struct.unpack("<12Q", bytes.fromhex(memory["user-0"]))
    radix, alias_slot = raw_mint[1:3]
    assert 0 < radix < width and 2 < alias_slot < (1 << radix) - 2

    root_slot, tcb_slot = 2, 1
    radix_mask = (1 << radix) - 1
    guard_width = width - radix
    root_cnode = points[2]["rdx"] - root_slot * SLOT_BYTES
    cnode_cap_low = points[1]["rsi"]
    assert cnode_cap_low >> 59 == 10
    assert (cnode_cap_low >> 47) & 63 == radix
    assert (cnode_cap_low >> 53) & 63 == guard_width
    assert (cnode_cap_low & ((1 << 47) - 1)) << 1 == root_cnode & ((1 << 48) - 1)
    assert points[1]["rdx"] == 0

    rows, offset, own_tcb_cap = [], 1, None
    for operation in range(4):
        lookup = points[offset]
        expect_site(lookup, call)
        assert lookup["rdi"] == 1 and lookup["r8"] == width
        cap_guard = int(operation != 0)
        assert (lookup["rsi"], lookup["rdx"]) == (cnode_cap_low, cap_guard)
        src_root = alias_slot if operation else root_slot
        src_slot = tcb_slot if operation else root_slot
        dest_slot = alias_slot + (0 if operation == 0 else 1 if operation == 1 else 2)
        request_path = lookup["rcx"]
        assert request_path & radix_mask == src_slot
        request_guard = request_path >> radix
        rejected = request_guard != cap_guard
        assert rejected == (operation == 2)
        offset += 1
        if not rejected:
            insertion = points[offset]
            expect_site(insertion, sites["cteInsert"])
            assert insertion["rdx"] == root_cnode + src_slot * SLOT_BYTES
            assert insertion["rcx"] == root_cnode + dest_slot * SLOT_BYTES
            assert bytes.fromhex(memory[f"dest-before-{operation}"]) == bytes(SLOT_BYTES)
            inserted_cap = insertion["rdi"], insertion["rsi"]
            if operation == 0:
                assert inserted_cap == (cnode_cap_low, 1)
            else:
                assert inserted_cap[0] >> 59 == 12 and inserted_cap[1] == 0
                assert own_tcb_cap is None or own_tcb_cap == inserted_cap
                own_tcb_cap = inserted_cap
            offset += 1
        reply = points[offset]
        offset += 1
        assert reply["ring"] == 3 and reply["entry"] == user_sites["report_guard"]
        user = struct.unpack("<12Q", bytes.fromhex(memory[f"user-{operation}"]))
        assert user[:6] == (operation, radix, alias_slot, src_root, request_path, dest_slot)
        status, fault = user[6], list(user[7:])
        assert status == (6 if rejected else 0)
        assert fault == ([1, 4, width, cap_guard, guard_width] if rejected else [0] * 5)
        rows.append({
            "operation": operation, "source_cnode_slot": src_root, "source_slot": src_slot,
            "requested_guard": request_guard, "capability_guard": cap_guard, "source_path": request_path,
            "destination_slot": dest_slot, "observed_insertion": not rejected, "reply_status": status,
            "reply_words": fault,
        })
    assert offset == len(points) and "dest-before-2" not in memory
    return {"root_cnode": hex(root_cnode), "radix": radix, "guard_width": guard_width, "results": rows}


def reject_mutations(points, sites, memory, user_sites):
    labels = ("different-minted-guard", "wrong-source-cap", "spurious-insertion",
              "wrong-error-side", "changed-loaded-opcode", "kernel-mode-reply")
    for label in labels:
        stops, raw = deepcopy(points), memory.copy()
        if label == "different-minted-guard":
            stops[2]["rsi"] = 0
        elif label == "wrong-source-cap":
            stops[7]["rsi"] ^= 1
        elif label == "spurious-insertion":
            stops.insert(8, deepcopy(stops[5]))
        elif label == "wrong-error-side":
            reply = list(struct.unpack("<12Q", bytes.fromhex(raw["user-2"])))
            reply[7] = 0
            raw["user-2"] = struct.pack("<12Q", *reply).hex()
        elif label == "changed-loaded-opcode":
            raw["lookup-opcode"] = "90" * 5
        else:
            stops[8]["ring"] = 0
        try:
            guard_cases(stops, sites, raw, user_sites)
        except AssertionError:
            continue
        raise AssertionError(f"accepted {label}")
    return labels


def audit(raw):
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert all(sha256((HERE / name).read_bytes()).hexdigest() == digest
               for name, digest in raw["fixture_inputs"].items())
    build = json.loads((RT / "SEL4-X64-BUILD-SCOPE-01/evidence.json").read_bytes())["profiles"]
    assert set(raw["profiles"]) == {"upstream-default", "fastpath-disabled"}
    result = {}
    for name, run in raw["profiles"].items():
        assert run["media"]["kernel"] == build[name]["elf_sha256"]
        points = parse_stops(run["trace"])
        args = points, run["sites"], run["memory"], run["user_sites"]
        result[name] = guard_cases(*args)
        result[name]["rejected_mutations"] = reject_mutations(*args)
    assert result["upstream-default"] == result["fastpath-disabled"]
    return result


def source_check(raw, archive, git_tree):
    assert sha256(archive.read_bytes()).hexdigest() == raw["source_archive_sha256"]
    assert sha256(git_tree.read_bytes()).hexdigest() == raw["source_tree_sha256"]
    tree = json.loads(git_tree.read_bytes())
    revision = "62e345c240a15671484530b4e6e069ce266c28d7"
    blobs = {node["path"]: node["sha"] for node in tree["tree"] if node["type"] == "blob"}
    anchors = json.loads((HERE / "source-anchors.json").read_bytes())
    with tarfile.open(archive) as source:
        for name, snippets in anchors.items():
            data = source.extractfile(f"seL4-{revision}/{name}").read()
            assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == blobs[name]
            assert all(snippet in data.decode() for snippet in snippets)


def stable(raw):
    normalized = deepcopy(raw)
    for run in normalized["profiles"].values():
        del run["media"]["iso"]
    return normalized


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    parser.add_argument("--compare", type=Path)
    parser.add_argument("--images", type=Path)
    parser.add_argument("--source", type=Path, nargs=2, metavar=("ARCHIVE", "GIT_TREE"))
    args = parser.parse_args()
    raw = json.loads(args.raw.read_bytes())
    summary = audit(raw)
    if args.source:
        source_check(raw, *args.source)
    if args.images:
        elf = runpy.run_path(str(RT / "PC99-M1-TRANSITION-CENSUS-01/elf.py"))
        linked_sites = runpy.run_path(str(HERE / "check.py"))["linked_sites"]
        for name, (path, data, _) in elf["profiles"](args.images).items():
            assert raw["profiles"][name]["sites"] == linked_sites(path, data, elf)
    if args.compare:
        comparison = json.loads(args.compare.read_bytes())
        assert audit(comparison) == summary and stable(comparison) == stable(raw)
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
