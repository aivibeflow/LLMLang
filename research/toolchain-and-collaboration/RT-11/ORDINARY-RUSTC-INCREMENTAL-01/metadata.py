"""Compare the emitted metadata sections from the separate reproducible diagnostic run."""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import subprocess

ROUTES = ("warm_base", "warm_base_repeat", "warm_edited", "warm_edited_repeat", "fresh_edited")


def output(argv):
    """Capture deterministic GNU binutils output without color or an ambient locale."""
    return subprocess.check_output(argv, env={"LC_ALL": "C"}, timeout=20)


def inspect_readelf(path, archive_row):
    """Verify extracted member identity and hash each named nonempty ELF section."""
    data = path.read_bytes()
    assert (len(data), sha256(data).hexdigest()) == (archive_row["bytes"], archive_row["sha256"])
    sections = {}
    listing = output(["/usr/bin/readelf", "--wide", "--sections", path]).decode()
    symbols = output(["/usr/bin/readelf", "--wide", "--syms", path]).decode().splitlines()
    for line in listing.splitlines():
        found = re.match(r"^\s*\[\s*\d+\]\s+(\.\S+)\s+(\S+)\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)", line)
        if found:
            name, kind, offset_hex, size_hex = found.groups()
            offset, size = int(offset_hex, 16), int(size_hex, 16)
            assert 0 <= offset <= len(data) - size
            blob = data[offset:offset + size]
            sections[name] = {"type": kind, "bytes": len(blob), "sha256": sha256(blob).hexdigest()}
    assert ".rmeta" in sections
    strings = set(output(["/usr/bin/strings", "-a", "-n", "8", path]).splitlines())
    return {"member": archive_row, "sections": sections, "elf_symbols": symbols,
            "printable_strings": {"distinct": len(strings), "sorted_sha256": sha256(b"\n".join(sorted(strings))).hexdigest()}}, strings


def main():
    """Localize the discrepancy without interpreting rustc serialization."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scratch", type=Path)
    args = parser.parse_args()
    replay_file = args.scratch / "replay-113.json"
    replay = json.loads(replay_file.read_bytes())
    assert replay["seed"] == "113"
    tools = {}
    for name in ("readelf", "strings"):
        path = Path("/usr/bin") / name
        with path.open("rb") as stream:
            tools[name] = {"sha256": file_digest(stream, "sha256").hexdigest(),
                           "version": output([path, "--version"]).decode().splitlines()[0]}
    rows = {}
    strings = {}
    for index, route in enumerate(ROUTES):
        archived, = [row for row in replay["observations"][route]["archive_members"] if row["role"] == "metadata"]
        member = args.scratch / f"metadata-{index}.rmeta"
        rows[route], strings[route] = inspect_readelf(member, archived)
    comparisons = {}
    for earlier, later in (("warm_base", "warm_base_repeat"), ("warm_edited", "warm_edited_repeat"),
                           ("warm_edited", "fresh_edited")):
        left, right = rows[earlier], rows[later]
        assert left["sections"].keys() == right["sections"].keys()
        differences = sorted(key for key in left["sections"] if left["sections"][key] != right["sections"][key])
        assert differences == [".rmeta"] and left["elf_symbols"] == right["elf_symbols"]
        comparisons[f"{earlier}_vs_{later}"] = {"differing_elf_sections": differences,
                                               "left_only_printable_strings": len(strings[earlier] - strings[later]),
                                               "right_only_printable_strings": len(strings[later] - strings[earlier])}
    print(json.dumps({"tools": tools, "metadata": rows, "comparisons": comparisons,
                      "replay_sha256": sha256(replay_file.read_bytes()).hexdigest()}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
