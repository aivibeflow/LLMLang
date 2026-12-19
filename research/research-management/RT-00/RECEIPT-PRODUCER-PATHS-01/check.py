"""Resolve a selected cohort from archived producer expressions without executing them."""

import ast
from collections import Counter
from functools import cache
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import platform
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = HERE.parent / "RECEIPT-ALL-FILE-TYPES-01/evidence.json"
GROUPS = {
    "JIT-SHARED-CONFORMANCE-01": ("run.py", "sources_sha256"),
    "LAYER-BOUNDARIES-01": ("check.py", "sources"),
    "LIBRARY-CONTRACT-01": ("check.py", "sources"),
    "PORTABLE-MANIFEST-01": ("check.py", "sources"),
    "POSIX-CROSS-LIBC-01": ("run.py", "source_sha256"),
    "COMPOSED-MAPPING-IPC-01": ("run.py", "sources_sha256"),
    "RV64-HAL-QEMU-01": ("run.py", "source_sha256"),
    "RV64-LIVE-FRAME-IPC-01": ("run.py", "sources"),
    "RV64-TIMER-PREEMPTION-01": ("run.py", "sources"),
    "LAYERED-CACHE-01": ("run.py", "sources_sha256"),
    "MERGE-RESOLUTION-BOUNDARY-01": ("check.py", "sources"),
}

# Local names in producers that are assigned elsewhere for unrelated computations.
# The selected assignment is the one feeding the source-manifest expression.
ASSIGNMENTS = {
    "JIT-SHARED-CONFORMANCE-01": {"files": 85},
    "PORTABLE-MANIFEST-01": {"paths": 103},
    "COMPOSED-MAPPING-IPC-01": {"sources": 154},
}

# Imported producer attributes are followed only through these inspected, explicit
# Python importlib bindings. The archived excerpt is checked byte-for-byte below.
IMPORTS = {
    ("LIBRARY-CONTRACT-01", "PACKAGE"): (16, 19, (
        'PACKAGE_SOURCE = HERE.parent / "PACKAGE-CONTENT-01" / "check.py"',
        'spec = importlib.util.spec_from_file_location("logical_package", PACKAGE_SOURCE)',
        "PACKAGE = importlib.util.module_from_spec(spec)",
        "spec.loader.exec_module(PACKAGE)",
    )),
    ("PORTABLE-MANIFEST-01", "previous"): (18, 20, (
        'spec = importlib.util.spec_from_file_location("independent_manifest", INDEPENDENT / "run.py")',
        "previous = importlib.util.module_from_spec(spec)",
        "spec.loader.exec_module(previous)",
    )),
    ("LAYERED-CACHE-01", "prior"): (16, 18, (
        'spec = spec_from_file_location("layered_cache_controls", PREVIOUS / "run.py")',
        "prior = module_from_spec(spec)",
        "spec.loader.exec_module(prior)",
    )),
}


@cache
def read(revision, path):
    """Read one archived Git object by the cited repository path."""
    return subprocess.check_output(["git", "show", f"{revision}:{path}"], cwd=ROOT)


@cache
def paths_in(revision, directory):
    """List archived regular paths without reading or executing their contents."""
    raw = subprocess.check_output(["git", "ls-tree", "-z", revision, f"{directory}/"], cwd=ROOT)
    paths = []
    for record in raw.split(b"\0"):
        if record:
            metadata, name = record.split(b"\t", 1)
            if metadata.startswith((b"100644 blob ", b"100755 blob ")):
                paths.append(PurePosixPath(name.decode()))
    return paths


class Source:
    """Interpret a narrow whitelist of static path expressions from one producer."""

    def __init__(self, tree, filename, visited):
        self.tree = tree
        self.filename = filename
        self.raw = read(tree, filename)
        self.text = self.raw.decode()
        self.module = ast.parse(self.text)
        self.visited = visited
        self.study = self.filename.parent.name

    def record(self, node):
        """Keep the source location and exact text for every resolved declaration."""
        line, end = node.lineno, node.end_lineno
        self.visited[self.filename, line, end] = "\n".join(self.text.splitlines()[line - 1:end])

    def assignment(self, name):
        """Locate the unambiguous archived assignment for a reviewed source value."""
        target_line = ASSIGNMENTS.get(self.study, {}).get(name)
        assignment, = [
            node for node in ast.walk(self.module) if isinstance(node, ast.Assign)
            and any(isinstance(target, ast.Name) and target.id == name for target in node.targets)
            and (target_line is None or node.lineno == target_line)
        ]
        self.record(assignment)
        return self.evaluate(assignment.value)

    def imported(self, module, member):
        """Resolve a named import to its pinned module and follow only its path attribute."""
        start, end, expected = IMPORTS[self.study, module]
        source = self.text.splitlines()[start - 1:end]
        assert tuple(source) == expected
        self.visited[self.filename, start, end] = "\n".join(source)
        line = next(line for line in source if "spec_from_file_location" in line)
        spec, = ast.parse(line).body
        path = self.evaluate(spec.value.args[1])
        return Source(self.tree, path, self.visited).assignment(member)

    def evaluate(self, expression, local=None):
        """Resolve expressions as repository paths or literal values, with no eval or imports."""
        if local is None:
            local = {}
        match expression:
            case ast.Constant(value=value):
                assert type(value) in (str, int)
                return value
            case ast.Name(id="__file__"):
                return self.filename
            case ast.Name(id=name):
                return local[name] if name in local else self.assignment(name)
            case ast.BinOp(left=left, op=ast.Div(), right=right):
                return self.evaluate(left, local) / self.evaluate(right, local)
            case ast.Attribute(value=ast.Name(id=name), attr=member) if (self.study, name) in IMPORTS:
                return self.imported(name, member)
            case ast.Attribute(value=value, attr=attribute):
                assert attribute in ("name", "parent", "parents")
                return getattr(self.evaluate(value, local), attribute)
            case ast.Subscript(value=value, slice=index):
                return self.evaluate(value, local)[self.evaluate(index, local)]
            case ast.Tuple(elts=items) | ast.List(elts=items):
                return tuple(self.evaluate(item, local) for item in items)
            case ast.Starred(value=value):
                return self.evaluate(value, local)
            case ast.Dict(keys=keys, values=values):
                return {self.evaluate(key, local): self.evaluate(value, local)
                        for key, value in zip(keys, values, strict=True)}
            case ast.JoinedStr(values=values):
                return "".join(map(str, (self.evaluate(value, local) for value in values)))
            case ast.FormattedValue(value=value, conversion=-1, format_spec=None):
                return self.evaluate(value, local)
            case ast.GeneratorExp(elt=element, generators=[generator]):
                assert not generator.ifs and not generator.is_async
                return tuple(self.evaluate(element, local | {generator.target.id: item})
                             for item in self.evaluate(generator.iter, local))
            case ast.Call(func=ast.Name(id=name), args=[argument], keywords=[]) if name in ("Path", "str", "sorted"):
                converter = {"Path": PurePosixPath, "str": str, "sorted": sorted}[name]
                return converter(self.evaluate(argument, local))
            case ast.Call(func=ast.Attribute(value=value, attr=method), args=args, keywords=[]):
                receiver = self.evaluate(value, local)
                arguments = [self.evaluate(arg, local) for arg in args]
                if method == "resolve":
                    assert not arguments
                    return receiver
                if method == "glob":
                    pattern, = arguments
                    return tuple(path for path in paths_in(self.tree, receiver) if path.match(pattern))
                assert method in ("relative_to", "as_posix", "items"), method
                return getattr(receiver, method)(*arguments)
            case _:
                raise AssertionError(ast.dump(expression))

    def manifest(self, field):
        """Locate the returned digest map and reconstruct labels from its path selector."""
        source, = [
            (node, value) for node in ast.walk(self.module) if isinstance(node, ast.Dict)
            for key, value in zip(node.keys, node.values, strict=True)
            if isinstance(key, ast.Constant) and key.value == field
        ]
        node, value = source
        assert isinstance(node, ast.Dict)
        self.record(value)
        if isinstance(value, ast.Name):
            assert value.id == "PINS"
            pins = self.assignment(value.id)
            reader, = [node for node in ast.walk(self.module) if isinstance(node, ast.FunctionDef) and node.name == "read"]
            self.record(reader)
            assert '(HERE.parent / name / "evidence.json").read_bytes()' in self.text.splitlines()[reader.lineno]
            assert "assert sha256(data).hexdigest() == PINS[name]" in self.text.splitlines()[reader.lineno + 1]
            return {name: (self.filename.parent.parent / name / "evidence.json", expected)
                    for name, expected in pins.items()}
        assert isinstance(value, ast.DictComp)
        generator, = value.generators
        assert not generator.ifs and not generator.is_async
        if isinstance(generator.target, ast.Name):
            names = [generator.target.id]
        else:
            names = [item.id for item in generator.target.elts]
        checksum = ast.unparse(value.value)
        member = names[-1]
        form = {
            f"digest({member})",
            f"digest({member}.read_bytes())",
            f"sha256({member}.read_bytes()).hexdigest()",
        }
        assert checksum in form, checksum
        if checksum.startswith("digest("):
            helper, = [node for node in self.module.body if isinstance(node, ast.FunctionDef) and node.name == "digest"]
            self.record(helper)
            arg, = helper.args.args
            hashed = f"{arg.arg}.read_bytes()" if checksum == f"digest({member})" else arg.arg
            returns = [ast.unparse(node.value) for node in ast.walk(helper) if isinstance(node, ast.Return)]
            assert returns == [f"sha256({hashed}).hexdigest()"], returns

        selected = self.evaluate(generator.iter)
        # A starred path list is represented as a nested sequence by the static evaluator.
        if len(names) == 1:
            selected = [item for group in selected for item in ((group,) if isinstance(group, PurePosixPath) else group)]
        result = {}
        for row in selected:
            values = (row,) if len(names) == 1 else row
            local = dict(zip(names, values, strict=True))
            label = self.evaluate(value.key, local)
            path = local[member]
            assert isinstance(path, PurePosixPath) and label not in result
            result[label] = path, None
        return result


def record_cohorts(tree, rows):
    """Check complete producer maps and retain exact declaration trails for prior ambiguities."""
    producers = {}
    recorded = {}
    for receipt in sorted({row["receipt"] for row in rows}):
        receipt = PurePosixPath(receipt)
        filename, field = GROUPS[receipt.parent.name]
        visited = {}
        source = Source(tree, receipt.with_name(filename), visited)
        archived = json.loads(read(tree, receipt))[field]
        manifest = source.manifest(field)
        names = set(archived)
        assert names == manifest.keys(), (receipt, names ^ set(manifest))
        for label, (path, expected) in manifest.items():
            digest = sha256(read(tree, path)).hexdigest()
            assert digest == archived[label] and (expected is None or expected == digest)
            recorded[str(receipt), field, label] = str(path), digest
        producers[str(receipt)] = {
            "producer": str(source.filename), "producer_sha256": sha256(source.raw).hexdigest(),
            "field": field, "complete_map_fields": len(names),
            "declarations": [{"path": str(path), "line": start, "end": end, "source": text}
                             for (path, start, end), text in sorted(visited.items())],
        }
    results = []
    for row in rows:
        path, digest = recorded[row["receipt"], row["field"], row["label"]]
        assert digest == row["sha256"] and path in row["candidates"]
        alternatives = sorted(set(row["candidates"]) - {path})
        assert all(sha256(read(tree, item)).hexdigest() == digest for item in alternatives)
        results.append(row | {"verified_producer_path": path, "other_equal_content_paths": alternatives})
    return producers, results


def main():
    """Recheck selected receipt fields against the original tree and producer declarations."""
    prior = json.loads(PRIOR.read_bytes())
    unresolved = [row for row in prior["results"] if row["disposition"] == "content-candidates"]
    selected = [row for row in unresolved if PurePosixPath(row["receipt"]).parent.name in GROUPS]
    assert {PurePosixPath(row["receipt"]).parent.name for row in selected} == GROUPS.keys()
    producers, results = record_cohorts(prior["review_tree"], selected)
    counts = Counter(PurePosixPath(row["receipt"]).parts[1] for row in results)
    print(json.dumps({
        "archived_tree": prior["review_tree"], "previous_audit_sha256": sha256(PRIOR.read_bytes()).hexdigest(),
        "python": platform.python_version(), "git": subprocess.check_output(["git", "--version"], text=True).strip(),
        "previous_candidates": len(unresolved), "verified_paths": len(results),
        "remaining_candidates": len(unresolved) - len(results), "results_by_direction": dict(counts),
        "complete_maps": producers, "fields": results,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
