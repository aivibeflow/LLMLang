"""Independently check exact registered payloads, lookup locations and maintenance counts."""

import argparse
from base64 import b64decode
from hashlib import sha256
import json
from pathlib import Path


def address_or_size(raw, at):
    """Decode a 64-bit ELF section-header field."""
    return int.from_bytes(raw[at:at + 8], "little")


def sections(image):
    """Read physical sections from the retained GDB registration bytes."""
    assert image[:6] == b"\x7fELF\x02\x01"
    start = address_or_size(image, 40)
    stride = int.from_bytes(image[58:60], "little")
    count = int.from_bytes(image[60:62], "little")
    strings = start + stride * int.from_bytes(image[62:64], "little")
    names_start = address_or_size(image, strings + 24)
    values = {}
    for location in range(start, start + count * stride, stride):
        index = names_start + int.from_bytes(image[location:location + 4], "little")
        name = image[index:image.index(0, index)].decode("ascii")
        offset = address_or_size(image, location + 24)
        size = address_or_size(image, location + 32)
        values[name] = (address_or_size(image, location + 16), image[offset:offset + size])
    return values


def check_file(blob, expected):
    """Check exact bytes before using their section address relation."""
    assert len(blob) == expected["bytes"] and sha256(blob).hexdigest() == expected["sha256"]


def project(raw):
    """Resolve finite observations without comparing ASLR-dependent image addresses."""
    projections = {}
    for label, phase in raw["phases"].items():
        registered = b64decode(phase["registered_elf_base64"], validate=True)
        check_file(registered, phase["symbol_file"])
        decoded = sections(registered)
        base, code = decoded[phase["text_section"]]
        assert base == phase["loaded_entry"]
        check_file(code, phase["text"])
        check_file(decoded[".debug_line"][1], phase["dwarf_line_table"])
        assert (phase["registration_version"], phase["register_action"], phase["unregister_action"]) == (1, 1, 2)
        assert phase["removed"] is True and phase["cases"] == 4596
        assert phase["observation_sha256"] == "bfbb7639091a981c977c8cdf5a7753346964d78b13568051ab0fb484f57e7e7f"
        events = phase["callback_sites"]
        assert [event["file"] for event in events] == ["/llmlang/source/checked_add.fixture"] * 2
        expected_lines = [2, 7] if label == "base" else [2, 9]
        assert [event["line"] for event in events] == expected_lines
        assert [event["offset"] for event in events] == [26, 45]
        assert phase["callback_return_offsets"] == [28, 48]
        projections[label] = {k: phase[k] for k in ("cases", "register_action", "unregister_action",
                                                    "callback_sites", "callback_return_offsets", "text")}
        projections[label] |= {"line_table_bytes": len(decoded[".debug_line"][1]),
                               "symbol_file_bytes": len(registered)}
    before, after = (raw["phases"][label] for label in ("base", "edit"))
    assert before["symbol_file"] != after["symbol_file"] and before["text"] == after["text"]
    assert before["dwarf_line_table"] != after["dwarf_line_table"]
    return projections


def main():
    """Check stable observations across two separately launched native sessions."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    first, second = (json.loads(path.read_text()) for path in (args.first, args.second))
    assert (first["seed"], second["seed"]) == ("37", "91")
    for field in ("baseline", "pins", "cases_sha256"):
        assert first[field] == second[field]
    for tool in ("probe_source", "library", "readers", "compiler", "llvm"):
        assert first["tools"][tool] == second["tools"][tool]
    result = project(first)
    assert result == project(second)
    print(json.dumps({"shared_stable_observations": result,
                      "cases_per_session": sum(row["cases"] for row in result.values()),
                      "registration_events_per_session": len(result) * 2,
                      "closed_c3": False}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
