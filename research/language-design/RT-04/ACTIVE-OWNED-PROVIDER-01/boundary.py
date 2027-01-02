from pathlib import Path
import tempfile
import collect as m
from collect import apply, create, check, pin, local, request, ops


def stronger(c,mode):
    ids,w,pub=m.provider(c,False)
    strong=dict(op='put_contract',id='strong',rules=[dict(kind='ensures',predicate='result == 0')])
    required=[dict(ops(ids,o)[1],public_contract=local('plain' if o else 'strong')) for o in [True,False]]
    req=apply(c,'strong',create(c,'desk'),m.declarations(False)+[pin(pub),strong]+required)
    body=ops(ids,False,client=True)
    if mode:
        body[0]['provided_contract']=body[1]['public_contract']=req['identities']['strong']
    link=apply(c,'use',req,body)
    check(c,link,'use')
    if 'code' in link:
        check(c,req,'unused',False)


def cleanup(c):
    rows=m.declarations(False)
    rows[2]['cleanup']='release'
    layout=apply(c,'layout',create(c,'vault'),rows)
    ids=layout['identities']
    ty='{"borrow":"exclusive","type":{"struct_impl_hash":"'+ids['ticket']+'"}}'
    release=m.export(ids,'release',f'(self: {ty}) -> Unit','{ self.phase = 0i64; }')
    release[1]['name']='vault.Ticket.release'
    bind=dict(op='bind_structure',name='vault.Ticket',structure=ids['ticket'],expected_structure=None,**m.TARGET)
    ready=apply(c,'cleanup',layout,release+[bind])
    if 'code' in ready:
        return
    w=apply(c,'consume',ready,ops(ids,True))
    pub=check(c,w,'consume')
    if pub and 'version_hash' in pub:
        required=dict(ops(ids,True)[1],public_contract=local('plain'))
        link=apply(c,'require',create(c,'desk'),rows+[pin(pub),required])
        if 'code' not in link:
            check(c,apply(c,'use',link,ops(ids,True,client=True)),'use')
    else:
        check(c,ready,'alone')


def foreign(c):
    ids,w,pub=m.provider(c,False)
    opened=request(c,'open','open_workspace',package_name='vault')
    slot=dict(library='port',type='static_library_only')
    candidate=ops(ids,True)[0]
    candidate.update(id='external',canonical_body=dict(foreign=dict(**slot,symbol='deliver',callingConvention='C')))
    x=apply(c,'declare',opened,[dict(op='put_import',**slot),candidate])
    check(c,x,'foreign')


if __name__=='__main__':
    m.data=m.provenance()
    with tempfile.TemporaryDirectory() as folder:
        for name in ('ordinary','stronger','cleanup','foreign'):
            m.events=m.data['lanes'][name]=[]
            with m.session(m.EXE,Path(folder)/name) as c:
                if name in ('ordinary','stronger'):
                    stronger(c,name=='stronger')
                elif name=='cleanup':
                    cleanup(c)
                else:
                    foreign(c)
            m.save()
