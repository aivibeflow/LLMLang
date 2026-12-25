"""Exercise a local strict policy on actual query and proof inputs."""
import gzip
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from time import monotonic_ns as clock

from matrix import command, digest

CHECKER = '/workspace/carcara'
SOLVER = '/workspace/.llmlang-tools/cvc5/cvc5-Linux-x86_64-static/bin/cvc5'


def variants(q):
    pos = q['positive']
    proof, wire = pos['proof'], pos['query']
    exact = dict(status='unsat', subject=pos['obligation'], query=wire, proof=proof)
    for name, delta in {
        'exact': {}, 'absent': {'proof': ''},
        'corrupt': {'proof': proof.replace('resolution', 'wrong')},
        'half': {'proof': proof[:len(proof)//2]},
        'mismatch': {'query': q['negative']['query']},
        'assumption': {'query': wire.replace('>= arg_0 0', '>= arg_0 1', 1)},
        'stale': {'subject': q['negative']['obligation']},
        **{s: {'status': s} for s in ('unknown', 'timeout', 'crash')}
    }.items():
        yield name, exact | delta


def check(root, proof, query):
    (root / 'proof.alethe').write_text(proof)
    (root / 'query.smt2').write_text(query)
    return command([CHECKER, 'check', 'proof.alethe', 'query.smt2'], root)


def valid(reply):
    return reply['exit'] == 0 and reply['stdout'] == 'valid\n' and not reply['stderr']


def run(root):
    stock = json.loads(gzip.decompress(Path('stock.gz').read_bytes()))
    assert [digest(p) for p in (SOLVER, CHECKER)] == [stock['tools'][n] for n in ('cvc5', 'carcara')]
    q = stock['qualification']
    pos = q['positive']
    cases = {}
    for name, request in variants(q):
        eligible = (request['status'] == 'unsat' and request['subject'] == pos['obligation']
                    and bool(request['proof']))
        reply = check(root, request['proof'], request['query']) if eligible else None
        cases[name] = dict(request=request, reply=reply, admitted=eligible and valid(reply)
                           and request['query'] == pos['query'])
    base = dict(source=pos['obligation'], provider='tray', contract=pos['semantic_key'],
                profile='U8', VCG=stock['baseline'], checker=stock['tools']['carcara'], policy='strict')
    args = stock['pairs'][0]['positive']['cold']['children'][0]['args']
    edits = {}
    for field in ('exact', *base, 'poison'):
        scope = base | ({field: base[field] + '-edited'} if field in base else {})
        proof = pos['proof'] if field != 'poison' else pos['proof'][:-12]
        start = clock()
        replay = check(root, proof, pos['query']) if scope == base else None
        hit = bool(replay and valid(replay))
        lookup = clock()-start
        builds = []
        for _ in range(1 if hit else 2):
            (root / 'query.smt2').write_text(pos['query'])
            export = command([SOLVER, *args], root)
            payload = export['stdout'].removeprefix('unsat\n(\n').removesuffix(')\n')
            result = check(root, payload, pos['query'])
            builds.append(dict(export=export, proof=payload, check=result,
                               admitted=export['exit'] == 0 and export['stdout'].startswith('unsat\n')
                               and valid(result)))
        edits[field] = dict(scope=scope, cached_proof=proof, replay=replay, hit=hit,
                            lookup_ns=lookup, rebuilds=builds)
    return dict(evidence=cases, base=base, incremental=edits)


if __name__ == '__main__':
    os.sched_setaffinity(0, {min(os.sched_getaffinity(0))})
    with TemporaryDirectory() as tmp:
        Path('controls.json').write_text(json.dumps(run(Path(tmp)), indent=2) + '\n')
