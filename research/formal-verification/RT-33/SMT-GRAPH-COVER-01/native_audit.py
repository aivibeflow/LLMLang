"""Independent check of ordinary revision objects and named rule traffic."""
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import roster

HERE=Path(__file__).resolve().parent
PIN='e82e80d1e2a9fd4393f8a9d0f9a679a287817e09'


def canonical(value):
    return json.dumps(value,separators=(',',':'),sort_keys=True)


def fingerprint(value):
    return sha256(canonical(value).encode()).hexdigest()


def expr(p,path):
    if p['op']=='field':
        assert p['role']=='self' and p['state']=='current'
        return ['path']+path+p['path']
    if 'value' in p:
        assert p['op'] in ('bool','int')
        return [p['op'],p['value']]
    assert p['op']=='binary'
    return [p['operator'],expr(p['left'],path),expr(p['right'],path)]


def expected(name,child):
    if child:
        a=['path','amount']
        return [['and',['ge',a,['int',0]],['le',a,['int',2]]],
                ['eq',['path','active'],['ge',a,['int',1]]]]
    return [['eq',['path',p,f],['int' if type(v)==int else kind,v]] for (p,(f,kind)),v in
            zip(product(['part','peer'],[('amount','int'),('active','bool')]),roster.CASES[name])]


def raw_graph(r):
    name=r['case']
    ops=r['request']['operations']
    assert [p['id'] for p in ops[2:6]]==['leaf_rule','root_rule','leaf','outer']
    for index,op in enumerate(ops[2:4]):
        assert [expr(a['predicate'],[]) for a in op['rules']]==expected(name,index==0)
    if name=='sort':
        assert r['applied']['code']=='ValidationFailed' and not r['trace'] and 'committed' not in r
        return []
    applied=r['applied']
    ids=applied['identities']
    workspace=r['request']['workspace_id']
    assert applied['workspace_id']==workspace and r['request']['expected_revision']==0
    assert r['scope']=={'workspace_id':workspace,'expected_revision':1}
    assert applied['revision']==r['verified']['revision']==1 and r['verified']['workspace_id']==workspace
    prefix='llmlang://workspace/'+workspace+'/object/'
    table=r['objects']
    expected_paths=set()
    source=[]
    for label,role,oi,si,prefixes in [('outer','root_rule',3,5,[[]]),('leaf','leaf_rule',2,4,[['part'],['peer']])]:
        st,con=ids[label],ids[role]
        base=prefix+'structures/'+st
        uri=prefix+'contracts/'+con
        expected_paths.update([base,uri])
        decl=table[base]['row']
        assert decl['contract_hash']==con and decl['struct_impl_hash']==st
        assert dict(relation='OwningContract',uri=uri) in table[base]['outgoing']
        tmp=ops[si]
        assert tmp['contract_hash']==dict(local=role)
        fields=[dict(name='amount',type='I64'),dict(name='active',type='Bool')]
        if label=='outer':
            fields=[dict(name=s,type=dict(struct_impl_hash=ids['leaf'])) for s in ('part','peer')]
            assert tmp['fields']==[dict(name=s,type=dict(struct_impl_hash={'local':'leaf'})) for s in ('part','peer')]
        else:
            assert tmp['fields']==fields
        assert decl['canonical_declaration']==dict(name=tmp['name'],parents=[],copy_policy='copyable',
                                                    contract_hash=con,fields=fields)
        rule=table[uri]
        assert rule['row']['contract_hash']==con and rule['row']['state_signature']==ops[oi]['state_signature']
        assert rule['row']['state_signature']['compatibility']=='static'
        matches=[]
        for e in rule['incoming']:
            if '/contract_rules/' not in e['uri']:
                continue
            expected_paths.add(e['uri'])
            v=table[e['uri']]['row']
            assert e['relation']=='OwningContract' and v['contract_hash']==con
            assert e['uri']==prefix+'contract_rules/'+con+'%3A'+v['rule_hash']
            matches.append(canonical({k:v[k] for k in ('kind','predicate','check_boundary')}))
            for p in prefixes:
                source.append([p,st,con,v['rule_hash'],expr(v['predicate'],p)])
        assert sorted(matches)==sorted(map(canonical,ops[oi]['rules']))
    assert set(table)==expected_paths and len(table)==10
    assert len({(tuple(p),h) for p,_,_,h,_ in source})==8
    return sorted(source)


def named(rules):
    # Logical path -> first-use name, independent of the observed solver wire.
    names={}
    declarations=[]
    def term(node):
        op,*args=node
        if op=='path':
            key='.'.join(args)
            if key not in names:
                name='field_'+str(len(names))
                names[key]=name
                sort='Bool' if key.endswith('active') else 'Int'
                declarations.append(f'(declare-const {name} {sort})')
                if sort=='Int':
                    declarations.extend([f'(assert (>= {name} (- 9223372036854775808)))',
                                         f'(assert (<= {name} 9223372036854775807))'])
            return names[key]
        if op in ('bool','int'):
            return str(args[0]).lower()
        return '('+{'eq':'=','le':'<=','ge':'>=','and':'and'}[op]+' '+' '.join(map(term,args))+')'
    for index,rec in enumerate(rules):
        body=term(rec[-1])
        declarations.append(f'(assert (! {body} :named rule_{index}))')
    return names,declarations


def ordinary(r):
    rules=raw_graph(r)
    if not rules:
        return rules
    name=r['case']
    i,b,j,c=roster.CASES[name]
    feasible=(b==(i>=1) and c==(j>=1))
    limit=name=='limit'
    status='UNKNOWN' if limit else 'VERIFIED' if feasible else 'REJECTED'
    report=r['verified']['report']
    assert report['report']['status']==status and report['ok']==(status=='VERIFIED')
    checks=report['report']['state_compatibility_checks']
    assert len(checks)==2 and all(x['status']=='VERIFIED' for x in checks)
    assert {x['contract_hash'] for x in checks}=={rec[2] for rec in rules}
    for item in checks:
        assert item['mode']=='static'
        assert sorted(item['rule_hashes'])==sorted({rec[3] for rec in rules if rec[2]==item['contract_hash']})
        by_path={'.'.join(v['path']):v['value'] for v in item['witness'] if v['role']=='self'}
        assert len(by_path)==len(item['witness'])
        if item['contract_hash']==rules[0][2]:
            assert by_path=={'part.amount':str(i),'part.active':str(b),'peer.amount':str(j),'peer.active':str(c)}
        else:
            val=int(by_path['amount'])
            assert 0<=val<=2 and by_path=={'amount':str(val),'active':str(val>=1)}
    joint,=report['report']['state_composition_checks']
    assert joint['status']==status and joint['struct_impl_hash']==rules[0][1]
    assert joint['rules']==[dict(component_path=p,struct_impl_hash=st,contract_hash=ch,rule_hash=h)
                            for p,st,ch,h,_ in rules]
    commit=r['committed']
    if status=='VERIFIED':
        assert commit['package_path'] and commit['revision']==1 and commit['snapshot_id']
        assert joint['witness']==dict(part=dict(amount=i,active=b),peer=dict(amount=j,active=c))
    else:
        if limit:
            assert joint['reason']=='canceled'
        assert commit['code']=='VerificationFailed' and 'package_path' not in commit
        assert commit['verification']['report']['report']['state_composition_checks']==[joint]
    groups={8:rules,4:rules[:4],2:[[[],st,ch,h,expr(v['row']['predicate'],[])]
        for _,st,ch,h,_ in rules[4:6] for v in r['objects'].values() if v['row'].get('rule_hash')==h]}
    counts=Counter()
    trace=r['trace']
    for index,tx in enumerate(trace):
        if 'request' not in tx:
            continue
        lines=tx['request']
        if '(check-sat)' not in lines:
            assert tx['forwarded']==lines
            continue
        n=sum(':named rule_' in x for x in lines)
        counts[n]+=1
        symbols,clauses=named(groups[n])
        assert lines[:3]==['(reset)','(set-option :produce-models true)','(set-option :produce-unsat-cores true)']
        assert re.fullmatch(r'\(set-option :timeout [0-9]+\)',lines[3])
        assert lines[4:]==clauses+['','(check-sat)','(echo "llmlang-response-end")']
        power=int(n==8 and limit)
        assert tx['rlimit']==power and tx['forwarded']==lines[:-2]+[f'(set-option :rlimit {power})']+lines[-2:]
        result='sat' if n<8 else {'VERIFIED':'sat','REJECTED':'unsat','UNKNOWN':'unknown'}[status]
        assert tx['response']==[result]
        nxt=trace[index+1]
        assert nxt['pid']==tx['pid']
        if result=='sat':
            pairs=re.findall(r'\((field_\d+) (true|false|\d+)\)',' '.join(nxt['response']))
            assert len(pairs)==len(symbols) and set(dict(pairs))==set(symbols.values())
            obj={path:json.loads(dict(pairs)[sym]) for path,sym in symbols.items()}
            if n==2:
                assert 0<=obj['amount']<=2 and obj['active']==(obj['amount']>=1)
            else:
                assert obj=={'part.amount':i,'part.active':b,'peer.amount':j,'peer.active':c}
        elif result=='unknown':
            assert 'reason-unknown' in nxt['request'][0] and 'canceled' in str(nxt['response'])
        else:
            assert nxt['request'][0]=='(get-unsat-core)'
            core=[int(z) for z in re.findall(r'rule_(\d+)',str(nxt['response']))]
            assert [joint['rules'][k] for k in core]==joint['conflicts']
            failed='part' if name=='bad_part' else 'peer'
            assert {canonical(rules[k][-1]) for k in core}==set(map(canonical,[
                ['eq',['path',failed,'amount'],['int',0]],['eq',['path',failed,'active'],['bool',True]],
                ['eq',['path',failed,'active'],['ge',['path',failed,'amount'],['int',1]]]]))
    assert counts=={2:1,4:1,8:1 if status=='VERIFIED' else 2}
    return rules
