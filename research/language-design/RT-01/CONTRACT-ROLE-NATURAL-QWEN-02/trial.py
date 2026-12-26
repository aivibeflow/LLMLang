"""Exact role packet delivery, native generation and organizer checking."""
import argparse,hashlib,importlib.metadata,json,os,platform,re,subprocess,sys,tempfile,time
from pathlib import Path
HERE=Path(__file__).resolve().parent
def load(n):return json.loads((HERE/n).read_bytes())
def sha(x):return hashlib.sha256(x).hexdigest()
def file_sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def blob(b):return hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest()
def write(path,data):path.write_text(json.dumps(data,separators=(',',':'),sort_keys=True)+'\n')
def call(cmd,**kw):return subprocess.run(cmd,check=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,**kw)
def prompt(brief,source,n):
    syntax='json' if n.endswith('.json') else 'python'
    sys_text='Complete only the assigned document. Output only its Markdown contents, using concise numbered clauses or conformance findings as appropriate. Do not write or execute code.'
    return '<|im_start|>system\n'+sys_text+'<|im_end|>\n<|im_start|>user\n'+brief+'\nFrozen source ('+n+'):\n```'+syntax+'\n'+source+('\n' if not source.endswith('\n') else '')+'```\n<|im_end|>\n<|im_start|>assistant\n'
def admin(root,task,flag,d):
    return json.loads(call([sys.executable,'-IB',str(root/'agent-test-tasks/assignment.py'),task,flag,str(d)]).stdout)
def independent_manifest(files):
    return sha(json.dumps({k:sha(v) for k,v in files.items()},sort_keys=True,separators=(',',':')).encode('ascii'))
def main():
    p=argparse.ArgumentParser()
    p.add_argument('phase',choices=('qualify','evaluate'));p.add_argument('model',type=Path)
    p.add_argument('source',type=Path)
    p.add_argument('native_site',type=Path)
    p.add_argument('output',type=Path);a=p.parse_args()
    protocol=load('protocol.json'); runtime=load('runtime.json')
    sys.path.append(str(a.native_site.resolve()))
    import llama_cpp
    libs=Path(llama_cpp.__file__).parent/'lib'
    actual={'native_libs':{p.name:file_sha(p) for p in sorted(libs.glob('*.so'))},
            'packages':{p:importlib.metadata.version(p) for p in ('llama-cpp-python','numpy')},
            'python':platform.python_version()}
    assert actual==load('runtime-lock.json') and file_sha(a.model)==runtime['model_sha256']
    env={'PATH':os.defpath,'LANG':'C.UTF-8','LC_ALL':'C.UTF-8','OMP_NUM_THREADS':str(runtime['threads'])}
    fixtures=load('exact-inputs.json')
    for n,h in fixtures.items():
        assert blob((a.source/n).read_bytes())==h,n
    items=protocol['tasks'] if a.phase=='evaluate' else ['QA','QU']
    if a.phase=='evaluate':
        gate=load('qualification-review.json')
        assert gate['qualified'] and file_sha(HERE/'qualification-raw.json')==gate['raw_sha256']
    f=load('qualification.json')
    roles={'QA':('contract.md','Author the complete numbered Markdown contract G1–G4. Separately judge the body; give a distinguishing input and both observed and required outputs.'),
           'QU':('audit.md','Audit C1–C3 individually, with a distinguishing input and both permitted and required outputs for any discrepancy. Separately judge the body, with a witnessing input and outputs.')}
    archive={'phase':a.phase,'planned':items,'completed':[],'runtime':actual}
    assert not a.output.exists()
    for task in items:
        with tempfile.TemporaryDirectory(prefix='llm-role-fixed-') as tmp:
            d=Path(tmp)/'workspace';room=Path(tmp)/'worker'
            room.mkdir()
            planned=None
            if task in roles:
                output,work=roles[task]
                src='rack.py'
                b=(f['brief']+'\n'+(f['candidate']+'\n' if output=='audit.md' else '')+'\n'+work+'\n').encode()
                inputs={'brief.md':b,src:f['body'].encode()}
            else:
                planned=admin(a.source,task,'--prepare',d)
                output=planned['output']
                inputs={p.name:p.read_bytes() for p in d.iterdir()}
                src=next(n for n in inputs if n!='brief.md')
            base=independent_manifest(inputs)
            assert planned is None or base==planned['baseline_sha256']
            brief=inputs['brief.md'].decode()
            assert ('Supplied contract' in brief or 'Supplied clauses:' in brief)==(output=='audit.md')
            carrier=prompt(brief,inputs[src].decode(),src)
            start=time.monotonic_ns()
            try:
                run=call([sys.executable,'-B',str(HERE/'producer.py'),str(a.model.resolve()),str(HERE/'runtime.json'),
                          str(a.native_site.resolve())],cwd=room,env=env,input=carrier.encode(),timeout=350)
            except subprocess.TimeoutExpired:
                archive['completed'].append({'task':task,'output':output,'base':base,'state':'host_timeout','worker_wall_ns':time.monotonic_ns()-start})
                write(a.output,archive)
                continue
            elapsed=time.monotonic_ns()-start
            row=json.loads(run.stdout)
            assert row['prompt']==carrier and not list(room.iterdir())
            row['prompt_sha256']=sha(row.pop('prompt').encode())
            data=bytes.fromhex(row['raw_hex'])
            utf8=data.decode('utf-8',errors='replace')
            admitted=None
            if task not in roles and utf8.encode()==data and utf8.strip() and b'\0' not in data:
                (d/output).write_bytes(data)
                admitted=admin(a.source,task,'--check',d)
                assert admitted['candidate_sha256']==independent_manifest(inputs|{output:data})
            archive['completed'].append({'task':task,'output':output,'brief_sha256':sha(inputs['brief.md']),
                'source':src,'source_sha256':sha(inputs[src]),'base':base,'worker_wall_ns':elapsed,'admission':admitted,
                'state':'eog' if row['stop'] is not None else 'budget_exhausted','native':row})
            write(a.output,archive)
if __name__=='__main__':main()
