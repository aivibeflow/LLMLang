"""Independent event, source, binding, scope, witness and native-stream checks."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import struct

HERE = Path(__file__).resolve().parent
LIVE = 'ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df'


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def check(root, lock, smoke):
    assert digest(root/'pins.json') == lock
    files = {str(p.relative_to(root)):digest(p) for p in root.rglob('*') if p.is_file() and p!=root/'pins.json'}
    assert files == read(root/'pins.json')
    meta = read(root/'run.json')
    assert meta == dict(server=LIVE,smoke=smoke,source=digest(HERE/'transfer.py'),bodies=digest(HERE/'bodies.json'))
    threshold = 733 if smoke else 1000
    project = root/'starter'
    pkg = read(project/'package.json')
    assert pkg['name'] == ('scratch_invoice' if smoke else 'pricing') and pkg['selection']['version']=='1'
    original, = read(project/'functions.json')
    binding, = read(project/'bindings.json')
    interface, = read(project/'interfaces.json')
    assert original['implHash']==binding['implHash'] and original['canonicalBody']=='{ return u * q; }'
    assert original['providedContractHash']==interface['publicContractHash']
    assert interface['name']=='quote' and binding['interfaceHash']==interface['interfaceHash']
    assert sorted((r['kind'],r['predicate']['expression']) for r in read(project/'contract_rules.json')) == [
        ('ensures','result == u * q'),('requires','0 <= u <= 2000'),('requires','1 <= q <= 20')]
    modes=['base','bad-base','inline','strict','extract','wrong','unused']
    assert {p.stem for p in root.glob('*.json')} == set(modes)|{'pins','run'}
    assert {p.stem for p in root.glob('*.bin')} == {'base','inline','extract','unused','direct'}
    if not smoke:
        public = read(HERE.parent/'PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json')['records']
        for t in ('T01','T02','T03'):
            assert digest(root/t) == public[t]['rendered_releases'][0]['public_brief_sha256']
    bodies = read(HERE/'bodies.json')
    totals = {}
    for m in modes:
        events, image = read(root/(m+'.json'))
        if m=='extract':
            assert len(events)==17 and events[4][0]=='apply_change_set'
            direct=events[-5:]
            events=events[:-5]
            assert [e[0] for e in direct]==['open_workspace','apply_change_set','verify_workspace','commit_workspace','build_package']
            assert direct[0][1]['snapshot_id']==events[-2][2]['snapshot_id']
            assert direct[2][2]['report']['report']['status']=='VERIFIED'
            assert direct[3][1] == direct[2][1] == dict(workspace_id=direct[0][2]['workspace_id'],
                                                       expected_revision=direct[1][2]['revision'])
            assert direct[4][1]['snapshot_id']==direct[3][2]['snapshot_id']==direct[4][2]['snapshot_id']
            ids=events[4][2]['identities']
            calls=direct[2][2]['report']['report']['calls']
            probe=direct[1][2]['identities']['probe']
            assert [x for x in calls if x['caller_impl_hash']==probe]==[
                dict(caller_impl_hash=probe,callee_impl_hash=ids['rebate'],required_contract_hash=ids['savings'])]
            expected=(0,732,733,40000) if smoke else range(40001)
            rows=struct.iter_unpack('<qq',(root/'direct.bin').read_bytes())
            for (g,v),i in zip(rows,expected,strict=True):
                assert g==i and v==(0 if g<threshold else 100)
            totals['direct']=len(expected)
        first = m in ('base','bad-base')
        helper = m in ('extract','wrong','unused')
        failed = m in ('bad-base','strict','wrong')
        prefix = ['create_package','inspect_workspace'] if first else (
            ['import_package','open_workspace','read','verify_workspace']+
            ['apply_change_set']*int(helper)+['read','apply_change_set','read'])
        assert [e[0] for e in events] == prefix+['apply_change_set','verify_workspace','commit_workspace']+['build_package']*int(not failed)
        work = events[0 if first else 1][2]
        assert work['revision']==0
        if first:
            assert not work['exports'] and work['version'] is None
        else:
            assert events[0][2]['snapshot_id']==work['base_snapshot']==pkg['snapshot_id']
            assert events[3][2]['report']['report']['status']=='VERIFIED'
            assert events[2][2]['row']['impl_hash']==original['implHash']
            before, stale, after = events[len(prefix)-3:len(prefix)]
            assert before==after and before[2]['content_hash']==events[2][2]['content_hash']
            assert stale[2]['code']=='Conflict' and 'object hash' in stale[2]['message']
        _,args,edit = events[len(prefix)]
        _,verify,decision = events[len(prefix)+1]
        _,commit,result = events[len(prefix)+2]
        assert decision['workspace_id']==work['workspace_id'] and decision['revision']==edit['revision']
        assert verify==commit==dict(workspace_id=work['workspace_id'],expected_revision=edit['revision'])
        assert args['workspace_id']==work['workspace_id'] and args['expected_revision']+1==edit['revision']
        quote, = [op for op in args['operations'] if op['op']=='put_function']
        assert quote['signature']=='(u: I64, q: I64) -> I64'
        body = bodies['inline' if m=='unused' else m]['canonicalBody'].replace('1000',str(threshold))
        if not first:
            assert quote['previous']==original['implHash'] and quote['expected_hash']==before[2]['content_hash']
            stale_fn, = [op for op in stale[1]['operations'] if op['op']=='put_function']
            assert stale_fn==dict(quote,expected_hash='0'*64)
        if helper:
            ids=events[4][2]['identities']
            helper_op, = [op for op in events[4][1]['operations'] if op['op']=='put_function']
            assert helper_op['canonical_body']==bodies['helper']['canonicalBody'].replace('1000',str(threshold))
            body=body.replace('IMPL',ids['rebate']).replace('GOAL',ids['savings'])
        assert quote['canonical_body']==body
        export, = edit['exports']
        assert export['impl_hash']==edit['identities']['quote'] and export['name']=='quote'
        proof=decision['report']['report']
        assert proof['status']==('REJECTED' if failed else 'VERIFIED')
        if failed:
            assert image is None and result['code']=='VerificationFailed'
            witnesses=[v for c in proof['checks'] for v in c.get('body_counterexamples',[])
                       if v['status']=='confirmed-source']
            assert witnesses
            for v in witnesses:
                u,q=v['arguments']['u'],v['arguments']['q']
                assert 0<=u<=2000 and 1<=q<=20
                g=u*q
                actual={'bad-base':g+2,'strict':g-100*(g>threshold),'wrong':g-100*(u>=threshold)}[m]
                assert v['observed_outcome']==dict(error=None,value=actual)
                assert actual != (g if first or g<threshold else g-100)
            totals[m]=dict(refused=len(witnesses))
            continue
        if m=='base':
            assert result['snapshot_id']==pkg['snapshot_id'] and edit['identities']['quote']==original['implHash']
        links = [(x['caller_impl_hash'],x['callee_impl_hash'],x['required_contract_hash']) for x in proof['calls']]
        assert links == ([(export['impl_hash'],ids['rebate'],ids['savings'])] if m=='extract' else [])
        assert events[-1][1]['snapshot_id']==result['snapshot_id']==events[-1][2]['snapshot_id']
        stream = root/(m+'.bin')
        assert image['stream']==digest(stream)
        rows=struct.iter_unpack('<qqq',stream.read_bytes())
        requested=[(3,4),(733,1),(733,2)] if smoke else (divmod(i,20) for i in range(40020))
        n=0
        for (u,q,value),(price,count) in zip(rows,requested,strict=True):
            assert (u,q)==(price,count if smoke else count+1)
            gross = sum([u]*q)
            assert value == (gross if first or gross<threshold else gross-100)
            n+=1
        totals[m]=dict(native=n,linked=len(links),scope='reject' if m=='unused' else 'accept')
    return totals


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('enable assertions')
    cli=argparse.ArgumentParser()
    cli.add_argument('path',type=Path)
    cli.add_argument('lock')
    cli.add_argument('--dev',action='store_true')
    args=cli.parse_args()
    print(json.dumps(check(args.path,args.lock,args.dev),indent=2))
