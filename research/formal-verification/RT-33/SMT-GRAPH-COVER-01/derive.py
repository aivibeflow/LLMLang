"""Build a typed observation interface by walking stored declaration and rule edges."""
from hashlib import sha256
from itertools import product
import json
from urllib.parse import unquote
import roster


def digest(obj):
    return sha256(json.dumps(obj,sort_keys=True,separators=(',',':')).encode()).hexdigest()


def translate(p,prefix):
    op=p['op']
    if op=='field':
        assert p['state']=='current' and p['role']=='self'
        return ['path',*prefix,*p['path']]
    if op in ('int','bool'):
        return [op,p['value']]
    assert op=='binary'
    return [p['operator'],translate(p['left'],prefix),translate(p['right'],prefix)]


def graph(receipt):
    applied=receipt['applied']
    root=applied['identities']['outer']
    table=receipt['objects']
    start='llmlang://workspace/'+applied['workspace_id']+'/object/'
    sorts={}
    rules=[]
    visited=set()
    def lookup(uri):
        visited.add(uri)
        return table[uri]
    def visit(struct,path):
        row=lookup(start+'structures/'+struct)['row']
        decl=row['canonical_declaration']
        assert row['struct_impl_hash']==struct and not decl['parents']
        ch=decl['contract_hash']
        assert row['contract_hash']==ch
        contract=lookup(start+'contracts/'+ch)
        assert contract['row']['contract_hash']==ch
        sig=contract['row']['state_signature']
        assert sig['compatibility']=='static'
        role,=sig['roles']
        assert role['name']=='self'
        for e in contract['incoming']:
            if e['relation']!='OwningContract' or '/contract_rules/' not in e['uri']:
                continue
            item=lookup(e['uri'])['row']
            assert unquote(e['uri'])==start+'contract_rules/'+ch+':'+item['rule_hash']
            assert (item['contract_hash'],item['kind'],item['check_boundary'])==(ch,'invariant','operation_exit')
            rules.append([path,struct,ch,item['rule_hash'],translate(item['predicate'],path)])
        for f in decl['fields']:
            key=path+[f['name']]
            if isinstance(f['type'],dict):
                visit(f['type']['struct_impl_hash'],key)
            else:
                name='.'.join(key)
                assert name not in sorts and f['type'] in ('I64','Bool')
                sorts[name]=f['type']
        for f in role['shape']['fields']:
            assert sorts['.'.join(path+f['path'])]==f['type']
    visit(root,[])
    assert visited==set(table) and len(rules)==8
    return sorts,sorted(rules)


def compile_expr(tree,types,seen):
    """Infer a node type and return a pure function on environments."""
    if type(tree)==str:
        seen.add(tree)
        return types[tree],lambda env:env[tree]
    op,*args=tree
    if op=='path':
        return compile_expr('.'.join(args),types,seen)
    if op in ('word','int','bool'):
        v,=args
        assert type(v) is (bool if op=='bool' else int)
        if op=='word':
            assert 0<=v<4
        return {'word':'BV2','int':'I64','bool':'Bool'}[op],lambda env:v
    if op=='bound':
        name,=args
        assert '$'+name in types
        return 'I64',lambda env:env['$'+name]
    if op=='forall3':
        name,body=args
        key='$'+name
        assert key not in types
        t,test=compile_expr(body,{**types,key:'I64'},seen)
        assert t=='Bool'
        return 'Bool',lambda env:all(test({**env,key:i}) for i in range(3))
    sig,fn=zip(*(compile_expr(a,types,seen) for a in args))
    if op=='eq':
        assert len(sig)==2 and sig[0]==sig[1]
        return 'Bool',lambda env:fn[0](env)==fn[1](env)
    if op=='ite':
        assert sig[0]=='Bool' and sig[1:]==('BV2','BV2')
        return 'BV2',lambda env:fn[1 if fn[0](env) else 2](env)
    schema={
        'and':(('Bool','Bool'),'Bool',lambda a,b:a and b),
        'not':(('Bool',),'Bool',lambda a:not a),
        'le':(('I64','I64'),'Bool',lambda a,b:a<=b),
        'ge':(('I64','I64'),'Bool',lambda a,b:a>=b),
        'mul':(('I64','I64'),'I64',lambda a,b:a*b),
        'pack':(('I64',),'BV2',lambda a:a%4),
        'add2':(('BV2','BV2'),'BV2',lambda a,b:(a+b)%4),
        'read':(('Array3Word2','I64'),'BV2',lambda a,i:a[i]),
        'call':(('Word2ToBool','BV2'),'Bool',lambda f,x:f[x]),
        'store':(('Array3Word2','I64','BV2'),'Array3Word2',lambda a,i,x:a[:i]+(x,)+a[i+1:]),
        'pair':(('BV2','BV2'),'Seq2',lambda a,b:(a,b)),
        'at':(('Seq2','I64'),'Opt',lambda a,i:('some',a[i]) if 0<=i<len(a) else ('none',)),
        'isSome':(('Opt',),'Bool',lambda a:a[0]=='some'),
        'slt':(('BV2','BV2'),'Bool',lambda a,b:(a^2)<(b^2))}
    expected,ty,func=schema[op]
    assert sig==expected
    return ty,lambda env:func(*(f(env) for f in fn))


def derive(receipt,step,mode):
    types,rules=graph(receipt)
    ext=roster.extension(step,mode)
    types.update(ext['symbols'])
    programs=[]
    uses=[]
    for side in (0,1):
        xs=[x[-1] for x in rules if bool(x[0])==(side==0)]+ext['arms'][side]
        names=set()
        tests=[]
        for tree in xs:
            typ,fn=compile_expr(tree,types,names)
            assert typ=='Bool'
            tests.append(fn)
        uses.append(names)
        programs.append((xs,tests))
    assert uses[0]==uses[1]==set(types)
    slots=[]
    for name in sorted(uses[0]&uses[1],key=lambda x:(x in ext['symbols'],x)):
        t=types[name]
        if t=='Array3Word2':
            slots.extend([[name,i,'BV2'] for i in range(3)])
        elif t=='Word2ToBool':
            slots.extend([[name,i,'Bool'] for i in range(4)])
        else:
            slots.append([name,None,t])
    query=dict(case=receipt['case'],base=roster.BASE,scope=receipt['scope'],
               root=receipt['applied']['identities']['outer'],graph=digest(receipt['objects']),
               authoring=digest(receipt['request']),premises=rules,extension=ext,
               policy='exact-I3-BV2-v1',slots=slots,mode=mode,step=step)
    return query,programs


def vectors(slots):
    carriers={'Bool':(False,True),'I64':range(3),'BV2':range(4)}
    return product(*(carriers[t] for _,_,t in slots))


def solve(query,programs):
    slots=query['slots']
    masks=[bytearray(4608),bytearray(4608)]
    witness=None
    for ix,row in enumerate(vectors(slots)):
        env={}
        for (key,index,_),val in zip(slots,row):
            if index is None:
                env[key]=val
            else:
                env[key]=env.get(key,())+(val,)
        both=True
        for arm,(_,tests) in enumerate(programs):
            if all(t(env) for t in tests):
                masks[arm][ix//8]|=1<<(ix%8)
            else:
                both=False
        if both and witness is None:
            witness=[ix,list(row)]
    return [bytes(m).hex() for m in masks],witness
