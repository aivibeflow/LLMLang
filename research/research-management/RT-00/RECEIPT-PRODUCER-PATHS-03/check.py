"""Bind the residual archived fields using explicit reviewed source and reproduction paths."""

import ast
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import platform
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "RECEIPT-PRODUCER-PATHS-02/evidence.json"
READER = HERE.parent / "RECEIPT-PRODUCER-PATHS-01/check.py"
SNAPSHOT_PRODUCER = "39706dd20ace54c2873c46531eb28201589e5705"


class Inspection:
    """Record exact archived excerpts selected for an input route."""

    def __init__(self, audit, tree):
        self.audit = audit
        self.tree = tree
        self.declarations = {}

    def source(self, path):
        """Reuse the bounded reader for simple path constants."""
        return self.audit["Source"](self.tree, path, self.declarations)

    def expect(self, path, *excerpts):
        """Require each reviewed statement to occur exactly once and record its lines."""
        raw = self.audit["read"](self.tree, path).decode()
        for excerpt in excerpts:
            assert raw.count(excerpt) == 1, (path, excerpt)
            start = raw.count("\n", 0, raw.index(excerpt)) + 1
            self.declarations[path, start, start + excerpt.count("\n")] = excerpt

    def historical(self, folder, receipt):
        """Follow the prototype read loop and its recorded historical Git baseline."""
        run = folder / "run.py"
        source = self.source(run)
        baseline = source.assignment("BASELINE")
        assert baseline == receipt["baseline"]
        if folder.name == "COMMIT-TREE-SEMANTIC-ROOT-01":
            self.expect(run,
                        'def git(work, *args, data=None):',
                        'return subprocess.check_output(["git", *args], cwd=work, env=env, input=data, timeout=30)',
                        'prototype = Path("research/PROTOTYPES/DEPENDENCY-GRAPH-01/src")',
                        'source = prototype / name\n        archived = git(ROOT, "show", f"{BASELINE}:{source}")\n'
                        '        assert archived == (ROOT / source).read_bytes(), name\n'
                        '        pins[name] = hashlib.sha256(archived).hexdigest()',
                        '"prototype_sha256": pins')
            root = PurePosixPath("research/PROTOTYPES/DEPENDENCY-GRAPH-01/src")
            statement = next(node for node in ast.walk(source.module) if isinstance(node, ast.For)
                             and isinstance(node.iter, ast.Tuple) and len(node.iter.elts) == 4
                             and all(isinstance(item, ast.Constant) and str(item.value).endswith(".py")
                                     for item in node.iter.elts))
            source.record(statement.iter)
            labels = source.evaluate(statement.iter)
        else:
            function, location = {
                "THREE-SEMANTICS-01": ("inputs", "source"),
                "SOURCE-OCCURRENCE-01": ("pinned_inputs", "local"),
                "SEMANTIC-IMPACT-AND-EVIDENCE-01": ("prototype_pins", "path"),
            }[folder.name]
            method, = [node for node in source.module.body if isinstance(node, ast.FunctionDef) and node.name == function]
            loop, = [node for node in method.body if isinstance(node, ast.For)]
            source.record(method)
            labels = source.evaluate(loop.iter)
            root = source.assignment("PROTOTYPE")
            if location == "path":
                root /= "src"
            assert all(name in ast.unparse(loop) for name in ("git", "show", "BASELINE", "read_bytes()"))
            output_name = "inputs" if location == "local" else "pins"
            output_field = "input_sha256" if location == "local" else "prototype_sha256"
            self.expect(run, f"{output_name} = {function}()", f'"{output_field}": {output_name}')
        return {label: (root / label, baseline) for label in labels}

    def literal_receipts(self, folder):
        """Follow a pin table whose loader reads exact adjacent evidence files."""
        check = folder / "check.py"
        source = self.source(check)
        pins = source.assignment("PINS")
        if folder.name == "PROVENANCE-BOUNDARY-01":
            self.expect(check, 'source = (ROOT / name / "evidence.json").read_bytes()',
                        'assert sha256(source).hexdigest() == PINS[name]', '"inputs": PINS')
            root = source.assignment("ROOT")
        else:
            self.expect(check, 'raw = (HERE.parent / name / "evidence.json").read_bytes()',
                        'assert sha256(raw).hexdigest() == PINS[name]', '"input_sha256": PINS')
            root = folder.parent
        return {label: (root / label / "evidence.json", self.tree) for label in pins}

    def paths(self, folder, receipt):
        """Identify inputs from reviewed code or an exact archived reproduction command."""
        study = folder.name
        run = folder / "run.py"
        if study in ("THREE-SEMANTICS-01", "SOURCE-OCCURRENCE-01", "SEMANTIC-IMPACT-AND-EVIDENCE-01",
                     "COMMIT-TREE-SEMANTIC-ROOT-01"):
            return self.historical(folder, receipt)
        if study in ("PROVENANCE-BOUNDARY-01", "REVIEW-PACKET-BOUNDARY-01"):
            return self.literal_receipts(folder)
        if study == "LLVM-DYNAMIC-ROUNDING-01":
            self.expect(run, '"host_c": sha256((HERE / "host.c").read_bytes()).hexdigest()')
            paths = {"host_c": folder / "host.c"}
        elif study == "BAML-SCALAR-REPLAY-01":
            self.expect(run, '"source_sha256": {name: file_hash(path) for name, path in (',
                        '("baml_source", HERE / "baml_src/main.baml")',
                        'return sha256(path.read_bytes()).hexdigest()')
            paths = {"baml_source": folder / "baml_src/main.baml"}
        elif study == "REQUIREMENT-APPROVAL-01":
            root = self.source(run).assignment("PROTOTYPE")
            self.expect(run, 'paths = [HERE / name for name in ("run.py", "review.py")]',
                        'paths.extend(PROTOTYPE / "src" / name for name in ("business_intent.py", "semantic_graph.py"))',
                        '"source_sha256": {path.name: sha256(path.read_bytes()).hexdigest() for path in paths}')
            paths = {name: root / "src" / name for name in ("business_intent.py", "semantic_graph.py")}
        elif study == "PUBLIC-SNAPSHOT-SCALE-01":
            prior = self.source(run).assignment("PRIOR")
            source = self.source(prior)
            prototype = source.assignment("PROTOTYPE")
            identity = source.assignment("IDENTITY")
            names = ("content_store.py", "package_provider.py", "package_index.py", "package_archive.py",
                     "test_content_store.py")
            self.expect(run, "API = runpy.run_path(str(PRIOR))",
                        'inputs = (Path(__file__), PRIOR, *(API["PROTOTYPE"] / name for name in (\n'
                        '        ' + ", ".join(json.dumps(name) for name in names) + '\n'
                        '    )), API["IDENTITY"] / "package_identity.py")',
                        '"input_sha256": {path.name: sha256(path.read_bytes()).hexdigest() for path in inputs}')
            paths = {name: prototype / name for name in names} | {
                "run.py": prior, "package_identity.py": identity / "package_identity.py",
            }
        elif study == "BOUNDARY-TESTS-01":
            test = folder / "test_boundaries.py"
            source = self.source(test)
            roundtrip = source.assignment("ROUNDTRIP")
            policy = source.assignment("POLICY")
            toolchain = self.source(roundtrip).assignment("TOOLCHAIN")
            self.expect(test, 'R = load("toolchain_boundary_roundtrip", ROUNDTRIP)',
                        'spec = importlib.util.spec_from_file_location(name, source)',
                        'for p in (Path(__file__), ROUNDTRIP, POLICY, R.TOOLCHAIN / "toolchain.py")')
            paths = {"run.py": roundtrip, "policy.py": policy, "toolchain.py": toolchain / "toolchain.py"}
        elif study == "STRICT-QFLIA-ADMISSION-01":
            source = self.source(run)
            prototype = source.assignment("PROTOTYPE")
            revision = source.assignment("BASELINE")
            report = folder.parent / "RT-07-STRICT-QFLIA-ADMISSION-2026-11-25.md"
            self.expect(report, f'git archive {revision} research | tar -x -C "$scratch"',
                        'prototype="$scratch/research/PROTOTYPES/DEPENDENCY-GRAPH-01"',
                        '--binding "$prototype/logos_binding"')
            self.expect(run, 'binding / "LLMLangLogosBinding.lean")',
                        'PROTOTYPE / "src/qf_lia_profile.py", PROTOTYPE / "src/qf_lia_ir.py",',
                        '"source_sha256": {path.name: sha256(path.read_bytes()).hexdigest()')
            return {key: (prototype / path, revision) for key, path in {
                "qf_lia_profile.py": "src/qf_lia_profile.py", "qf_lia_ir.py": "src/qf_lia_ir.py",
                "LLMLangLogosBinding.lean": "logos_binding/LLMLangLogosBinding.lean",
            }.items()}
        elif study == "NATIVE-MERGE-DRIVER-REPLAY-01":
            report = folder.parent / "RT-24-NATIVE-MERGE-DRIVER-REPLAY-2026-11-25.md"
            driver = folder.with_name("NATIVE-MERGE-DRIVER-01")
            revision = receipt["baseline"]
            self.expect(report, f"rev={revision}", f"driver={driver}",
                        'git archive "$rev" "$driver" "$prototype"',
                        '"$stage/$driver/run.py" --output', 'cmp "$stage/$driver/evidence.json"',
                        'python -B "$stage/$driver/chart.py"', f'[Driver source]({driver.name}/driver.py)')
            self.expect(driver / "run.py", 'DRIVER = Path(__file__).with_name("driver.py").resolve()')
            return {filename: (driver / filename, revision) for filename in ("run.py", "driver.py", "evidence.json", "chart.py")}
        else:
            raise ValueError(study)
        return {label: (path, self.tree) for label, path in paths.items()}


def main():
    """Verify each identified source against the original archive and the cited revision."""
    prior_raw = PREVIOUS.read_bytes()
    prior = json.loads(prior_raw)
    audit = runpy.run_path(str(READER))
    tree = prior["archived_tree"]
    rows = defaultdict(list)
    for row in prior["remaining_fields"]:
        rows[row["receipt"]].append(row)
    groups = {}
    results = []
    for receipt_path, cohort in sorted(rows.items()):
        path = PurePosixPath(receipt_path)
        receipt_raw = audit["read"](tree, path)
        receipt = json.loads(receipt_raw)
        producer_revision = SNAPSHOT_PRODUCER if path.parent.name == "PUBLIC-SNAPSHOT-SCALE-01" else tree
        assert audit["read"](producer_revision, path) == receipt_raw
        inspection = Inspection(audit, producer_revision)
        selected = inspection.paths(path.parent, receipt)
        if producer_revision != tree:
            live = Inspection(audit, tree)
            live.expect(path.with_name("run.py"),
                        '"input_sha256": {path.relative_to(ROOT).as_posix(): sha256(path.read_bytes()).hexdigest() for path in inputs}')
        assert set(selected) == {row["label"] for row in cohort}, (path, selected)
        for row in cohort:
            label = row["label"]
            selected_path, selected_revision = selected[label]
            source = audit["read"](selected_revision, selected_path)
            source_hash = sha256(source).hexdigest()
            assert receipt[row["field"]][label] == row["sha256"] == source_hash, (path, label)
            assert str(selected_path) in row["candidates"], (path, selected_path, row["candidates"])
            assert audit["read"](tree, selected_path) == source
            results.append(row | {"verified_producer_path": str(selected_path),
                                  "input_revision": selected_revision})
        groups[receipt_path] = {
            "receipt_sha256": sha256(receipt_raw).hexdigest(),
            "declaration_revision": producer_revision,
            "declarations": [{"path": str(path), "line": start, "end": end, "source": text}
                             for (path, start, end), text in sorted(inspection.declarations.items())],
        }
        if producer_revision != tree:
            groups[receipt_path]["subsequent_label_expression"] = [
                {"revision": tree, "path": str(path), "line": start, "source": text}
                for (path, start, _), text in live.declarations.items()
            ]
    assert len(results) == prior["remaining_candidates"]
    print(json.dumps({
        "archived_tree": tree, "previous_audit_sha256": sha256(prior_raw).hexdigest(),
        "python": platform.python_version(),
        "git": subprocess.check_output(["git", "--version"], text=True).strip(),
        "verified_paths": len(results), "remaining_candidates": len(prior["remaining_fields"]) - len(results),
        "receipts": groups, "fields": results,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
