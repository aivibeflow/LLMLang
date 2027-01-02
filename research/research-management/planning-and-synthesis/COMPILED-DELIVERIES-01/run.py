"""Compile the closed typed input and publish complete delivery packets."""
import ast
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
from queue import SimpleQueue
import runpy
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

if not __debug__:
    raise RuntimeError("checks required")
HERE = Path(__file__).resolve().parent
BASE = HERE.parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
REG = "9c3fad80e73b862dad4097a5c665af336d47b1d8"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def verify():
    for name in P["pins"]:
        assert git("show", P["baseline"] + ":" + name) == (ROOT / name).read_bytes()
    name = str((HERE / "protocol.json").relative_to(ROOT))
    assert git("show", REG + ":" + name) == (ROOT / name).read_bytes()


verify()
old = runpy.run_path(str(BASE / "END-TO-END-FIXED-ORDER-PUBLICATION-01/run.py"))
load = old["module"]
common = load("common", BASE / "FIXED-ORDER-PARSED-COST-01/measure.py")
two = load("two", BASE / "TWO-ORDER-ACTOR-PUBLICATION-01/check.py")
sys.path.insert(0, str(common.PARSED))
resource = load("resource_fixture", common.PARSED / "run.py")
gate = load("gate", common.GATE)
from parser import location


class Lower(ast.NodeTransformer):
    """Emit post-operand call events and branch results in source order."""
    def __init__(self, handler):
        self.handler = handler

    def visit_Call(self, node):
        call = ast.Call(ast.Name("invoke", ast.Load()),
                        [ast.Constant(location(node)), ast.Constant(node.func.id),
                         *map(self.visit, node.args)], [])
        return ast.YieldFrom(call) if self.handler else call

    def visit_If(self, node):
        self.generic_visit(node)
        node.test = ast.Call(ast.Name("branch", ast.Load()),
                             [ast.Constant(location(node)), node.test], [])
        return node


def build(route):
    program, _ = resource.read((common.PARSED / "workload.py").read_text())
    tree = Lower(route == "C4").visit(ast.Module(list(program.values()), []))
    program["cleanup"].body.insert(0, ast.parse("journal.append(('cleanup', hops))").body[0])
    env = dict.fromkeys(("Role", "Int", "Bool", "Settlement", "Outcome"))
    exec(compile(ast.fix_missing_locations(tree), "workload.py", "exec"), env)
    return env


def delivery(env, route, case, depths, commands):
    state = (resource.Pure if route == "C1" else resource.Owner)(case)
    journal, settled = [], []

    def branch(at, flag):
        journal.append(("branch", at, flag))
        return flag

    def direct(at, name, *args):
        journal.append(("call", at, name))
        if name in resource.PRIMITIVES:
            return state.dispatch(name, args)
        return env[name](*args)

    def suspend(at, name, *args):
        journal.append(("call", at, name))
        if name in resource.PRIMITIVES:
            return (yield name, args)
        return (yield from env[name](*args))

    def handle(gen):
        value = None
        while True:
            try:
                name, args = gen.send(value)
            except StopIteration as done:
                return done.value
            value = state.dispatch(name, args)

    env.update(branch=branch, journal=journal, invoke=suspend if route == "C4" else direct)
    for role in commands:
        result = (env["cancel"](case.target) if role == "x" else
                  env["request"](role, depths["ab".index(role)]))
        if route == "C4":
            result = handle(result)
        if role != "x":
            settled.append(asdict(result))
    return [*resource.REF["encode_result"](state.observation()), journal, settled]


def packet(env, route, item, source):
    key, case, depths, _ = item
    views = {}
    for order in P["orders"]:
        if route == "C3":
            queue = SimpleQueue()
            with ThreadPoolExecutor(1) as pool:
                job = pool.submit(delivery, env, route, case, depths, iter(queue.get, None))
                for token in order:
                    queue.put(token)
                queue.put(None)
                views[order] = job.result()
        else:
            views[order] = delivery(env, route, case, depths, order)
    return gate.envelope(route, key, views, source, gate.PROVIDER)


def reference():
    prog, static, items, _, source, corpus, _ = common.prepare(resource, gate)
    assert ["".join(o) for o in corpus["orders"]] == P["orders"]
    archive = {(i[0], o): d for i, record in zip(items, corpus["records"], strict=True)
               for o, d in zip(P["orders"], record["ordered_trace_digests"], strict=True)}
    expected = {}
    for item in items:
        views = {o: two.checked_view(resource, prog, static, item, o, "linear_owner", archive)
                 for o in P["orders"]}
        expected[item[0]] = json.loads(gate.encode(views))
    return items, source, expected


def sweep(folder, route, cohort, source, expected, control=False):
    packets = [old["expected_envelope"](route, i[0], expected[i[0]], source, gate.PROVIDER)
               for i in cohort]
    with old["store"](gate, folder) as (repo, path, db):
        history, statuses = [], []
        start = perf_counter_ns()
        env = build(route)
        for item, oracle in zip(cohort, packets, strict=True):
            actual = packet(env, route, item, source)
            if control:
                wrong = json.loads(gate.encode(actual))
                lease = wrong["schedules"]["abx"][-1][0]
                lease["disposition"] = "released" if lease["disposition"] == "returned" else "returned"
                short = json.loads(gate.encode(actual))
                del short["schedules"]["axb"]
                for bad in (wrong, short):
                    statuses.append(gate.publish(db, repo, item[0], oracle, gate.archive(repo, bad), 1, None))
            tree = gate.archive(repo, actual)
            statuses.append(gate.publish(db, repo, item[0], oracle, tree, 1, None))
            history.append((item[0], tree, 1))
        end = perf_counter_ns()
        assert statuses == (["trace", "schedule-coverage"] if control else []) + ["published"] * len(cohort)
        rows, _ = old["check_inventory"](gate, repo, path, packets, history)
        return dict(route=route, rows=rows, statuses=statuses, start=start, end=end)


def main(seed):
    assert seed in P["seeds"]
    assert subprocess.check_output(["findmnt", "-no", "FSTYPE", "-T", "/dev/shm"]).strip() == b"tmpfs"
    items, source, expected = reference()
    chosen = [i for _, i in two.select_stratified(items)]
    data = dict(seed=seed, registration=REG, source=source, provider=gate.PROVIDER,
                runner=sha256(Path(__file__).read_bytes()).hexdigest(),
                tools=[platform.python_version(), platform.platform(), sqlite3.sqlite_version,
                       git("--version").decode().strip()], semantics={}, controls=[], runs=[])
    with TemporaryDirectory(dir="/dev/shm") as temp:
        for route in P["implementations"]:
            env = build(route)
            hashes = []
            for item in items:
                wire = gate.encode(packet(env, route, item, source))
                assert wire == gate.encode(old["expected_envelope"](
                    route, item[0], expected[item[0]], source, gate.PROVIDER))
                hashes.append(sha256(wire).hexdigest())
            data["semantics"][route] = hashes
            data["controls"].append(sweep(Path(temp)/route, route, chosen[:1], source, expected, True))
        direction = 1 if seed == 37 else -1
        for block in P["blocks"][::direction]:
            for target in "ab"[::direction]:
                cohort = [i for i in chosen if i[1].target == target]
                for route in block:
                    row = sweep(Path(temp)/str(len(data["runs"])), route, cohort, source, expected)
                    data["runs"].append(dict(target=target, **row))
    print(json.dumps(data, separators=(",", ":")))


if __name__ == "__main__":
    main(int(os.environ["PYTHONHASHSEED"]))
