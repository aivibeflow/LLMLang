"""Capture unmodified MCP verification and candidate publication across dispatch families."""
import gzip
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(ROOT / "draft/build/server" / d) for d in ("tests", ".")]


def load(study, name):
    spec = importlib.util.spec_from_file_location(study, HERE.parent / study / name)
    obj = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(obj)
    return obj


legacy = load("BACKEND-INTEGER-REUSE-01", "capture.py")
record = load("RECORD-CLAIM-REUSE-01", "check.py")
import mcp_e2e as m
import byte_prefix_target as byte
import errno_provenance_target as ptr
import floating_call_summaries_target as fp
import host_threads_target as atomic
import region_static_proof_target as region
import state_mutation_target as state
import state_observation_target as observe
import state_composition_target as compose

FIX = json.loads((HERE / "fixtures.json").read_text())
CASES = dict(portable=["literal", "conditional"], layout=["wide", "portable"], call=["missing", "equiv", "binding", "weak"], record=["B", "wrong"], floating=["invalid"],
             sequence=["value"], pointer=["offset"], mutation=["clear"], observation=["order"],
             composition=["lt"], region=["credit"], concurrency=["relaxed"], stdlib=[])


class Stop(Exception):
    pass


class Trace(legacy.Log):
    def call(self, name, request, *, succeeds=True):
        if name == "verify_workspace" and getattr(self, "intercept", False):
            self.selected = request
            raise Stop
        if name == "apply_change_set":
            if request["idempotency_key"] == "compose-structure":
                request["operations"].extend(export("anchor", "plain", []))
            for op in request["operations"]:
                if self.edit == "clear" and op.get("id") == "clear":
                    op["canonical_body"] = FIX["mutation"]["canonicalBody"]
                if self.edit == "order" and op.get("id") == "advance":
                    op["canonical_body"] = op["canonical_body"].replace("self.upper = 1i64;", "self.upper = 2i64;")
                if self.edit == "lt" and op.get("id") == "outer_rules":
                    op["rules"][0]["predicate"]["operator"] = "lt"
        result = super().call(name, request)
        if name == "commit_workspace" and result.get("package_path"):
            self.entries[-1]["package"] = {
                p.name: json.loads(p.read_bytes()) for p in Path(result["package_path"]).glob("*.json")}
        return result


def export(name, body, rules):
    contract = m.local(name + "_provided")
    return [{"op": "put_contract", "id": name + "_provided", "rules": rules},
            {"op": "put_function", "signature": "() -> I32", "id": name,
             "canonical_body": FIX[body]["canonicalBody"], "provided_contract": contract},
            *legacy.publish_as(name, contract=contract)]


def portable(log, edit, dep):
    name = "portable_integer_providers"
    version = {"op": "set_version", "version": "1", "expected_version": None}
    def ensures(rule):
        return [{"kind": "ensures", "predicate": rule}]
    if not dep:
        work = log.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        interface, binding = legacy.publish_as("weak", contract=m.local("public"))
        entries = [version, *export("weak", "weak", ensures("result == 37"))[:2],
                   *export("bounded", "bounded", ensures("result == 81"))[:2],
                   {"op": "put_contract", "id": "public", "rules": ensures("result >= 0")},
                   interface | {"name": "variant"}, binding,
                   binding | {"implementation": m.local("bounded"), "arch": "aarch64", "os": "macos"}]
        dep.update(log.call("commit_workspace", m.scope(log.apply(work, "providers", entries))))
    work = log.call("create_package", {"name": "portable_variant", "language_version": "2.5.8.1.1"})
    return log.apply(work, "consumer", [
        version, {"op": "pin_dependency", "name": name, "version": dep["version"], "expected_version": None},
        *export("probe", "conditional" if edit == "conditional" else "variant",
                ensures("result == 37" if edit == "literal" else "result >= 0"))])


def author(log, family, edit, dep):
    log.edit = edit
    if family == "portable":
        candidate = portable(log, edit, dep)
    elif family in ("call", "layout"):
        arm = legacy.PLAN["arms"][family + "_" + edit]
        candidate = legacy.author(log, edit, arm)
    elif family == "record":
        candidate = record.author(log, "A" if edit == "base" else edit, "1")
    elif family == "floating":
        candidate = fp.author(log, "float_summary", edit != "base")[1]
    elif family == "sequence":
        body = byte.BODY if edit == "base" else byte.BODY.replace("= byte;", "= 7u8;")
        return byte.author(log, "byte_storage", "1", byte.APPEND_BYTE_SIGNATURE, body,
                           [{"kind": "ensures", "predicate": "append_initialized_byte(dst, prefix, byte)"}])
    elif family == "pointer":
        candidate = ptr.publish_candidate(log, "1", ptr.SELECT if edit == "base" else FIX["pointer"]["canonicalBody"])
    elif family in ("mutation", "observation", "composition"):
        log.intercept = True
        try:
            dict(mutation=state.author, observation=observe.author, composition=compose.check_state_composition)[family](log)
        except Stop:
            return log.selected
        finally:
            log.intercept = False
    elif family == "region":
        candidate = region.author(log, "good", credit=7 if edit == "base" else 6)[0]
    elif family == "concurrency":
        if not dep:
            dep.update(atomic.publish(log.call, host_threads=True))
        body = atomic.PUBLICATION_BODY
        if edit != "base":
            body = body.replace("Acquire", "Relaxed").replace("Release", "Relaxed")
        candidate = atomic.author_atomic_probe(log, dep, atomic.PUBLICATION_NAME, body)
    elif family == "stdlib":
        for name in ("builtin", "darwin_io", "syscalls", "stdlib"):
            log.call("import_package", {"path": str(ROOT / "draft/packages" / name)})
        manifest = json.loads((ROOT / "draft/packages/stdlib/package.json").read_bytes())
        candidate = log.call("open_workspace", {"snapshot_id": manifest["snapshot_id"]})
        candidate = log.apply(candidate, "version", [{"op": "set_version", "version": "route-study",
                                                       "expected_version": candidate["version"]}])
    return m.scope(candidate)


def receipts(path):
    def read(p):
        try:
            return json.loads(p.read_bytes())
        except (ValueError, UnicodeError):
            return {"rawHex": p.read_bytes().hex()}
    return {str(p.relative_to(path)): read(p)
            for folder in ("proof-cache", "portable-caller-cache")
            for p in (path / folder).rglob("*") if p.is_file()}


def phase(exe, path, streams, solver, family, edit, out, dep, scope=None, prime=False):
    with patch.dict(os.environ, {"Z3": str(solver)}):
        try:
            with m.server(exe, path, state_store="json", timeout=90) as client:
                log = Trace(client, streams)
                if dep.pop("restore", False):
                    snapshot = log.call("import_package", {"path": dep["package_path"]})
                    assert snapshot["snapshot_id"] == dep["snapshot_id"]
                out["events"] = log.entries
                scope = scope or author(log, family, edit, dep)
                log.call("inspect_spg", {"workspace_id": scope["workspace_id"]})
                out["before"] = receipts(path)
                log.call("verify_workspace", scope)
                out["after"] = receipts(path)
                if not prime:
                    log.call("verify_workspace", scope)
                    log.call("inspect_spg", {"workspace_id": scope["workspace_id"]})
                    log.call("commit_workspace", scope)
                    out["final"] = receipts(path)
                return scope
        finally:
            m.stop_suite_daemon(path)


def capture(exe, boogie, a, c, destination, registration):
    paths = dict(z3_a=a, z3_c=c, boogie=boogie, boogie_driver=next((boogie.parent / ".store").rglob("BoogieDriver.dll")))
    assert all(legacy.digest(p) == legacy.PLAN["tools"][k] for k, p in paths.items())
    data = dict(registration=registration, seed=os.environ["PYTHONHASHSEED"],
                tools={k: legacy.digest(p) for k, p in dict(paths, server=exe).items()}, cases={})
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        root = Path(tmp)
        proxy, solvers, streams = legacy.setup_observers(root, boogie, dict(A=a, C=c))
        data["wrappers"] = {k: v.read_text() for k, v in dict(solvers, boogie=proxy).items()}
        os.environ.update(BOOGIE=str(proxy), LC_ALL="C")
        for family, edits in CASES.items():
            if family not in ("portable", "concurrency"):
                continue
            for edit in ["base", "switch", *edits]:
                label = family + "-" + edit
                print(label, flush=True)
                track = data["cases"][label] = {}
                dep = {}
                solver = solvers["C" if edit == "switch" else "A"]
                try:
                    os.environ["BOOGIE"] = str(proxy)
                    path = root / label
                    selected = phase(exe, path, streams, solvers["A"], family, "base",
                                     track.setdefault("prime", {}), dep, prime=True)
                    if edit == "missing":
                        os.environ["BOOGIE"] = str(root / "missing-boogie")
                    current = selected if edit in ("base", "switch", "missing") else None
                    phase(exe, path, streams, solver, family, edit, track.setdefault("warm", {}), dep, current)
                    phase(exe, root / ("fresh-" + label), streams, solver, family, "base" if current else edit,
                          track.setdefault("fresh", {}), dict(dep, restore=True))
                except Exception as error:
                    track["error"] = repr(error)
                    print(str(error)[:200], flush=True)
                finally:
                    with gzip.open(destination, "wt", compresslevel=3) as output:
                        json.dump(data, output, sort_keys=True)


if __name__ == "__main__":
    capture(*(Path(p).resolve() for p in sys.argv[1:6]), sys.argv[6])
