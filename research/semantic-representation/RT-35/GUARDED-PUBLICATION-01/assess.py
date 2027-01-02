"""Reconstruct the registered matrix using the pre-existing independent SPG scanner."""
import gzip
from itertools import product
import json
from pathlib import Path
import re
import runpy
import sys

HERE = Path(__file__).resolve().parent
old = runpy.run_path(str(HERE.parent/'CONCURRENT-WRITES-01/verify.py'))
scan, contents, axes = old['enumerate_graph'], old['contents'], old['AXES']
scope, proposal, bind, version = [old[k] for k in ('scope','proposal','bind','version')]
tables = {'shadow': (42,[42,46]), 'tie': (42,[46,42,43]), 'weak': (43,[46,42])}


def audit(data, development=False):
    assert 'interruption' not in data
    records = {r['key']:r for r in data['calls']}
    assert len(records) == len(data['calls']) <= 560
    schema = data['schema']
    assert schema['name'] == 'commit_workspace'
    assert 'provider_selection' in schema['inputSchema']['properties']
    assert 'provider_selection' in schema['outputSchema']['properties']
    taken = set()
    effects = set()
    def take(key, method, args, writer=False):
        row = records[key]
        assert key not in taken and row['start'] < row['stop']
        taken.add(key)
        assert (row['method'],row['args'],row['writer']) == (method,args,writer), key
        value = contents(row)
        assert json.loads(row['reply']['content'][0]['text']) == value
        assert bool(row['reply'].get('isError')) == ('code' in value)
        if not key.endswith(('.publish','.edit')):
            assert 'code' not in value, (key,value)
        return value

    def edit(key, w, rev, operations, writer=True):
        args = dict(scope(w,rev), operations=operations, idempotency_key=key)
        result = take(key, 'apply_change_set', args, writer)
        if 'code' not in result:
            assert result['revision']==rev+1 and result['workspace_id']==w
        return result

    def query(key, ref, expected):
        assert take(key, old['DISC'], dict(scope=ref, parameters=[], target='linux-x86_64')) == expected

    origin = take('create','create_package',dict(name='provider_revision',language_version='2.5.8.1.1'),True)
    ops = [version(1,None)]
    for n, label in old['NAMES'].items():
        ops += [old['predicate'](label, f'result == {n}'),
                dict(op='put_function', id=label, signature='() -> I32',
                     canonical_body='{ return '+str(n)+'i32; }', provided_contract=old['local'](label+'_contract'))]
    ops += proposal('base',40,[old['local']('fallback'),old['local']('arch')])
    ids = edit('initial',origin['workspace_id'],0,ops)['identities']
    def pin(n):
        return ids[old['NAMES'][n]]
    first = take('base','commit_workspace',scope(origin['workspace_id'],1),True)
    base = dict(snapshot_id=first['snapshot_id'])
    baseline = take('original','inspect_spg',base)
    initial = dict(zip(axes,[41,42]))
    matches, cached, required = scan(baseline,1,None,40,initial,ids['base'],ids,True)
    assert cached==42
    catalog = [dict(name=old['NAME'],version='1',**base)]
    results = []
    matrix = list(product(tables,['fresh','candidate','retained'],['publish','edit','barrier']))
    matrix += list(product(tables,['override'],['publish','edit','barrier']))
    fixtures = tables
    if development:
        fixtures = {'lower': (41,[41,44]), 'mixed': (41,[41,43,44]), 'strict': (45,[46,44])}
        matrix = [(case,'fresh','publish') for case in fixtures]
        matrix += [('lower','retained','edit'), ('mixed','override','edit'),
                   ('lower','override','publish'), ('mixed','candidate','barrier')]
    for n,(case,policy,order) in enumerate(matrix):
        k = f'{n:02d}.'
        query(k+'cache',base,matches)
        wid = take(k+'open','open_workspace',base)['workspace_id']
        bound, values = fixtures[case]
        rows = dict(zip(axes,values))
        v = 10+n
        change = proposal('active',bound,list(map(pin,values)),[pin(41),pin(42)])
        api = edit(k+'prepare',wid,0,[version(v),*change])['identities']['active']
        before = take(k+'before','inspect_spg',dict(workspace_id=wid))
        live, top, _ = scan(before,v,1,bound,rows,api,ids)
        query(k+'discovery',scope(wid,1),live)
        branch, rev, label, minimum, bindings, interface = wid,1,v,bound,rows,api
        if policy=='retained':
            branch = take(k+'fork','open_workspace',base)['workspace_id']
            assert branch != wid
            label, minimum, bindings, interface = 100+n,40,initial,ids['base']
            edit(k+'retain',branch,0,[version(label)],False)
        if policy=='override':
            edit(k+'override',wid,1,[bind(api,pin(cached),3)],False)
            rev, bindings = 2, {**rows,axes[3]:cached}
        subject = take(k+'subject','inspect_spg',dict(workspace_id=branch))
        expected, chosen, contract = scan(subject,label,rev,minimum,bindings,interface,ids)
        guard = dict(policy='candidate' if policy=='override' else policy, target='linux-x86_64', interface_name=old['GET'],
                     base_snapshot=first['snapshot_id'], base_impl_hash=pin(cached),
                     base_contract_hash=required, interface_hash=interface, contract_hash=contract)
        result = take(k+'publish','commit_workspace',dict(scope(branch,rev),provider_selection=guard))
        pub = records[k+'publish']
        outcome = result.get('code','published')
        stale = outcome=='StaleRevision'
        overlaps = False
        after = take(k+'after','inspect_spg',dict(workspace_id=wid))
        updated = [46,46]+([44] if len(values)==3 else [])
        attempt = proposal('later',44,list(map(pin,updated)),list(map(pin,values)))
        next_rows = dict(zip(axes,updated))
        if policy=='override':
            attempt.append(bind(old['local']('later'),pin(46),3,pin(42)))
            next_rows[axes[3]] = 46
        changed = edit(k+'edit',wid,rev,attempt)
        write = records[k+'edit']
        if order=='edit':
            assert write['stop'] <= pub['start']
        if order=='publish':
            assert pub['stop'] <= write['start']
        overlaps = max(write['start'],pub['start']) < min(write['stop'],pub['stop'])
        if order=='barrier':
            assert overlaps, k
        if branch==wid and outcome=='published':
            assert changed['code']=='Conflict' and 'already committed' in changed['message']
            scan(after,v,rev,bound,bindings,api,ids,True)
        else:
            scan(after,v,rev+1,44,next_rows,changed['identities']['later'],ids)
        if stale:
            assert branch==wid and order in ('edit','barrier') and result['message']==f'current revision is {rev+1}'
        elif branch==wid and order=='edit':
            raise AssertionError('accepted obsolete revision')
        elif chosen is None:
            assert outcome=='AmbiguousBinding' and 'x86_64' in result['message'] and 'linux' in result['message']
        elif policy!='fresh' and chosen!=cached:
            assert outcome=='Conflict' and 'original implementation' in result['message']
        elif any(value < minimum for value in bindings.values()):
            assert outcome=='VerificationFailed' and 'REJECTED' in result['message']
        else:
            assert outcome=='published' and result['revision']==rev and result['version']==str(label)
            snapshot = dict(snapshot_id=result['snapshot_id'])
            graph = take(k+'published','inspect_spg',snapshot)
            assert scan(graph,label,None,minimum,bindings,interface,ids,True)==(expected,chosen,contract)
            query(k+'lookup',snapshot,expected)
            t = subject['tables']
            version_hash, = t['versions']
            fn = t['functions'][pin(chosen)]
            arch, os = max((axis for axis,value in bindings.items() if value==chosen),
                           key=lambda axis:sum(map(bool,axis)))
            assert result['provider_selection']==dict(request=guard,workspace_id=branch, revision=rev,
                version_hash=version_hash,arch=arch,os=os,impl_hash=pin(chosen),
                function_signature_hash=fn['functionSignatureHash'],provided_contract_hash=fn['providedContractHash'])
            build = take(k+'build','build_package',dict(**snapshot,target='linux-x86_64',
                                                        artifact_kind='c_shared',optimize=False))
            effect = data['effects'][k]
            assert effect['snapshot_id']==build['snapshot_id']==snapshot['snapshot_id']
            assert build['exports'][old['GET']]==old['EXPORT']['symbol']
            assert effect['value']==chosen and re.fullmatch('[a-f0-9]{64}',effect['image'])
            effects.add(k)
            catalog.append(dict(name=old['NAME'],version=str(label),**snapshot))
        inventory = take(k+'catalog','inspect_spg',{})['packages']
        assert sorted(inventory,key=lambda a:a['version'])==sorted(catalog,key=lambda a:a['version'])
        results.append(dict(case=case,policy=policy,order=order,active=top,subject=chosen,
                            outcome=outcome,overlap=overlaps,diagnostic=result.get('message')))
    assert taken==records.keys() and effects==data['effects'].keys()
    return results


if __name__=='__main__':
    if not __debug__ or len(sys.argv)!=4:
        raise SystemExit('pass memory, json, sqlite receipts')
    result = {}
    for store, path in zip(['memory','json','sqlite'],sys.argv[1:]):
        data = json.load(gzip.open(path))
        assert data['store']==store
        identity = data['server'],data['head']
        if result:
            assert identity==first
        first = identity
        result[store] = audit(data)
    print(json.dumps(dict(server=first[0],head=first[1],results=result),indent=2))
