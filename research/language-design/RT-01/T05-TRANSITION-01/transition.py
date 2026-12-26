"""Migrate an imported T03 checkout to an external rebate via the public MCP tools."""
import ctypes
from hashlib import sha256
import json
from pathlib import Path
import shutil
import struct
import sys
import tarfile
from tempfile import TemporaryDirectory
from time import monotonic_ns

from author import author, replay, source
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent/'T06-DURABLE-HANDOFF-01/starter.tar.gz'


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def table(folder, name):
    return json.loads((folder/(name+'.json')).read_bytes())


class Trace:
    def __init__(self, session, folder):
        self.session = session
        self.folder = folder

    def request(self, name, args, error=False):
        start = monotonic_ns()
        resource = name == 'resources/read'
        reply = (self.session.request(name, **args) if resource else
                 self.session.client.call_tool(name, args))
        with (self.folder/'events.jsonl').open('a') as log:
            print(json.dumps(dict(tool=name, args=args, reply=reply,
                                  elapsed_ns=monotonic_ns()-start)), file=log)
        if resource:
            return json.loads(reply['contents'][0]['text'])
        assert bool(reply.get('isError')) == error, (name, str(reply)[:500])
        if error:
            return json.loads(reply['content'][0]['text'])
        return reply['structuredContent']

    def edit(self, w, key, ops, error=False):
        return self.request('apply_change_set', apply_request(w['workspace_id'], w['revision'], key, ops), error)

    def verify(self, w):
        return self.request('verify_workspace', scope(w))['report']['report']


def migrate(c, base, pricing, mode):
    chosen = c.request('import_package', {'path': str(pricing)})
    pub = c.request('open_workspace', {'snapshot_id': chosen['snapshot_id']})
    assert c.verify(pub)['status'] == 'VERIFIED'
    loaded = c.request('import_package', {'path': str(base)})
    w = c.request('open_workspace', {'snapshot_id': loaded['snapshot_id']})
    assert c.verify(w)['status'] == 'VERIFIED'
    quote, helper = sorted(table(base, 'functions'), key=lambda r: 'call(' not in r['canonicalBody'])
    interface, = table(base, 'interfaces')
    provider, = table(pricing, 'functions')
    target = dict(function=provider['implHash'], contract=provider['providedContractHash'])
    ops = [replay['edition']('2', '1'), replay['select'](chosen['version'])]
    if mode.endswith('shadow'):
        ops += [dict(op='put_contract', id='clone_goal', rules=[
            dict(kind='requires', predicate=replay['REBATE_DOMAIN']),
            *[dict(kind='ensures', predicate=p) for p in replay['EXACT']]]),
            dict(op='put_function', id='clone', signature=replay['REBATE_SIGNATURE'],
                 canonical_body=source(mode), provided_contract=local('clone_goal'))]
        w = c.edit(w, 'duplicate', ops)
        target = dict(function=w['identities']['clone'], contract=w['identities']['clone_goal'])
        ops = []
    name, signature, pre, _ = replay['CONSUMERS']['checkout']
    body = source('wrong' if mode.endswith('wrong') else 'shared')
    body = replay['pinned_body'](body, target)
    goal, fn, iface, bind, export = replay['declaration'](
        'checkout', name, signature, body, pre, replay['caller_post']('checkout'))
    removals = []
    for kind, identity in [('functions', quote['implHash']), ('functions', helper['implHash']),
                           ('interfaces', interface['interfaceHash']),
                           ('contracts', quote['providedContractHash']),
                           ('contracts', helper['providedContractHash'])]:
        uri = f'llmlang://workspace/{w["workspace_id"]}/object/{kind}/{identity}'
        current = c.request('resources/read', {'uri': uri})
        removals.append(dict(op='remove_object', table=kind, identity=identity,
                             expected_hash=current['content_hash']))
    fn.update(previous=quote['implHash'], expected_hash=removals[0]['expected_hash'])
    bind.update(expected_implementation=quote['implHash'])
    ops += [dict(op='remove_export', interface=interface['interfaceHash']),
            goal, fn, iface, bind, export, *removals]
    stale = [dict(op, expected_hash='0'*64) if op is removals[1] else op for op in ops]
    refusal = c.edit(w, 'stale', stale, True)
    print(mode, refusal, flush=True)
    revised = c.edit(w, 'migrate', ops)
    report = c.verify(revised)
    print(mode, report['status'], flush=True)
    if report['status'] != 'VERIFIED':
        c.request('commit_workspace', scope(revised), True)
        return
    result = c.request('commit_workspace', scope(revised))
    shutil.copytree(result['package_path'], c.folder/'result')


def clean(c, pricing, registered):
    out = c.folder
    checkout = out/'result'
    c.request('import_package', {'path': str(checkout)}, True)
    for name, path, symbol in [('pricing', pricing, 'rebate'), ('checkout', checkout, 'quote')]:
        pub = c.request('import_package', {'path': str(path)})
        w = c.request('open_workspace', {'snapshot_id': pub['snapshot_id']})
        assert c.verify(w)['status'] == 'VERIFIED'
        build = c.request('build_package', dict(snapshot_id=pub['snapshot_id'],
                          target='linux-x86_64', artifact_kind='c_shared', optimize=False))
        source = Path(build['artifact'])
        with TemporaryDirectory() as unique:
            image = Path(unique)/(name+'.so')
            shutil.copyfile(source, image)
            before = digest(image)
            assert before == digest(source)
            entry = 'llmlang_c_'+name+'_'+symbol
            (out/(name+'.json')).write_text(json.dumps(
                dict(snapshot=pub['snapshot_id'], entry=entry, sha256=before))+'\n')
            fn = getattr(ctypes.CDLL(str(image)), entry)
            quote = name == 'checkout'
            fn.restype = ctypes.c_int64
            fn.argtypes = [ctypes.c_int64]*(2 if quote else 1) + [ctypes.c_bool]
            units = range(2001 if quote else 40001) if registered else [0, 606, 999, 1506, 2000]
            with (out/(name+'.bin')).open('wb') as stream:
                for u in units:
                    for q in (range(1, 21) if quote else [1]):
                        for member in [False, True]:
                            value = fn(u, q, member) if quote else fn(u, member)
                            stream.write(struct.pack('<q', value))
            assert before == digest(image)


def execute(binary, out, registered):
    assert digest(binary) == 'ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df'
    for line in (HERE/'inputs.sha256').read_text().splitlines():
        expected, path = line.split('  ')
        assert digest(HERE/path) == expected, path
    out.mkdir()
    (out/'run.json').write_text(json.dumps(dict(registered=registered, server=digest(binary),
                                               inputs=digest(HERE/'inputs.sha256')))+'\n')
    with TemporaryDirectory() as folder:
        scratch = Path(folder)
        if registered:
            with tarfile.open(HERE/'checkout.tar.gz') as archive:
                archive.extractall(scratch, filter='data')
            with tarfile.open(PRIOR) as archive:
                archive.extractall(scratch, members=[m for m in archive
                                   if m.name.startswith('starter/base/pricing/')], filter='data')
            base, pricing = scratch/'t05-starter-spg', scratch/'starter/base/pricing'
        else:
            base, pricing = out/'dev-base', out/'dev-pricing'
            with server(binary, scratch/'author', timeout=160) as session:
                shutil.copytree(author(session, '733')['package_path'], base)
                pub, _ = replay['provider'](session, 'equivalent')
                shutil.copytree(pub['package_path'], pricing)
            shutdown_suite_daemons()
        for mode in (['wrong', 'shadow', 'shared'] if registered else ['dev-wrong', 'dev-shadow', 'dev-shared']):
            sub = out/mode
            sub.mkdir()
            with server(binary, scratch/mode, timeout=160) as session:
                migrate(Trace(session, sub), base, pricing, mode)
            shutdown_suite_daemons()
            if (sub/'result').exists():
                with server(binary, scratch/(mode+'-clean'), timeout=160) as session:
                    clean(Trace(session, sub), pricing, registered)
                shutdown_suite_daemons()


if __name__ == '__main__':
    if not __debug__ or len(sys.argv) != 4 or sys.argv[1] not in ['dev', 'registered']:
        raise SystemExit('use dev|registered SERVER OUT')
    try:
        execute(Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve(), sys.argv[1] == 'registered')
    finally:
        shutdown_suite_daemons()
