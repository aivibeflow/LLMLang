"""Read raw MCP records and independently identify the owner of each target."""
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import struct
import sys
import tarfile

HERE = Path(__file__).resolve().parent


def package(path, prefix=None):
    names = ['package', 'manifest', 'functions', 'interfaces', 'bindings', 'exports', 'contracts']
    if prefix is None:
        return {name: json.loads((path/(name+'.json')).read_bytes()) for name in names}
    with tarfile.open(path) as a:
        return {name: json.load(a.extractfile(prefix+'/'+name+'.json')) for name in names}


def exported(p):
    interface, = p['interfaces']
    binding, = p['bindings']
    exported_row, = p['exports']
    assert binding['interfaceHash'] == interface['interfaceHash'] == exported_row['interfaceHash']
    fn, = [r for r in p['functions'] if r['implHash'] == binding['implHash']]
    assert fn['providedContractHash'] == interface['publicContractHash']
    return fn


def edge(caller, target):
    return [dict(caller_impl_hash=caller, callee_impl_hash=target['implHash'],
                 required_contract_hash=target['providedContractHash'])]


def observe(folder, name, registered):
    data = (folder/(name+'.bin')).read_bytes()
    quote = name == 'checkout'
    values = range(2001 if quote else 40001) if registered else [0, 606, 999, 1506, 2000]
    count = 0
    for u, q, member in product(values, range(1, 21) if quote else [1], (False, True)):
        gross = u*q
        ordinary = 100 if gross >= 1000 else 0
        benefit = max(ordinary, min(250, gross//12) if member else 0)
        expected = gross-benefit if quote else benefit
        actual, = struct.unpack_from('<q', data, 8*count)
        assert actual == expected, (name, u, q, member, actual, expected)
        count += 1
    assert len(data) == 8*count
    return dict(count=count, sha256=sha256(data).hexdigest())


def assess(folder, base, provider, registered):
    rows = iter(map(json.loads, (folder/'events.jsonl').read_text().splitlines()))

    def take(tool, failure=False):
        row = next(rows)
        assert row['tool'] == tool and row['elapsed_ns'] > 0
        reply = row['reply']
        assert bool(reply.get('isError')) == failure
        if tool == 'resources/read':
            return row['args'], json.loads(reply['contents'][0]['text'])
        return row['args'], (json.loads(reply['content'][0]['text']) if failure else reply['structuredContent'])

    def verify(w, calls, expected):
        args, reply = take('verify_workspace')
        assert args == dict(workspace_id=w['workspace_id'], expected_revision=w['revision'])
        report = reply['report']['report']
        assert report['status'] == expected and report['calls'] == calls, report['status']

    def load(p, calls):
        _, pub = take('import_package')
        assert pub['snapshot_id'] == p['package']['snapshot_id']
        args, w = take('open_workspace')
        assert args == {'snapshot_id': pub['snapshot_id']} and w['revision'] == 0
        assert w['base_snapshot'] == pub['snapshot_id']
        assert w['manifest']['dependencies'] == p['manifest']['dependencies']
        verify(w, calls, 'VERIFIED')
        return w

    external = exported(provider)
    old = exported(base)
    helper, = [r for r in base['functions'] if r != old]
    load(provider, [])
    w = load(base, edge(old['implHash'], helper))
    mode = folder.name.removeprefix('dev-')
    version = provider['package']['selection']['version']
    if mode == 'shadow':
        args, edited = take('apply_change_set')
        assert args['workspace_id'] == w['workspace_id'] and args['expected_revision'] == 0
        w = edited
    hashes = {}
    for _ in range(5):
        args, obj = take('resources/read')
        hashes[args['uri'].split('/')[-1]] = obj['content_hash']
    stale, refusal = take('apply_change_set', True)
    assert refusal['code'] == 'Conflict' and 'removed object hash' in refusal['message']
    args, edited = take('apply_change_set')
    assert args['workspace_id'] == w['workspace_id'] == edited['workspace_id']
    assert args['expected_revision'] == w['revision'] == edited['revision']-1
    assert edited['manifest']['dependencies'] == {'pricing': version}
    assert edited['base_snapshot'] == base['package']['snapshot_id']
    removes = {op['identity']: op['expected_hash'] for op in args['operations'] if op['op']=='remove_object'}
    assert removes == hashes and set(hashes) == {
        old['implHash'], helper['implHash'], old['providedContractHash'],
        helper['providedContractHash'], base['interfaces'][0]['interfaceHash']}
    assert stale.pop('idempotency_key') == 'stale' and args.pop('idempotency_key') == 'migrate'
    removed, = [op for op in stale['operations'] if op.get('identity') == helper['implHash']]
    assert removed['expected_hash'] == '0'*64
    removed['expected_hash'] = hashes[helper['implHash']]
    assert args == stale
    caller = edited['identities']['function']
    if mode == 'wrong':
        fn, = [op for op in args['operations'] if op['op']=='put_function']
        assert ', unit, member)' in fn['canonical_body']
        verify(edited, edge(caller, external), 'REJECTED')
        request, refused = take('commit_workspace', True)
        assert request == dict(workspace_id=edited['workspace_id'], expected_revision=edited['revision'])
        assert refused['code'] == 'VerificationFailed' and 'REJECTED' in refused['message']
        assert not (folder/'result').exists() and next(rows, None) is None
        return dict(verdict='REJECTED', published=False)
    result = package(folder/'result')
    quote = exported(result)
    assert result['package']['name'] == 'checkout' and result['package']['selection']['version'] == '2'
    assert result['manifest']['dependencies'] == {'pricing': version}
    assert quote['implHash'] == caller
    assert quote['providedContractHash'] == 'd8119c06273cb338588f5bbd46e3b76ace7a4e07fe115178c47121550889d5f8'
    local = {r['implHash']:r for r in result['functions']}
    assert not ({old['implHash'], helper['implHash']} & local.keys())
    assert not ({old['providedContractHash'], helper['providedContractHash']} &
                {r['contractHash'] for r in result['contracts']})
    target_hash, required = re.findall(r'call\("([a-f0-9]{64})", "([a-f0-9]{64})", gross, member\)', quote['canonicalBody'])[0]
    shared = target_hash == external['implHash'] and set(local) == {caller}
    assert shared == (mode == 'shared')
    if not shared:
        assert set(local) == {caller, target_hash} and target_hash != external['implHash']
    target = external if shared else local[target_hash]
    assert required == external['providedContractHash'] == target['providedContractHash']
    calls = edge(caller, target)
    verify(edited, calls, 'VERIFIED')
    request, commit = take('commit_workspace')
    assert request == dict(workspace_id=edited['workspace_id'], expected_revision=edited['revision'])
    assert commit['snapshot_id'] == result['package']['snapshot_id']
    _, missing = take('import_package', True)
    assert missing == dict(code='MissingDependency', message='unavailable pricing at '+version)
    streams = {}
    for p, proof in [(provider, []), (result, calls)]:
        load(p, proof)
        name = p['package']['name']
        args, build = take('build_package')
        snapshot = p['package']['snapshot_id']
        assert args == dict(snapshot_id=snapshot, target='linux-x86_64', artifact_kind='c_shared', optimize=False)
        receipt = json.loads((folder/(name+'.json')).read_bytes())
        assert snapshot == receipt['snapshot'] == build['snapshot_id']
        assert re.fullmatch('[0-9a-f]{64}', receipt['sha256'])
        assert build['exports'] == {p['interfaces'][0]['name']: receipt['entry']}
        streams[name] = observe(folder, name, registered)
    assert next(rows, None) is None
    return dict(shared=shared, target=target_hash, streams=streams)


def main(out, registered):
    assert json.loads((out/'run.json').read_bytes()) == dict(registered=registered,
        inputs=sha256((HERE/'inputs.sha256').read_bytes()).hexdigest(),
        server='ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df')
    for line in (HERE/'inputs.sha256').read_text().splitlines():
        digest, name = line.split('  ')
        assert sha256((HERE/name).read_bytes()).hexdigest() == digest
    if registered:
        base = package(HERE/'checkout.tar.gz', 't05-starter-spg')
        provider = package(HERE.parent/'T06-DURABLE-HANDOFF-01/starter.tar.gz', 'starter/base/pricing')
    else:
        base, provider = package(out/'dev-base'), package(out/'dev-pricing')
    prefix = '' if registered else 'dev-'
    results = {name: assess(out/(prefix+name), base, provider, registered)
               for name in ('wrong', 'shadow', 'shared')}
    assert results['shadow']['streams'] == results['shared']['streams']
    print(json.dumps(results, indent=2))


if __name__ == '__main__':
    if not __debug__ or len(sys.argv) != 3 or sys.argv[1] not in ('dev', 'registered'):
        raise SystemExit('use dev|registered OUT')
    main(Path(sys.argv[2]), sys.argv[1] == 'registered')
