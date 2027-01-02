"""Compare producer identities with specific Git trees. No producer execution."""
from hashlib import sha256
from subprocess import check_output
import json,posixpath,re

R='research/runtime-and-systems/RT-26/'
BASE='6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
MAIN='dee9cf9e6024dabe69e74587fa616e13ca99aa63'


def digest(b):
    return sha256(b).hexdigest()


def verify(files,batch,full):
    subject=json.loads(files[R+'EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01/evidence.json'])
    assert subject['main']['pins']==subject['research']['pins']
    expected=subject['main']['pins']
    trees={BASE} | ({MAIN}|{s['commit'] for s in subject.values()} if full else set())
    paths={p for s in subject.values() for rows in s.values() if isinstance(rows,list) for p in [r['path'] for r in rows]}
    payload=batch([tree+':'+p for tree in trees for p in paths|expected.keys()])
    for tree in sorted(trees):
        blob={p:payload[tree+':'+p][1] for p in paths|expected.keys()}
        for p,v in expected.items():
            assert v==dict(bytes=len(blob[p]),sha256=digest(blob[p]))
        s=subject['research'] if tree==subject['research']['commit'] else subject['main']
        for rows in s.values():
            if isinstance(rows,list):
                for r in rows:
                    assert blob[r['path']].decode().splitlines()[r['line']-1].strip()==r['text']
        hits=check_output(['git','grep','-n','-I','-E',
           'read_quota|mediated_read|ManagedReadBinding|ManagedDelegatedRead|llmlang_managed_read_fixture',
           tree,'--','draft/src/server/','draft/build/server/Cargo.toml','draft/build/server/tests/',
           '.github/workflows/llmlang-server-build.yml']).decode().splitlines()
        refs={(p,int(n),txt.strip()) for _,p,n,txt in (x.split(':',3) for x in hits)}
        assert len(refs)==51 and refs=={(r['path'],r['line'],r['text']) for r in s['reference_inventory']}
        assert not s['non_test_connector_hits_in_scanned_source']
        native=blob['draft/src/server/native.rs']
        assert b'include_str!("native_local_tasks.rs")' in native
        assert all(x not in native for x in [b'read_quota.rs',b'mediated_read.rs'])
        scheduler=blob['draft/src/server/native_local_tasks.rs'].decode()
        submit=scheduler.split('    fn submit_movable(',1)[1].split('    pub struct MovableChildI64',1)[0]
        assert [ln.strip() for ln in submit.splitlines() if ln.strip().startswith('if ')]==[
            'if !state.admission_open || state.dispatch_aborted {']
        assert 'state.admit();' in submit and 'quota' not in submit.lower()
        def table(name):
            return json.loads(blob['draft/packages/stdlib/'+name+'.json'])
        for name,rec in s['public_linux_x86_64_reads'].items():
            interface,=[r for r in table('interfaces') if r['name']==name]
            bind,=[r for r in table('bindings') if r['interfaceHash']==interface['interfaceHash']
                   and (r['arch'],r['os'])==('x86_64','linux')]
            fn,=[r for r in table('functions') if r['implHash']==bind['implHash']]
            assert all(bind[k]==rec[k] for k in ('implHash','interfaceHash','versionHash'))
            assert digest(fn['canonicalBody'].encode())==rec['body_sha256']
            assert rec['source_callee']+'(' in re.sub(r'\s','',fn['canonicalBody'])
    print('11 quota pins, 51 scoped source coordinates and two read bindings per tree:',len(trees))
    if not full:
        return
    root=R+'RESUMED-READ-01/'
    protocol='4b1774394c71d65eb6581b173e7b6c924d4f7f77'
    first='feec740159609095b602f9798c5ef1c245be903f'
    retry='e62d542a0e9ac2865edc5a5a09f1de17527d754e'
    published='283e461d7717a46c3a79239b0d90cd8f6e462376'
    for x,y in zip([protocol,first,retry,published],[first,retry,published,BASE]):
        check_output(['git','merge-base','--is-ancestor',x,y])
    def show(tree,p):
        return check_output(['git','show',tree+':'+p])
    assert show(protocol,root+'protocol.md')==show(first,root+'protocol.md')
    assert show(first,root+'probe.rs').splitlines()[157].strip()==b'.unwrap();'
    assert show(retry,root+'failed.txt')==files[root+'failed.txt']+b'\n'
    assert show(published,root+'raw.txt')==files[root+'raw.txt']
    assert show(retry,root+'inputs.sha256')==files[root+'inputs.sha256']
    for tree in [first,retry]:
        for row in show(tree,root+'inputs.sha256').decode().splitlines():
            h,p=row.split()
            path=posixpath.normpath(root+p)
            assert digest(show(tree,path))==h
            if tree==retry:
                assert digest(show(BASE,path))==h
            if path.startswith('draft/'):
                assert digest(show('1233bb1dc2c38873df7735e62ec8f39e9300a982',path))==h
    baseline=json.loads(files[R+'CONCURRENT-MOVABLE-MAPPING-01/protocol.json'])['baseline']
    for seed in (37,91):
        j=json.loads(files[R+f'CONCURRENT-MOVABLE-MAPPING-01/raw-{seed}.json'])
        for name,h in j['pins'].items():
            assert digest(show(baseline,R+'EXECUTOR-ADMISSION-CREDIT-01/'+name))==h
    print('Both read fixture manifests and mapping input pins matched historical revisions')
