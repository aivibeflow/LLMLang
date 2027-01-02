"""Compare exact recursive AVL subjects, owned shapes, caches and both-child scans."""

import argparse
from collections import Counter
import ctypes as c
from functools import cache
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PACKAGE = "t46_avl"
LIMIT = 12
KEYS = (-(1 << 31), -20, -8, -2, 0, 3, 9, 20, (1 << 31) - 1)
SIGNATURES = {
    "height": "(cells: CMutPtr<I64>, root: I64) -> I64",
    "refresh": "(cells: CMutPtr<I64>, root: I64) -> I64",
    "rotate": "(cells: CMutPtr<I64>, root: I64, leftward: Bool) -> I64",
    "insert": "(cells: CMutPtr<I64>, used: CMutPtr<I64>, root: I64, key: I32) -> I64",
    "scan": "(cells: CConstPtr<I64>, root: I64, out: CMutPtr<I64>) -> U64",
}
DIRECT = {"height": set(), "refresh": {"height"}, "rotate": {"refresh"},
          "insert": {"height", "insert", "refresh", "rotate"}, "scan": {"scan"}}
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons


def digest(raw):
    """Identify exact source, evidence or model bytes."""
    return sha256(raw).hexdigest()


def encoded(value):
    """Encode an ordered record for digest comparison."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


@cache
def height(tree):
    """Recompute height structurally without referencing any cached field."""
    return 0 if tree is None else 1 + max(height(tree[1]), height(tree[2]))


def size(tree):
    """Count allocated tree nodes by following the independent immutable shape."""
    return 0 if tree is None else 1 + size(tree[1]) + size(tree[2])


def inorder(tree):
    """List the keys using both subtree links."""
    if tree is None:
        return []
    key, left, right = tree
    return inorder(left) + [key] + inorder(right)


@cache
def admitted(keys):
    """Enumerate every shape whose children partition the keys and satisfy AVL balance."""
    if not keys:
        return (None,)
    trees = []
    for position, key in enumerate(keys):
        for left in admitted(keys[:position]):
            for right in admitted(keys[position + 1:]):
                if abs(height(left) - height(right)) <= 1:
                    trees.append((key, left, right))
    return tuple(trees)


def expected_insert(tree, item, controls, lose_middle=False):
    """Construct new immutable shapes and record each single or double rotation choice."""
    if tree is None:
        return item, None, None
    key, left, right = tree
    if key == item:
        return tree
    if item < key:
        left = expected_insert(left, item, controls, lose_middle)
    else:
        right = expected_insert(right, item, controls, lose_middle)
    if abs(height(right) - height(left)) <= 1:
        return key, left, right
    if height(left) > height(right):
        x, a, b = left
        if height(b) <= height(a):
            controls.append(("LL", b is not None))
            return x, a, (key, None if lose_middle else b, right)
        middle, c_, d = b
        controls.append(("LR", c_ is not None or d is not None))
        return middle, (x, a, None if lose_middle else c_), (key, None if lose_middle else d, right)
    y, b, c_ = right
    if height(b) <= height(c_):
        controls.append(("RR", b is not None))
        return y, (key, left, None if lose_middle else b), c_
    middle, a, d = b
    controls.append(("RL", a is not None or d is not None))
    return middle, (key, left, None if lose_middle else a), (y, None if lose_middle else d, c_)


def publish(client, variant):
    """Publish typed bodies, then compare their exact graph edges as well as source bytes."""
    operations = [VERSION, PLAIN]
    bodies = {name: json.loads((HERE / f"{name}.body.json").read_bytes())["canonicalBody"].strip() for name in SIGNATURES}
    if variant == "lost_middle":
        body = bodies["rotate"]
        assert body.count("= middle;") == 1
        bodies["rotate"] = body.replace("= middle;", "= -1i64;")
    if variant == "omitted_child":
        body = bodies["scan"]
        assert body.count("scan(cells, right,") == 1
        bodies["scan"] = body.replace("scan(cells, right,", "scan(cells, left,")
    for name, body in bodies.items():
        operations.extend((function(name, SIGNATURES[name], body),
                           *binding(name, exported=name in ("insert", "scan"))))
    package = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    current = client.call("apply_change_set", apply_request(package["workspace_id"], 0, variant, operations))
    verification = client.call("verify_workspace", scope(current))["report"]["report"]
    assert verification["status"] == "ASSUMPTIONS_RECORDED"
    objects = {}
    ids = current["identities"]
    base = f"llmlang://workspace/{current['workspace_id']}/object"
    for name, source in bodies.items():
        row = read_object(client, f"{base}/functions/{ids[name]}")
        assert row["row"]["canonical_body"] == source, row["row"]["canonical_body"]
        signature_hash = row["row"]["function_signature_hash"]
        typed = read_object(client, f"{base}/function_signatures/{signature_hash}")["row"]
        assert typed["function_signature_content"] == SIGNATURES[name]
        relations = {kind: sorted({edge["uri"].rsplit("/", 1)[-1] for edge in row["outgoing"]
                                   if edge["relation"] == kind}) for kind in ("Callee", "RequiredContract")}
        assert relations == {"Callee": sorted(ids[callee] for callee in DIRECT[name]),
                             "RequiredContract": [ids["plain"]] if DIRECT[name] else []}, (name, relations)
        boundary, = [entry for entry in verification["primitive_boundaries"]
                     if entry["implementation_hash"] == ids[name]]
        assert boundary["primitive"] == "unsafe_source" and boundary["status"] == "ASSUMED"
        objects[name] = {"implementation": ids[name], "body": source, "signature": typed, "relations": relations,
                         "provided_contract": row["row"]["provided_contract_hash"], "boundary": boundary}
    committed = client.call("commit_workspace", scope(current))
    return committed, {"status": verification["status"], "objects": objects,
                       "manifest": json.loads((Path(committed["package_path"]) / "manifest.json").read_bytes())}


def pack(x, cells):
    """Allocate the nodes once and store exact independent initial cache values."""
    if x is None:
        return -1
    key, lower, upper = x
    left = pack(lower, cells)
    right = pack(upper, cells)
    reference = len(cells) // 5
    cells.extend((key, left, right, size(x), height(x)))
    return reference


def unpack(flat, used, root):
    """Check unique ownership, exact cache fields and bounded child references."""
    seen, violations = set(), Counter()

    def visit(index):
        """Decode one subtree and calculate its uncached size and height."""
        if index == -1:
            return None, 0, 0
        assert 0 <= index < used and index not in seen, (index, used, seen)
        seen.add(index)
        key, left, right, cached_size, cached_height = flat[5 * index:5 * index + 5]
        l, lc, lh = visit(left)
        r, rc, rh = visit(right)
        length, depth = 1 + lc + rc, 1 + max(lh, rh)
        assert cached_size == length and cached_height == depth
        violations["imbalanced_nodes"] += abs(lh - rh) > 1
        return (key, l, r), length, depth

    tree, _, _ = visit(root)
    violations["unreachable_nodes"] = used - len(seen)
    return tree, violations


def expected_wrong_scan(tree):
    """Evaluate the omitted-right-call control with its precise second recursion edge."""
    if tree is None:
        return []
    key, left, _ = tree
    first = expected_wrong_scan(left)
    return first + [key] + first


def native(artifact, variant):
    """Compare concrete shapes, allocation identities and full traversal on the declared finite domain."""
    library = c.CDLL(str(artifact))
    apply = library.llmlang_c_insert
    scan = library.llmlang_c_scan
    ptr = c.POINTER(c.c_int64)
    apply.argtypes = (ptr, ptr, c.c_int64, c.c_int32)
    apply.restype = c.c_int64
    scan.argtypes = (ptr, c.c_int64, ptr)
    scan.restype = c.c_uint64
    assert scan(None, -1, None) == 0
    counts, stream, examples = Counter(), sha256(), {}
    for length in range(8):
        for words in combinations(KEYS, length):
            for tree in admitted(words):
                cells = []
                initial = pack(tree, cells)
                scrambled = cells.copy()
                for index in range(length):
                    scrambled[5 * index + 3:5 * index + 5] = [777, -17]
                expect_entry = expected_wrong_scan(tree) if variant == "omitted_child" else list(words)
                for fields in (cells, scrambled):
                    entry = (c.c_int64 * len(fields))(*fields)
                    out = (c.c_int64 * 65)(*([-373] * 65))
                    count = scan(entry, initial, out)
                    assert list(out[:count]) == expect_entry and list(entry) == fields
                    assert list(out[count:]) == [-373] * (65 - count)
                    stream.update(encoded([tree, fields, list(out[:count])]) + b"\n")
                    counts["entry_scans"] += 1
                    counts["entry_wrong_scan"] += expect_entry != list(words)
                for key in KEYS:
                    memory = (c.c_int64 * (5 * LIMIT + 2))(71, *cells, *([0] * (5 * LIMIT - len(cells))), -31)
                    pointed = c.cast(c.byref(memory, 8), ptr)
                    used = c.c_int64(length)
                    rotations = []
                    expected = expected_insert(tree, key, rotations, variant == "lost_middle")
                    root = apply(pointed, c.byref(used), initial, key)
                    added = int(key not in words)
                    assert used.value == length + added
                    assert memory[0] == 71 and memory[-1] == -31
                    partition = list(memory)[1:-1]
                    assert all(value == 0 for value in partition[5 * used.value:])
                    assert partition[:5 * length:5] == cells[::5]
                    if added:
                        assert partition[5 * length] == key
                    if not added:
                        assert root == initial and partition[:len(cells)] == cells
                    shape, differences = unpack(partition, used.value, root)
                    assert shape == expected, (key, tree, shape, expected, rotations)
                    ordered = sorted(set(words) | {key})
                    keys = inorder(shape)
                    assert keys == sorted(set(keys))
                    drift = keys != ordered
                    if variant != "lost_middle":
                        assert not drift and not any(differences.values())
                    output = (c.c_int64 * 65)(*([-373] * 65))
                    before = tuple(memory)
                    count = scan(pointed, root, output)
                    read = list(output[:count])
                    assert tuple(memory) == before and list(output[count:]) == [-373] * (65 - count)
                    expect_read = expected_wrong_scan(shape) if variant == "omitted_child" else keys
                    assert read == expect_read
                    misses = read != keys
                    counts.update(cases=1, inserted=added, duplicate=1 - added, lost_membership=int(drift),
                                  wrong_scan=int(misses), detached=differences["unreachable_nodes"],
                                  imbalanced_shape=int(differences["imbalanced_nodes"] > 0),
                                  traversed=count)
                    for label, retained_middle in rotations:
                        counts[label] += 1
                        counts[label + "_middle"] += int(retained_middle)
                    fields = (tree, key, shape, added, rotations, read, differences)
                    stream.update(encoded(fields) + b"\n")
                    for label, middle in rotations:
                        if middle:
                            examples.setdefault("transferred_middle_" + label, fields)
                    if misses:
                        examples.setdefault("wrong_scan", fields)
                    if drift:
                        examples.setdefault("lost_membership", fields)
    assert all(counts[label] and counts[label + "_middle"] for label in ("LL", "LR", "RR", "RL"))
    return {"counts": counts, "digest": stream.hexdigest(), "examples": examples}


def main():
    """Verify the structural model and replay three exact dependency-bound Toolchain subjects."""
    parser = argparse.ArgumentParser(description=__doc__)
    for item in ("server", "lean"):
        parser.add_argument(item, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    proof = HERE / "Tree.lean"
    axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)], text=True, timeout=40).splitlines()
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert len(axioms) == 16 and all(set(row.partition("[")[2].rstrip("]").split(", ")) <= allowed
                                     for row in axioms if "[" in row)
    variants = {}
    with TemporaryDirectory(prefix="llmlang-t46-") as folder:
        for variant in ("reference", "lost_middle", "omitted_child"):
            try:
                with server(args.server, Path(folder) / variant) as client:
                    published, objects = publish(client, variant)
                    builds = {}
                    for level, optimize in (("O0", False), ("O3", True)):
                        build = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                              "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                              "optimize": optimize})
                        builds[level] = native(Path(build["artifact"]), variant)
                    assert builds["O0"] == builds["O3"]
                    identity = digest(encoded({"subjects": objects, "model": digest(proof.read_bytes())}))
                    variants[variant] = {"subject": objects, "builds": builds, "binding": identity}
            finally:
                shutdown_suite_daemons()
    first = variants["reference"]
    changed = variants["lost_middle"]
    assert first["subject"]["objects"]["insert"]["body"] == changed["subject"]["objects"]["insert"]["body"]
    assert first["subject"]["objects"]["rotate"]["implementation"] != changed["subject"]["objects"]["rotate"]["implementation"]
    assert first["binding"] != changed["binding"] and first["binding"] != variants["omitted_child"]["binding"]
    source_paths = [HERE / f"{name}.body.json" for name in SIGNATURES]
    print(json.dumps({"axioms": axioms, "keys": KEYS, "capacity": LIMIT, "variants": variants,
                      "python": platform.python_version(), "lean": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
                      "tools": {name: digest(path.read_bytes()) for name, path in vars(args).items()},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), proof, *source_paths, ROOT / "agent-test-tasks/examples/T46-balanced-search-tree.md")}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
