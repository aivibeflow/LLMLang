"""Generate a universal interval check, serialize it and observe real tools."""
import ast
import csv
import gzip
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import tempfile
from time import monotonic_ns as clock

HERE = Path(__file__).resolve().parent
ROUTES = ('z3', 'boogie', 'why3')
WHY = HERE.parent / 'WHY3-BOOGIE-ADAPTER-01/why3-debian'


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def generate(row):
    return (int(row['lo']), int(row['hi']), ast.parse(row['predicate'], mode='eval').body)


def encode(vc, route):
    lo, hi, predicate = vc
    smt, why = route == 'z3', route == 'why3'

    def term(node):
        if isinstance(node, ast.Name) and node.id == 'x':
            return 'x'
        if isinstance(node, ast.Constant) and type(node.value) is int:
            return str(node.value)
        if isinstance(node, ast.IfExp):
            a, b, c = map(term, (node.test, node.body, node.orelse))
            return f'(ite {a} {b} {c})' if smt else f'(if {a} then {b} else {c})'
        if isinstance(node, ast.Compare):
            (op,), (right,), left = node.ops, node.comparators, node.left
        elif isinstance(node, ast.BoolOp):
            op, (left, right) = node.op, node.values
        else:
            left, op, right = node.left, node.op, node.right
        symbol = {ast.Gt: '>', ast.Lt: '<', ast.GtE: '>=', ast.LtE: '<=',
                  ast.Add: '+', ast.Sub: '-', ast.Eq: '=' if smt or why else '==',
                  ast.NotEq: 'distinct' if smt else '<>' if why else '!=',
                  ast.Or: 'or' if smt else '\\/' if why else '||'}[type(op)]
        a, b = term(left), term(right)
        return f'({symbol} {a} {b})' if smt else f'({a} {symbol} {b})'

    body = term(predicate)
    if smt:
        return (f'(declare-const x Int)\n(assert (<= {lo} x))\n(assert (<= x {hi}))\n'
                f'(assert (not {body}))\n(check-sat)\n')
    if why:
        return ('module Case\n use int.Int\n goal Claim: forall x:int. '
                f'{lo} <= x /\\ x <= {hi} -> {body}\nend\n')
    return f'procedure Main(x:int) requires {lo} <= x && x <= {hi};\n{{ assert {body}; }}\n'


def command(args, cwd):
    def expire(*_):
        raise TimeoutError

    signal.signal(signal.SIGALRM, expire)
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        start = clock()
        proc = subprocess.Popen(args, cwd=cwd, stdout=out, stderr=err, start_new_session=True)
        timeout = False
        signal.alarm(15)
        try:
            _, status, usage = os.wait4(proc.pid, 0)
        except TimeoutError:
            timeout = True
            os.killpg(proc.pid, signal.SIGKILL)
            _, status, usage = os.wait4(proc.pid, 0)
        finally:
            signal.alarm(0)
        elapsed = clock() - start
        proc.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        err.seek(0)
        return dict(command=list(map(str, args)), timeout=timeout, exit=proc.returncode,
                    stdout=out.read().decode(), stderr=err.read().decode(),
                    command_ns=elapsed, peak_kib=usage.ru_maxrss)


def cases():
    with (HERE / 'cases.tsv').open() as stream:
        yield from csv.DictReader(stream, delimiter='\t')


def run():
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    z3, boogie = map(shutil.which, ('z3', 'boogie'))
    paths = [z3, boogie, WHY, Path(os.environ['WHY3_BUNDLE']) / 'root/usr/bin/why3',
             os.environ['WHY3CONFIG'], shutil.which('dotnet')]
    data = dict(cpu=cpu, tools={str(p): digest(p) for p in paths}, cases=digest(HERE / 'cases.tsv'), rows=[])
    commands = {'z3': [z3, 'vc.smt2'],
                'boogie': [boogie, '/proc:Main', f'/proverOpt:PROVER_PATH={z3}', 'vc.bpl'],
                'why3': [WHY, 'prove', '-P', 'Z3,4.13.3,', '--json', 'vc.mlw']}
    with tempfile.TemporaryDirectory() as directory:
        for row in cases():
            for route, args in commands.items():
                for phase in ('cold', 'warm'):
                    start = clock()
                    vc = generate(row)
                    generated = clock()
                    wire = encode(vc, route)
                    encoded = clock()
                    (Path(directory) / args[-1]).write_text(wire)
                    result = command(args, directory)
                    result.update(total_ns=clock()-start, generation_ns=generated-start,
                                  encoding_ns=encoded-generated, wire=wire, subject=row['name'],
                                  phase=phase, route=route, size=len(wire.encode()))
                    data['rows'].append(result)
            Path('matrix.gz').write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))


if __name__ == '__main__':
    run()
