"""Reconstruct each full-path outcome from an independent table and message graph."""
from collections import defaultdict
import json
from pathlib import Path
import sys
from pin import provenance

# Columns are A/report, B/report, A/sh, B/sh, A/socket, B/socket.
TABLE = {
    "none": ("DA", "DB", "I", "I", "N", "N"),
    "bin": ("DA", "DB", "J", "I", "N", "N"),
    "net": ("DA", "DB", "I", "I", "F", "N"),
    "both": ("DA", "DB", "J", "I", "F", "N"),
}
OBJECT = dict(DA="ABC", DB="XYZ", I="stock", J="custom", N="direct", F="filtered")
PATHS = (("/data/report", "report"), ("/bin/sh", "sh"), ("/net/socket", "socket"))


def expected(i, meta):
    policy, offset = divmod(i, 48)
    group, slot = divmod(offset, 12)
    profile = tuple(TABLE)[group]
    table = TABLE[profile]
    path, suffix = PATHS[slot // 4]
    client, root, credential = (("A", "RA", "a"), ("B", "RB", "b"))[slot % 2]
    target = table[2 * (slot // 4) + slot % 2]
    obj = OBJECT[target]
    # Only the final four slots can touch a dormant node.
    start = int(slot >= 8 and slot == 8 + table[4:].index(target))
    if policy:
        edges = [(client, root, path), (root, target, suffix),
                 (target, root, obj), (root, client, obj)]
    else:
        edges = [(client, "VFS", path), ("VFS", target, suffix), (target, client, obj)]
    if start:
        sender = edges[0][1]
        edges[1:1] = [(sender, "launcher", target), ("launcher", sender, "ready")]
    return dict(meta, ordinal=i + 1, mode=("central", "delegated")[policy],
                profile=profile, client=client, root=root, path=path,
                temperature=("cold", "warm")[slot % 4 // 2], target=target,
                object=obj, starts=start, cost=3 + policy + 2 * start,
                messages=[[*edge, credential, "read"] for edge in edges], verdict="opened")


def verify(lines, meta):
    if len(lines) != 96:
        raise ValueError("roster length")
    pairs = defaultdict(list)
    for i, line in enumerate(lines):
        row = expected(i, meta)
        if line != json.dumps(row, sort_keys=True):
            raise ValueError(f"record {i + 1}")
        if i >= 48:
            left, right = json.loads(lines[i - 48]), json.loads(line)
            delta = right["cost"] - left["cost"]
            if delta != 1:
                raise ValueError("paired cost")
            pairs[row["profile"] + "/" + row["temperature"]].append(delta)
    return dict(opens=len(lines), paired_message_deltas=pairs)


if __name__ == "__main__":
    data = Path(sys.argv[1]).read_text().splitlines()
    print(json.dumps(verify(data, provenance()), sort_keys=True))
