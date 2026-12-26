"""Check the archived registered handoff without launching a server or building code."""
import json
from pathlib import Path
import tarfile
from tempfile import TemporaryDirectory

from audit import check, digest, read

HERE = Path(__file__).resolve().parent
EVIDENCE = HERE / 'evidence'
LOCK = '4e21fee722198203bb0a3379c352a24cfd096528dba30885fb972e576cc2c813'
PIN = '97056d422c7b759425058a0907f09fff661ffca4 1c7038b561d864496958795a515fcabc801bd7d2'


def inventory(folder):
    return {str(p.relative_to(folder)):digest(p) for p in folder.rglob('*') if p.is_file()}


def replay(root):
    archives = ('organizer.tar.gz','T01.tar.gz','T02.tar.gz','T03.tar.gz')
    checks = dict(reversed(line.split()) for line in (EVIDENCE/'SHA256SUMS').read_text().splitlines())
    assert set(checks)==set(archives)
    for name in archives:
        path=EVIDENCE/name
        assert digest(path)==checks[name]
        with tarfile.open(path,'r:gz') as data:
            assert all(p.isfile() or p.isdir() for p in data)
            data.extractall(root,filter='data')
    assert (root/'preflight.txt').read_text().splitlines()[0]==PIN
    assert not (root/'errors.log').read_bytes()
    assert (root/'lock.txt').read_text().split()[0]==LOCK
    journal=(root/'steps.log').read_text().splitlines()
    assert len(journal)==28 and journal[2::4]==['exit 0']*7
    raw=root/'raw'
    report=check(raw,LOCK,False)
    assert report==read(root/'audit.json')
    snapshot=read(raw/'starter/package.json')['snapshot_id']
    for task in ('T01','T02','T03'):
        packet=root/task
        assert (packet/'brief.md').read_bytes()==(raw/task).read_bytes()
        if task=='T01':
            assert {p.name for p in packet.iterdir()}=={'start.json','brief.md'}
            assert read(packet/'start.json')==[['create_package',dict(name='pricing',language_version='2.5.8.1.1')]]
        else:
            assert {p.name for p in packet.iterdir()}=={'start.json','brief.md','starter'}
            assert read(packet/'start.json')==[['import_package',{'path':'ABSOLUTE_STARTER_DIRECTORY'}],
                                               ['open_workspace',{'snapshot_id':snapshot}]]
            assert inventory(packet/'starter')==inventory(raw/'starter')
    assert len({digest(raw/(m+'.bin')) for m in ('inline','extract','unused')})==1
    rows={}
    for case in ('base','bad-base','inline','strict','extract','wrong','unused'):
        events,image=read(raw/(case+'.json'))
        rows[case]=dict(events=len(events),status=report[case],
            stale=sum(r.get('code')=='Conflict' for t,q,r in events if t=='apply_change_set'),
            commits=[r.get('snapshot_id',r.get('code')) for t,q,r in events if t=='commit_workspace'],
            witnesses=[w for t,q,r in events if t=='verify_workspace'
                       for c in r['report']['report']['checks'] for w in c.get('body_counterexamples',[])])
    return dict(starter=snapshot,files=len(inventory(raw/'starter')),cases=rows,
                native_quotes=sum(r.get('native',0) for r in report.values() if isinstance(r,dict)),
                direct_helper=report['direct'])


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('enable assertions')
    with TemporaryDirectory() as folder:
        print(json.dumps(replay(Path(folder)),indent=2))
