"""Materialize a public pricing package, then import and revise it through ordinary MCP."""
import ctypes
from hashlib import sha256
import json
from pathlib import Path
import runpy
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
API = runpy.run_path(str(HERE.parent / 'PRICING-PILOT-PREFLIGHT-01/run.py'))
from mcp_e2e import server, shutdown_suite_daemons, scope, apply_request, read_object, local

CASES = {'T01':['base','bad-base'], 'T02':['inline','strict'], 'T03':['extract','wrong','unused']}


def pin(data):
    return sha256(data).hexdigest()


class Capture:
    def __init__(self, session):
        self.session = session
        self.events = []

    def call(self, tool, args, succeeds=True):
        result = self.session.call(tool,args,succeeds=succeeds)
        self.events.append([tool,args,result])
        return result

    def change(self, w, key, ops, ok=True):
        return self.call('apply_change_set',apply_request(w['workspace_id'],w['revision'],key,ops),ok)


def version(new, old=None):
    return dict(op='set_version',version=new,expected_version=old)


def inspect(client,w,identity):
    templates = client.session.request('resources/templates/list')['resourceTemplates']
    uri = next(t['uriTemplate'] for t in templates if t['name']=='workspace')
    path = uri.format(workspace_id=w['workspace_id'])+'/object/functions/'+identity
    obj = read_object(client.session,path)
    client.events.append(['read',path,obj])
    return obj


def observe(client,snapshot,folder,label,smoke):
    reply = client.call('build_package',dict(snapshot_id=snapshot,target='linux-x86_64',
                                             artifact_kind='c_shared',optimize=False))
    file = Path(reply['artifact'])
    # Load a unique copy so a previously loaded DSO at the same name cannot mask the new image.
    copy = folder / (label+'.so')
    copy.write_bytes(file.read_bytes())
    fn = ctypes.CDLL(str(copy)).llmlang_c_quote
    fn.argtypes,fn.restype = [ctypes.c_int64]*2,ctypes.c_int64
    inputs = [(3,4),(733,1),(733,2)] if smoke else ((u,q) for u in range(2001) for q in range(1,21))
    data = b''.join(struct.pack('<qqq',u,q,fn(u,q)) for u,q in inputs)
    (folder/(label+'.bin')).write_bytes(data)
    copy.unlink()
    return dict(image=pin(file.read_bytes()), stream=pin(data))


def start(c, text, name, bad=False):
    initial = c.call('create_package',dict(name=name,language_version='2.5.8.1.1'))
    blank = c.call('inspect_workspace',{'workspace_id':initial['workspace_id']})
    assert not blank['exports']
    ops = [version('1'),API['contract']('goal',API['DOMAIN'],API['EXACT']),
           *API['function']('quote',API['PARAMETERS'],text['bad-base' if bad else 'base'],local('goal'),True)]
    return c.change(initial,'gross',ops)


def publish(c,w):
    reply = c.call('verify_workspace',scope(w))
    ok = reply['report']['ok']
    return c.call('commit_workspace',scope(w),ok) if ok else denied(c,w)


def denied(c,w):
    c.call('commit_workspace',scope(w),False)
    return None


def revise(c,starter,ids,mode,text,threshold):
    loaded = c.call('import_package',{'path':starter['package_path']})
    assert loaded['snapshot_id']==starter['snapshot_id']
    w = c.call('open_workspace',{'snapshot_id':loaded['snapshot_id']})
    before = inspect(c,w,ids['quote'])
    verified = c.call('verify_workspace',scope(w))
    assert verified['report']['ok']
    rules = [p.replace('1000',threshold) for p in API['DISCOUNT']]
    ops = [version('2','1'),API['contract']('net',API['DOMAIN'],rules)]
    body = text['inline' if mode=='unused' else mode]
    if mode in ('extract','wrong','unused'):
        ops += [API['contract']('savings',['0 <= gross <= 40000'],
                                [p.replace('1000',threshold) for p in API['REBATE']]),
                *API['function']('rebate','(gross: I64) -> I64',text['helper'],local('savings'))]
        w = c.change(w,'helper',ops)
        h = w['identities']
        body = body.replace('IMPL',h['rebate']).replace('GOAL',h['savings'])
        goal = h['net']
        ops = []
    else:
        goal = local('net')
    fn,iface,bind,export = API['function']('quote',API['PARAMETERS'],body,goal,True)
    fn.update(previous=ids['quote'],expected_hash=before['content_hash'])
    bind.update(expected_implementation=ids['quote'])
    ops += [dict(op='remove_export',interface=ids['quote_api']),fn,iface,bind,export]
    stale = [dict(op,expected_hash='0'*64) if op is fn else op for op in ops]
    immediately_before = inspect(c,w,ids['quote'])
    assert immediately_before['content_hash'] == before['content_hash']
    c.change(w,'stale',stale,False)
    assert inspect(c,w,ids['quote']) == immediately_before
    return c.change(w,'net',ops)


def direct_probe(c,result,out,smoke):
    ids = c.events[4][2]['identities']
    separate = c.call('open_workspace',{'snapshot_id':result['snapshot_id']})
    probe = '{ return call("' + ids['rebate'] + '", "' + ids['savings'] + '", gross); }'
    ops = API['function']('probe','(gross: I64) -> I64',probe,ids['savings'],True)
    edit = c.change(separate,'direct',[version('probe','2'),*ops])
    publication = publish(c,edit)
    output = c.call('build_package',dict(snapshot_id=publication['snapshot_id'],target='linux-x86_64',
                                         artifact_kind='c_shared',optimize=False))
    fn = ctypes.CDLL(output['artifact']).llmlang_c_probe
    fn.argtypes,fn.restype = [ctypes.c_int64],ctypes.c_int64
    inputs = (0,732,733,40000) if smoke else range(40001)
    (out/'direct.bin').write_bytes(b''.join(struct.pack('<qq',g,fn(g)) for g in inputs))


def execute(binary,out,smoke):
    threshold = '733' if smoke else '1000'
    text = {k:v['canonicalBody'].replace('1000',threshold) for k,v in
            json.loads((HERE/'bodies.json').read_bytes()).items()}
    out.mkdir(mode=0o700)
    name = 'scratch_invoice' if smoke else 'pricing'
    (out/'run.json').write_text(json.dumps(dict(server=pin(binary.read_bytes()),smoke=smoke,
        source=pin(Path(__file__).read_bytes()),bodies=pin((HERE/'bodies.json').read_bytes()))))
    with TemporaryDirectory() as d:
        try:
            with server(binary,Path(d)/'first',timeout=120) as session:
                c = Capture(session)
                root = start(c,text,name)
                base = publish(c,root)
                assert base
                image = observe(c,base['snapshot_id'],out,'base',smoke)
                (out/'base.json').write_text(json.dumps([c.events,image],indent=2)+'\n')
                import shutil
                shutil.copytree(base['package_path'],out/'starter')
                base = dict(base,package_path=str(out/'starter'))
            shutdown_suite_daemons()
            for task, modes in CASES.items():
                if not smoke:
                    data = subprocess.check_output([sys.executable,'-B',ROOT/'agent-test-tasks/assignment.py',task])
                    (out/task).write_bytes(data)
                for mode in modes:
                    if mode=='base':
                        continue
                    with server(binary,Path(d)/mode,timeout=120) as session:
                        c = Capture(session)
                        if mode=='bad-base':
                            edit = start(c,text,name,True)
                        else:
                            edit = revise(c,base,root['identities'],mode,text,threshold)
                        result = publish(c,edit)
                        image = observe(c,result['snapshot_id'],out,mode,smoke) if result else None
                        if mode=='extract' and result:
                            direct_probe(c,result,out,smoke)
                        (out/(mode+'.json')).write_text(json.dumps([c.events,image],indent=2)+'\n')
                    shutdown_suite_daemons()
            files = {str(p.relative_to(out)):pin(p.read_bytes()) for p in sorted(out.rglob('*')) if p.is_file()}
            (out/'pins.json').write_text(json.dumps(files,sort_keys=True,indent=2)+'\n')
        finally:
            shutdown_suite_daemons()


if __name__ == '__main__':
    if not __debug__ or sys.argv[1] not in ('dev','registered'):
        raise SystemExit('use dev or registered with assertions enabled')
    execute(Path(sys.argv[2]).resolve(strict=True),Path(sys.argv[3]).resolve(),sys.argv[1]=='dev')
