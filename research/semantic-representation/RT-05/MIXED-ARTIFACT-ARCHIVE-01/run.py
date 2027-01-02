"""Compare physical archives over a typed graph and exact checked evidence."""

from collections import Counter, defaultdict
from copy import deepcopy
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOTYPE = ROOT / "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
sys.path.insert(0, str(PROTOTYPE))

from src.persistence import dumps_graph, loads_graph
from src.semantic_graph import RelationStore
from src.spg_admission import validate
from src.spg_representation import Graph, Implementation, Operation, Program, compile_program, observe

SCHEMA = "rt05-mixed-artifact-v1"
LAYOUTS = ("whole", "by-kind", "by-record")
EDITS = ("baseline", "rename-parameter", "interface", "contract", "result-type",
         "body", "test-domain", "model-profile", "checker")
SIZES = (1, 16, 64)
SAMPLES = (0, 1, 3)


@dataclass(frozen=True)
class Archive:
    root: str
    blocks: dict[str, bytes]


def encode(value):
    """Encode exact container bytes without changing the graph's own hash rules."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode()


def digest(data):
    """Compute the fixture's SHA-256 address for exact bytes."""
    return sha256(data).hexdigest()


def row(kind, value):
    """Label a row with its storage partition and exact content."""
    return {"kind": kind, "value": value}


def fixture(size, edit):
    """Build a pinned scalar program with one edited callable and untouched peers."""
    parameter = "renamed" if edit == "rename-parameter" else "x"
    contracts = {"trace": (("observed",),)}
    if edit == "contract":
        contracts["revised"] = (("observed",), ())
    operations = {}
    implementations = {}
    bindings = {}
    for i in range(size):
        slot = f"entry{i}"
        target = i == 0
        export = "Changed" if target and edit == "interface" else f"Entry{i}"
        result = "Bool" if target and edit == "result-type" else "Int"
        contract = "revised" if target and edit == "contract" else "trace"
        operations[slot] = Operation(export, ("Int",), result, contract)
        offset = i + (2 if target and edit == "body" else 1)
        term = f"{parameter} == 0" if result == "Bool" else f"{parameter} + {offset}"
        implementations[slot] = Implementation(slot, (parameter,), f'emit("observed", {term})')
        bindings[slot] = slot
    return compile_program(Program(contracts, operations, implementations, bindings))


def expectation(model, argument):
    """Evaluate the declared finite model without interpreting an SPG body."""
    value = argument == 0 if model["result"] == "Bool" else argument + model["offset"]
    return [value, ["observed"]]


def subject(graph, slot, kind):
    """Look up a fixture selection by its exact semantic role."""
    return graph.snapshot.mapping[f"{kind}:{slot}"]


def build_rows(size, edit):
    """Export graph rows and separately generate tests, models and replay receipts."""
    graph = fixture(size, edit)
    wire = json.loads(dumps_graph(graph.store, RelationStore(), [graph.snapshot]))
    values = wire["payload"].pop("values")
    rows = {"graph/header": row("graph-header", wire)}
    rows.update({f"graph/{value['value_hash']}": row(value["kind"], value) for value in values})
    for i in range(size):
        slot = f"entry{i}"
        model = {
            "result": "Bool" if i == 0 and edit == "result-type" else "Int",
            "offset": i + (2 if i == 0 and edit == "body" else 1),
            "profile": "scalar-alternate-v1" if i == 0 and edit == "model-profile" else "scalar-v1",
        }
        test = {
            "operation": subject(graph, slot, "operation"),
            "inputs": list(SAMPLES) + ([-1] if i == 0 and edit == "test-domain" else []),
        }
        observations = [[argument, expectation(model, argument)] for argument in test["inputs"]]
        proof = {
            "implementation": subject(graph, slot, "implementation"),
            "binding": subject(graph, slot, "binding"),
            "test": digest(encode(test)),
            "model": digest(encode(model)),
            "checker": "finite-observation-v2" if i == 0 and edit == "checker" else "finite-observation-v1",
            "observations": observations,
        }
        rows[f"test/{slot}"] = row("test", test)
        rows[f"model/{slot}"] = row("model", model)
        rows[f"proof/{slot}"] = row("proof", proof)
    return rows


def pack(rows, layout):
    """Store well-formed row maps as one block, by kind, or independently."""
    objects = {}

    def put(block):
        """Keep each exact encoded physical block once."""
        data = encode(block)
        key = digest(data)
        objects[key] = data
        return key

    if layout == "whole":
        root = put({"schema": SCHEMA, "layout": layout, "rows": rows})
    elif layout in ("by-kind", "by-record"):
        groups = defaultdict(dict)
        for slot, entry in rows.items():
            groups[entry["kind"] if layout == "by-kind" else slot][slot] = entry
        root = put({"schema": SCHEMA, "layout": layout, "blocks": sorted(put(group) for group in groups.values())})
    else:
        raise ValueError("unsupported layout")
    return Archive(root, objects)


def unpack(archive):
    """Check physical address integrity and rebuild the exact slot map."""
    def read(key):
        """Decode only canonical bytes at the expected address."""
        try:
            data = archive.blocks[key]
        except KeyError as exc:
            raise ValueError("missing physical block") from exc
        content = json.loads(data)
        if digest(data) != key or encode(content) != data:
            raise ValueError("block integrity")
        return content

    root = read(archive.root)
    if root["schema"] != SCHEMA:
        raise ValueError("unsupported archive schema")
    if root["layout"] == "whole":
        return root["rows"]
    if root["layout"] not in ("by-kind", "by-record"):
        raise ValueError("unsupported layout")
    rows = {}
    for key in root["blocks"]:
        block = read(key)
        if rows.keys() & block.keys():
            raise ValueError("duplicate archive slot")
        rows.update(block)
    return rows


def check(rows):
    """Admit the typed graph and recompute observations before using a receipt."""
    if rows["graph/header"]["kind"] != "graph-header":
        raise ValueError("graph header kind")
    header = deepcopy(rows["graph/header"]["value"])
    graph_rows = []
    for slot, record in rows.items():
        if slot.startswith("graph/") and slot != "graph/header":
            value = record["value"]
            if slot != f"graph/{value['value_hash']}" or record["kind"] != value["kind"]:
                raise ValueError("graph row identity")
            graph_rows.append(value)
    graph_rows.sort(key=lambda value: value["value_hash"])
    header["payload"]["values"] = graph_rows
    store, relations, snapshots = loads_graph(encode(header) + b"\n")
    graph = Graph(store, snapshots[0])
    validate(graph)
    if dumps_graph(store, relations, snapshots) != encode(header) + b"\n":
        raise ValueError("graph changed during reconstruction")

    slots = sorted(key.split(":", 1)[1] for key in graph.snapshot.mapping if key.startswith("operation:"))
    receipts = 0
    observed = 0
    for slot in slots:
        picked = [rows.get(f"{kind}/{slot}") for kind in ("test", "model", "proof")]
        if [record["kind"] if record else None for record in picked] != ["test", "model", "proof"]:
            raise ValueError("artifact role or presence")
        test, model, proof = (record["value"] for record in picked)
        if model["profile"] not in ("scalar-v1", "scalar-alternate-v1"):
            raise ValueError("unsupported model")
        if test["operation"] != subject(graph, slot, "operation"):
            raise ValueError("test operation mismatch")
        expected_scope = (subject(graph, slot, "implementation"), subject(graph, slot, "binding"),
                          digest(encode(test)), digest(encode(model)))
        if tuple(proof[k] for k in ("implementation", "binding", "test", "model")) != expected_scope:
            raise ValueError("stale receipt")
        if proof["checker"] not in ("finite-observation-v1", "finite-observation-v2"):
            raise ValueError("unchecked verifier")
        expected = []
        for argument in test["inputs"]:
            value, trace = observe(graph, slot, (argument,))
            model_value, model_trace = expectation(model, argument)
            if type(value) is not type(model_value) or value != model_value or list(trace) != model_trace:
                raise ValueError("reference observation mismatch")
            expected.append([argument, [value, list(trace)]])
        if encode(expected) != encode(proof["observations"]):
            raise ValueError("receipt observation mismatch")
        observed += len(expected)
        receipts += 1
    return {"root": graph.snapshot.root_hash, "observed": observed, "receipts": receipts}


def negative_controls():
    """Require semantic rejection after even a byte-valid repack."""
    current = build_rows(1, "body")
    baseline = build_rows(1, "baseline")
    altered = deepcopy(current["proof/entry0"])
    altered["value"]["observations"][0][1][0] += 1
    unsupported = deepcopy(current["proof/entry0"])
    unsupported["value"]["checker"] = "unknown"
    layouts = {
        "stale": ({**current, "proof/entry0": baseline["proof/entry0"]}, "stale receipt"),
        "wrong-kind": ({**current, "proof/entry0": current["model/entry0"]}, "artifact role or presence"),
        "absent": ({k: v for k, v in current.items() if k != "proof/entry0"}, "artifact role or presence"),
        "outcome": ({**current, "proof/entry0": altered}, "receipt observation mismatch"),
        "checker": ({**current, "proof/entry0": unsupported}, "unchecked verifier"),
    }
    rejected = {}
    for name, (rows, expected) in layouts.items():
        try:
            check(unpack(pack(rows, "by-kind")))
        except ValueError as exc:
            if str(exc) != expected:
                raise
            rejected[name] = str(exc)
        else:
            raise ValueError(f"accepted invalid control {name}")
    packed = pack(current, "by-record")
    header = json.loads(packed.blocks[packed.root])
    key = header["blocks"][0]
    for name, content, diagnostic in (
        ("missing-block", None, "missing physical block"),
        ("replaced-block", b"{}", "block integrity"),
    ):
        damaged = dict(packed.blocks)
        if content is None:
            del damaged[key]
        else:
            damaged[key] = content
        try:
            unpack(Archive(packed.root, damaged))
        except ValueError as exc:
            if str(exc) != diagnostic:
                raise
            rejected[name] = str(exc)
        else:
            raise ValueError(f"accepted invalid control {name}")
    return rejected


def pinned_sources():
    """Verify shared semantic inputs against the pinned Git revision."""
    names = ("persistence.py", "spg_representation.py", "spg_admission.py", "semantic_graph.py")
    result = {}
    for name in names:
        path = PROTOTYPE / "src" / name
        relative = path.relative_to(ROOT).as_posix()
        pinned = subprocess.check_output(["git", "show", f"{BASE}:{relative}"], cwd=ROOT, timeout=30)
        if path.read_bytes() != pinned:
            raise ValueError(f"semantic input changed: {relative}")
        result[relative] = digest(pinned)
    return result


def run():
    """Measure byte-exact reconstruction and per-edit physical reuse."""
    stats = []
    for size in SIZES:
        original = build_rows(size, "baseline")
        archives = {layout: pack(original, layout) for layout in LAYOUTS}
        for edit in EDITS:
            rows = build_rows(size, edit)
            changed = Counter(rows[slot]["kind"] for slot in rows if rows[slot] != original.get(slot))
            for layout in LAYOUTS:
                archive = pack(rows, layout)
                restored = unpack(archive)
                if restored != rows:
                    raise ValueError("archive reconstructed different rows")
                outcomes = check(restored)
                new = archive.blocks.keys() - archives[layout].blocks.keys()
                stats.append({
                    "entries": size, "edit": edit, "layout": layout,
                    "total_objects": len(archive.blocks), "total_bytes": sum(map(len, archive.blocks.values())),
                    "new_objects": len(new), "new_bytes": sum(len(archive.blocks[key]) for key in new),
                    "changed_rows_by_kind": dict(sorted(changed.items())), **outcomes,
                })
    return {
        "baseline": BASE, "python": platform.python_version(), "fixture_sha256": digest(Path(__file__).read_bytes()),
        "inputs": pinned_sources(), "records": stats, "negative_controls": negative_controls(),
    }


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, sort_keys=True))
