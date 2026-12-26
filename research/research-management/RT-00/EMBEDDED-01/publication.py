"""Read Git object envelopes in RT-24 without running the experiment."""
from base64 import b64decode
from hashlib import sha1

ROOT = 'research/toolchain-and-collaboration/RT-24/GIT-SPG-PUBLICATION-CUTS-01/'


def object_id(kind,data):
    return sha1(f'{kind} {len(data)}\0'.encode()+data).hexdigest()


def selection(g,parent=None):
    v = g['view']
    commit = b64decode(g['commit_bytes_b64'],validate=True)
    assert object_id('commit',commit)==v['commit']
    assert v['tree']==v['index'] and not v['status']
    assert commit.splitlines()[0]==b'tree '+v['tree'].encode()
    if parent:
        assert [line for line in commit.splitlines() if line.startswith(b'parent ')]==[b'parent '+parent.encode()]
    dirs = set()
    files = {}
    def visit(oid,path):
        assert oid not in dirs
        dirs.add(oid)
        data = b64decode(g['trees_b64'][oid],validate=True)
        assert object_id('tree',data)==oid
        while data:
            entry,rest = data.split(b'\0',1)
            mode,name = entry.decode().split(' ',1)
            child,data = rest[:20].hex(),rest[20:]
            if mode=='40000':
                visit(child,path+name+'/')
            else:
                assert mode=='100644' and path+name not in files
                files[path+name]=child
    visit(v['tree'],'')
    assert dirs==g['trees_b64'].keys() and len(dirs)==4
    assert files=={p:item['oid'] for p,item in g['files'].items()} and len(files)==94
    assert {'payload/'+p:h for p,h in v['worktree'].items()}=={
        p:item['sha256'] for p,item in g['files'].items()}
    return v


def audit(j):
    result = {}
    assert set(j['pairs'])=={'sqlite','json'}
    for backend,pair in j['pairs'].items():
        arms = pair['arms']
        assert set(arms)=={'after_pending','after_export'}
        assert arms['after_export']['before']==arms['after_pending']['before']
        for name,row in arms.items():
            a = selection(row['predecessor']['git'])
            b = selection(row['target']['git'],a['commit'])
            assert row['before']==row['reopened']==row['at_cut']==a
            assert row['after_stale']==b and row['stale_ref_exit']==128
            assert a['commit'] in row['stale_ref_stderr'] and b['commit'] in row['stale_ref_stderr']
            assert a['worktree'].keys()==b['worktree'].keys()
            delta = sorted(k for k,v in a['worktree'].items() if v!=b['worktree'][k])
            assert delta and all(k.startswith('fixture/') for k in delta)
            recovered = row['recovered_inventory']
            assert len(recovered)==47 and all(b['worktree']['fixture/'+k]==v for k,v in recovered.items())
            cut,r = row['pause'],row['recovered']
            assert cut['process_exit']==-9 and cut['transport']=='RemoteDisconnected' and r['pending'] is None
            exported = name=='after_export'
            assert cut['exported']==exported and cut['staged']!=exported
            assert recovered.keys()==cut['inventory'].keys()
            changed = sorted(k for k,v in recovered.items() if cut['inventory'][k]!=v)
            assert bool(changed)!=exported
            target = row['target']['fixture']['snapshot_id']
            assert (target==cut['pending'])==exported
            if exported:
                assert r['workspace']['state']=='committed' and r['retry']['code']=='Conflict'
            else:
                assert r['workspace']['state']=='open' and r['lookup']['code']=='MissingReference'
                assert r['retry']['snapshot_id']==target
            result[backend+' '+name] = [a['commit'],b['commit'],len(delta),changed]
    return result
