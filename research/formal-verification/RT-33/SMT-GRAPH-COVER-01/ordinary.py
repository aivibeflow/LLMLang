"""Read committed or refused typed revisions on disposable ordinary clients."""
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch
import roster

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[3]
for p in ['draft/build/server','draft/build/server/tests']:
    sys.path.insert(0,str(ROOT/p))
sys.path.insert(0,str(HERE.parent/'SMT-SHARED-STATE-COMBINATION-01'))
import check as shared
from mcp_e2e import apply_request, read_object, scope, server, stop_suite_daemon


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def ordinary(exe,z3,base,case):
    state=base/case
    trace=base/(case+'.trace')
    trace.touch()
    limit=base/(case+'.limit')
    limit.write_text('1' if case=='limit' else '0')
    env={'Z3':str(base/'z3'),'LLMLANG_RESOURCE_TEST_Z3':str(z3),
         'LLMLANG_RESOURCE_TEST_SETTING':str(limit),'LLMLANG_RESOURCE_TEST_EVENTS':str(trace)}
    start=time.perf_counter_ns()
    data={'case':case}
    try:
        with patch.dict(os.environ,env),server(exe,state) as client:
            created=client.call('create_package',{'name':shared.PACKAGE,'language_version':shared.EDITION})
            ops=roster.operations(shared,case)
            data['request']=apply_request(created['workspace_id'],0,'cover-'+case,ops)
            applied=client.call('apply_change_set',data['request'],succeeds=case!='sort')
            data['applied']=applied
            if case!='sort':
                objects={}
                data['objects']=objects
                prefix='llmlang://workspace/'+created['workspace_id']+'/object/'
                for table,names in [('structures',['outer','leaf']),('contracts',['root_rule','leaf_rule'])]:
                    for label in names:
                        uri=prefix+table+'/'+applied['identities'][label]
                        obj=read_object(client,uri)
                        objects[uri]=obj
                        for edge in obj['incoming']:
                            if '/contract_rules/' in edge['uri']:
                                objects[edge['uri']]=read_object(client,edge['uri'])
                subject=scope(applied)
                data['scope']=subject
                reply=client.call('verify_workspace',subject)
                data['verified']=reply
                data['committed']=client.call('commit_workspace',subject,succeeds=reply['report']['ok'])
    except Exception as e:
        data['error']=repr(e)
    finally:
        stop_suite_daemon(state)
    data['trace']=[json.loads(x) for x in trace.read_text().splitlines()]
    data['ns']=time.perf_counter_ns()-start
    return data


def run(exe,z3,out):
    with tempfile.TemporaryDirectory() as temp,gzip.open(out,'xt') as f:
        base=Path(temp)
        launcher=base/'z3'
        shared.make_launcher(ROOT,launcher)
        text=launcher.read_text()
        assert text.count('== 4 else 0')==1
        launcher.write_text(text.replace('== 4 else 0','== 8 else 0'))
        pins={str(p.relative_to(ROOT)):sha(p) for p in [
            Path(__file__),HERE/'roster.py',HERE/'protocol.md',Path(shared.__file__),
            shared.HERE/'bodies.json',ROOT/shared.TRACE,ROOT/'draft/build/server/tests/mcp_e2e.py',
            ROOT/'draft/build/server/tests/associated_operations_target.py',ROOT/'draft/src/server/state_solver.rs',
            ROOT/'draft/src/library/state_contract.rs',ROOT/'draft/build/server/Cargo.lock']}
        print(json.dumps(dict(base=roster.BASE,protocol='e82e80d1e2a9fd4393f8a9d0f9a679a287817e09',
                              server=sha(exe),solver=sha(z3),launcher=sha(launcher),python=platform.python_version(),
                              z3=subprocess.check_output([z3,'--version'],text=True).strip(),pins=pins)),file=f)
        for name in roster.CASES:
            row=ordinary(exe,z3,base,name)
            print(json.dumps(row),file=f)
            print(name,row.get('verified',{}).get('report',{}).get('ok'),str(row.get('error',''))[:180])


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    run(*map(lambda p:Path(p).resolve(),sys.argv[1:]))
