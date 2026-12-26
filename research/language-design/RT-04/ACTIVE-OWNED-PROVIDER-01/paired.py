"""Additional copy policy comparison and genuinely crossed cold catalogs."""
import run as study
from run import apply, request, ops, check, pin, lane, session, capture, cold, m


def run(root):
    name='copyable'
    lane(name)
    with session(m.EXE,root/name) as c:
        ids,w,p=study.provider(c,False,'copyable')
        d,q=study.consumer(c,False,ids,p,'copyable')
        first=capture(root,name+'1',(p,q))
        previous=request(c,'reopen','open_workspace',package_name='vault')
        prior=w['identities']
        changed=apply(c,'rebind',previous,ops(ids,True,2,prior)+ops(ids,False,2,prior))
        second=check(c,changed,'p2')
        old=request(c,'old','open_workspace',package_name='desk')
        apply(c,'stale',old,[pin(p),ops(ids,True,client=True)[0]])
        current=apply(c,'repin',old,[pin(second)]+[ops(ids,o,client=True)[0] for o in (True,False)])
        last=capture(root,name+'2',(second,check(c,current,'d2')))
    for v,chosen,other in [('1',first,last),('2',last,first)]:
        cold(root,name+v,chosen,False,ids)
        lane('cross'+v)
        with session(m.EXE,root/('cross'+v),'sqlite') as c:
            request(c,'vault','import_package',path=chosen[0]['package_path'])
            desk=request(c,'desk','import_package',path=other[1]['package_path'])
            if 'code' in desk:
                continue
            opened=request(c,'open','open_workspace',package_name='desk')
            if 'code' not in opened:
                request(c,'preview','verify_workspace',**m.scope(opened))
            request(c,'build','build_package',package_name='desk',target='linux-x86_64',optimize=False)


if __name__=='__main__':
    m.data=m.provenance()
    try:
        with m.tempfile.TemporaryDirectory() as tmp:
            run(m.Path(tmp))
    finally:
        m.save()
