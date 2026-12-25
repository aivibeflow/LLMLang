"""Ordinary MCP only. Run against a separate implementation tree."""
from pathlib import Path
import gzip
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(sys.argv[1]).resolve()
EXE = Path(sys.argv[2]).resolve()
OUT = Path(sys.argv[3]).resolve()
sys.path.insert(0, str(ROOT/'draft/build/server/tests'))
from unified_duplicates_e2e import session
from mcp_e2e import local, scope

TARGET = dict(arch='x86_64', os='linux')
EDITION = '2.5.8.1.1'


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def request(client, label, tool, **args):
    start = time.monotonic_ns()
    result = client.client.call_tool(tool, args)
    data = result.get('structuredContent') or json.loads(result['content'][0]['text'])
    failed = result.get('isError', False)
    events.append(dict(label=label, tool=tool, args=args, reply=data, error=failed,
                       elapsed=time.monotonic_ns()-start))
    print(label, data.get('code') or data.get('report', {}).get('report', {}).get('status','ok'),
          data.get('message','')[:200], flush=True)
    return data


def create(c, owner):
    return request(c, 'create-'+owner, 'create_package', name=owner, language_version=EDITION, unified=True)


def apply(c, label, base, ops):
    return request(c,label,'apply_change_set',**scope(base),idempotency_key=label,operations=ops)


def declarations(tag, policy='forbidden'):
    def field(name, state='current'):
        return dict(op='field',role='self',state=state,path=[name])

    def cmp(op,left,right):
        return dict(op='binary',operator=op,left=left,right=right)

    fields = [('phase','I64'),('credit','I64'),('ready','Bool')]
    if tag:
        fields.insert(0,('stamp','I64'))
    rules = [dict(kind='invariant',check_boundary='operation_exit',
                  predicate=cmp('and',cmp('ge',field('phase'),dict(op='int',value=0)),
                                cmp('le',field('phase'),dict(op='int',value=1)))),
             dict(kind='invariant',check_boundary='write',predicate=field('ready')),
             dict(kind='transition',check_boundary='operation_exit',
                  predicate=cmp('eq',field('credit','before'),field('credit','after')))]
    shape = dict(fields=[dict(path=[name],type=ty) for name,ty in fields])
    return [dict(op='put_contract',id='plain',rules=[]),
            dict(op='put_state_contract',id='state',kind='structure',rules=rules,
                 state_signature=dict(roles=[dict(name='self',shape=shape)])),
            dict(op='put_structure',id='ticket',name='vault.Ticket',parents=[],copy_policy=policy,
                 contract_hash=local('state'),fields=[dict(name=name,type=ty) for name,ty in fields]),
            dict(op='put_structure_layout',id='layout',structure=local('ticket'),fields=[],
                 target_abi_profile=dict(abi='linux-x86_64-sysv',version=1)),
            dict(op='put_structure_type',id='type',layout=local('layout'))]


def export(ids, name, sig, body, owner='vault', previous=None):
    return [dict(op='put_function',id=name,signature=sig,canonical_body=body,
                 provided_contract=ids['plain'],**TARGET),
            dict(op='put_interface',id=name+'api',name=owner+'.'+name,signature=sig,
                 public_contract=ids['plain']),
            dict(op='bind',interface=local(name+'api'),implementation=local(name),
                 expected_implementation=previous,**TARGET)]


def ops(ids, owned, version=1, prior=None, client=False, override=None):
    record = '{"struct_impl_hash":"'+ids['ticket']+'"}'
    dest = '{"borrow":"exclusive","type":'+record+'}'
    src = record if owned else '{"borrow":"shared","type":'+record+'}'
    result = record if owned else 'I64'
    op = 'consume' if owned else 'sample'
    if client:
        sig = f'(ledger: {dest}, ticket: {src}) -> {result}'
        arg = 'ticket' if owned else '&*ticket'
        body = f'{{ vault::{op}({arg}, &mut *ledger) }}'
        return export(ids,'send' if owned else 'peek',sig,override or body,'desk')
    sig = f'(source: {src}, dest: {dest}) -> {result}'
    effect = 'dest.phase = source.phase;' if version==1 else 'dest.credit = dest.credit; dest.phase = 1i64;'
    body = '{ let old = dest.phase; '+effect+' return '+('source' if owned else 'old')+'; }'
    return export(ids,op,sig,override or body,previous=prior and prior[op])


def makers(ids,tag):
    result=[]
    for name,n in [('blank',0),('active',1)]:
        body = '{ Record_'+ids['ticket']+' { '+('stamp: 73i64, ' if tag else '')
        body += f'phase: {n}i64, credit: x, ready: true'+' } }'
        result += export(ids,name,'(x: I64) -> {"struct_impl_hash":"'+ids['ticket']+'"}',body,'desk')
    return result


def check(c,w,key,commit=True):
    if 'code' in w:
        return None
    request(c,key+'graph','inspect_spg',workspace_id=w['workspace_id'])
    request(c,key+'verify','verify_workspace',**scope(w))
    if commit:
        return request(c,key+'commit','commit_workspace',**scope(w))


def provider(c,tag,policy='forbidden'):
    layout=apply(c,'layout',create(c,'vault'),declarations(tag,policy))
    ids=layout['identities']
    bind=dict(op='bind_structure',name='vault.Ticket',structure=ids['ticket'],
              expected_structure=None,**TARGET)
    w=apply(c,'initial',layout,[bind]+ops(ids,True)+ops(ids,False))
    return ids,w,check(c,w,'p1')


def pin(pub):
    return dict(op='put_import',type='native_package',library='vault',version=pub['version_hash'])


def consumer(c,tag,ids,pub,policy='forbidden'):
    required=[dict(ops(ids,o)[1],public_contract=local('plain')) for o in [True,False]]
    retained=apply(c,'require',create(c,'desk'),declarations(tag,policy)+[pin(pub)]+required)
    call=ops(ids,True,client=True)+ops(ids,False,client=True)
    w=apply(c,'link',retained,makers(ids,tag)+call)
    return w,check(c,w,'d1')


def save():
    OUT.write_bytes(gzip.compress(json.dumps(data).encode(),mtime=0))


def provenance():
    assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()=='847e5623efc607f5dd52b983de9e5094a5a744e1'
    assert not subprocess.check_output(['git','status','--porcelain','--','draft'],cwd=ROOT)
    return dict(server=digest(EXE), collector=digest(__file__),
                rustc=digest(shutil.which('rustc')), z3=digest(shutil.which('z3')), lanes={})


if __name__=='__main__':
    data=provenance()
    try:
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            events=data['lanes']['qualification']=[]
            with session(EXE,root/'q') as c:
                ids,w,pub=provider(c,False)
                if pub and 'version_hash' in pub:
                    consumer(c,False,ids,pub)
    finally:
        save()
