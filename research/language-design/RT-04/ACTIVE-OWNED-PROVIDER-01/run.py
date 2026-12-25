from pathlib import Path
import collect as m
from collect import apply, request, create, session, provider, consumer, ops, check, pin, declarations, local
from native import native
import sys


def lane(name):
    m.events=m.data['lanes'][name]=[]


def capture(root,label,pair):
    result=[]
    for item in pair:
        archive=root/(label+'-'+item['package_name'])
        m.shutil.copytree(item['package_path'],archive)
        files={str(p.relative_to(archive)):m.digest(p) for p in sorted(archive.rglob('*')) if p.is_file()}
        m.events.append(dict(label=archive.name,files=files))
        result.append(dict(item,package_path=str(archive)))
    return result


def cold(root,label,pair,tag,ids):
    lane(label)
    with session(m.EXE,root/label,'sqlite') as c:
        for key,s in zip(('vault','desk'),pair,strict=True):
            result=request(c,'import'+key,'import_package',path=s['package_path'])
            assert result['version_hash']==s['version_hash'] and result['imports']==s['imports']
        restored=request(c,'restored','open_workspace',package_name='desk')
        check(c,restored,'cold',False)
        for level in (0,3):
            native(m,c,root,tag,level,ids['ticket'])


def main(root,tag):
    name='tagged' if tag else 'compact'
    lane(name)
    with session(m.EXE,root/name) as c:
        ids,w,p=provider(c,tag)
        d,q=consumer(c,tag,ids,p)
        pairs=[capture(root,name+'1',(p,q))]
        previous=request(c,'reopen','open_workspace',package_name='vault')
        prior=w['identities']
        changed=apply(c,'rebind',previous,ops(ids,True,2,prior)+ops(ids,False,2,prior))
        second=check(c,changed,'p2')
        old=request(c,'old','open_workspace',package_name='desk')
        stale=apply(c,'stale',old,[pin(p),ops(ids,True,client=True)[0]])
        if 'revision' in stale:
            check(c,stale,'stale',False)
            old=request(c,'retry','open_workspace',package_name='desk')
        current=apply(c,'repin',old,[pin(second)]+[ops(ids,o,client=True)[0] for o in (True,False)])
        pairs.append(capture(root,name+'2',(second,check(c,current,'d2'))))
    for v,pair in enumerate(pairs,1):
        cold(root,name+str(v),pair,tag,ids)


def controls(root):
    for key,body in [('phase','dest.phase = 2i64;'),('write','dest.ready = false; dest.ready = true;'),
                     ('credit','dest.credit = source.credit;')]:
        lane(key)
        with session(m.EXE,root/key) as c:
            layout=apply(c,'layout',create(c,'vault'),declarations(False))
            ids=layout['identities']
            w=apply(c,key,layout,ops(ids,True,override='{ '+body+' return source; }'))
            check(c,w,key)
    lane('copyable')
    with session(m.EXE,root/'copyable') as c:
        ids,w,pub=provider(c,False,'copyable')
        if pub and 'version_hash' in pub:
            _,q=consumer(c,False,ids,pub,'copyable')
            copied=capture(root,'copyable1',(pub,q))
            cold(root,'copyable1',copied,False,ids)
    lane('boundary')
    with session(m.EXE,root/'boundary') as c:
        ids,w,pub=provider(c,False)
        record='{"struct_impl_hash":"'+ids['ticket']+'"}'
        managed=m.json.dumps(dict(managed_region=dict(mode='shared',domain_contract_hash=ids['state'],
            record=dict(struct_impl_hash=ids['ticket']),role_mapping={'source':'source'})),sort_keys=True,separators=(',',':'))
        for key in ('managed','managedowned','foreign','explicit'):
            opened=request(c,key+'open','open_workspace',package_name='vault')
            candidate=ops(ids,True)[0]
            candidate['id']=key
            operations=[]
            if key.startswith('managed'):
                candidate['signature']=candidate['signature'].replace(record,managed.replace('shared','owned') if key=='managedowned' else managed,1)
            elif key=='explicit':
                operations.append(dict(op='put_contract',id='prepost',rules=[
                    dict(kind='requires',predicate='source.phase >= 0'),
                    dict(kind='ensures',predicate='result.phase == source.phase')]))
                candidate['provided_contract']=local('prepost')
            else:
                slot=dict(library='port',type='static_library_only')
                operations.append(dict(op='put_import',**slot))
                candidate['canonical_body']=dict(foreign=dict(**slot,symbol='deliver',callingConvention='C'))
            w=apply(c,key,opened,operations+[candidate])
            check(c,w,key,False)
        rows=declarations(False)
        requirements=[dict(ops(ids,o)[1],public_contract=local('plain')) for o in (True,False)]
        def fresh(key):
            return create(c,key)
        apply(c,'missingtype',fresh('missing'),rows[:-1]+[pin(pub)]+requirements)
        wrong=dict(requirements[0],signature=requirements[0]['signature'].replace('exclusive','shared'))
        apply(c,'mode',fresh('wrong'),rows+[pin(pub),wrong])
        strong=dict(op='put_contract',id='strong',rules=[dict(kind='ensures',predicate='result == 0')])
        apply(c,'promise',fresh('desk'),rows+[pin(pub),strong,requirements[0],dict(requirements[1],public_contract=local('strong'))])
        alternate=declarations(False)[2:]
        for x in alternate:
            x['id']='other'+x['id']
        alternate[0]['name']='cross.Closed'
        alternate[1]['structure']=local('otherticket')
        alternate[2]['layout']=local('otherlayout')
        paired=apply(c,'nominals',fresh('cross'),rows+alternate+[pin(pub)]+requirements)
        if 'identities' in paired:
            cross=ops(ids,True,client=True)
            cross[1]['name']='cross.send'
            for obj in cross[:2]:
                obj['signature']=obj['signature'].rsplit(' -> ',1)[0]+' -> '+record.replace(ids['ticket'],paired['identities']['otherticket'])
            crossed=apply(c,'crossed',paired,cross)
            check(c,crossed,'crossed')
        for label,body in [('later','{ let done = vault::consume(ticket, &mut *ledger); ticket }'),
                           ('alias','{ vault::consume(ticket, &mut *ticket) }'),
                           ('localmove','{ let item = ticket; vault::consume(item, &mut *ledger) }')]:
            owner='desk'+label
            base=apply(c,label+'base',fresh(owner),rows+[pin(pub)]+requirements)
            wrapper=ops(ids,True,client=True,override=body)
            wrapper[1]['name']=wrapper[1]['name'].replace('desk.',owner+'.')
            w=apply(c,label,base,wrapper)
            check(c,w,label)


if __name__=='__main__':
    m.data=m.provenance()
    try:
        with m.tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            for tag in (False,True):
                main(root,tag)
                m.save()
            controls(root)
    finally:
        m.save()
