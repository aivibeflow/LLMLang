"""Build from cold catalogs. Exercise both initial phases at both levels."""
from pathlib import Path
import subprocess
from time import monotonic_ns


def invoke(args, timeout):
    start=monotonic_ns()
    p=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=timeout)
    return dict(argv=list(map(str,args)),rc=p.returncode,stdout=p.stdout,stderr=p.stderr,ns=monotonic_ns()-start)


def native(mod,c,root,tag,level,ticket):
    built=mod.request(c,'build'+str(level),'build_package',package_name='desk',
                      optimize=bool(level),target='linux-x86_64')
    if 'artifact' not in built:
        return
    names=[built['exports']['desk.'+name] for name in ('send','peek')]
    prefix='use llmlang_native::{'+', '.join(x+' as '+y for x,y in zip(names,('send','peek')))+'};\n'
    for method,n in [('blank',0),('active',1)]:
        ty='llmlang_native::Record_'+ticket
        prefix+=f'fn {method}(x:i64) -> {ty} {{ {ty} {{ '+('stamp:73,' if tag else '')
        prefix+=f'phase:{n},credit:x,ready:true'+' } }\n'
    body='fn main() {\n'
    for op in ['send','peek']:
        for a,b in [('blank','active'),('active','blank')]:
            body+='    {\n        let mut ledger = '+b+'(-17);\n        let ticket = '+a+'(29);\n'
            if op=='send':
                body+='        let ticket = send(&mut ledger, ticket);\n'
            else:
                body+='        let previous = peek(&mut ledger, &ticket);\n'
            keys=['phase','credit','ready']+(['stamp'] if tag else [])
            values=[f'{item}.{k}' for item in ('ledger','ticket') for k in keys]
            if op=='peek':
                values.append('previous')
            body+='        println!("'+op+' '+a+' '+' '.join(['{}']*len(values))+'", '+', '.join(values)+');\n    }\n'
    body+='}\n'
    bad='fn main() { let mut l=blank(0); let t=active(5); let _out=send(&mut l,t); println!("{}",t.credit); }'
    alias='fn main() { let mut l=blank(0); let _out=peek(&mut l,&l); }'
    for name,source in [('valid',body),('moved',bad),('alias',alias)]:
        path=root/(name+str(level)+'.rs')
        path.write_text(prefix+source)
        output=path.with_suffix('')
        cc=invoke(['rustc','--edition=2021','-C',f'opt-level={level}',path,'--extern',
                   'llmlang_native='+built['artifact'],'-o',output],60)
        proof=dict(label=name+str(level),source=path.read_text(),artifact=mod.digest(built['artifact']),cc=cc)
        if cc['rc']==0 and name=='valid':
            proof['run']=invoke([output],15)
            proof['binary']=mod.digest(output)
        mod.events.append(proof)
        print(name,level,cc['rc'],cc['stderr'][:80],flush=True)
