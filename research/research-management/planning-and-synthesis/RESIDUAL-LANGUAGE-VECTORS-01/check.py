"""Recount scoped specification families without running the maintained compiler.

Usage from repository root:
  python3 -B research/research-management/planning-and-synthesis/RESIDUAL-LANGUAGE-VECTORS-01/check.py
Pass --protocol-stdin when the preregistration is piped on a clean baseline.
"""
import hashlib
import itertools
import json
import math
import sys
from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path

COMMON = 'research/research-management/'
BASE = COMMON + 'planning-and-synthesis/'
NAME = 'RESIDUAL-LANGUAGE-VECTORS-01'
PROTOCOL = BASE + NAME + '/preregister.json'
def git_blob(raw):
    return hashlib.sha1(f'blob {len(raw)}\0'.encode() + raw).hexdigest()

def source_files(protocol):
    report = {}
    for p, expect in protocol['sources'].items():
        raw = Path(p).read_bytes()
        if git_blob(raw) != expect:
            raise ValueError(('wrong-source-blob',p))
        report[p] = raw.decode()
    return report

def coverage(sources):
    raw= sources[COMMON+'RESEARCH-OPTION-MATRIX-01.md']
    intro=raw.split('## 3. Normalized decisions',1)[1].split('## 4. Integrated candidate vectors',1)[0]
    named=[segment.split('|')[1].strip() for segment in intro.splitlines() if segment.startswith('| ') and segment.split('|')[1].strip() not in ('Decision','---')]
    history=json.loads(sources[BASE+'OWNED-PROVIDER-SPECIFICATION-01/families.json'])
    rows={}
    for status, groups in history.items():
        for group in groups:
            for d in group['decisions']:
                assert d not in rows
                rows[d]={'prior_census_status':status,'prior_scope_limit':group['reason'],'prior_next':group['next']}
    assert len(named)==len(set(named))==len(rows)==59 and set(named)==set(rows)
    criteria=json.loads(sources[COMMON+'registry/synthesis.json'])
    study=next(v for v in criteria['studies'] if v['id']=='synthesis-specification-space')
    assert study['criteria'][1]['id']=='c2' and study['criteria'][1]['status']=='open'
    assert list(study['criteria'][1]['evidence'])==['r2','r3','r4','r5']
    appendix=sources[BASE+'SAME-WORKLOAD-ASPECT-COMPOSITION.md']
    assert 'The census\'s original 39-row denominator applies to that audit and is unadjusted for the subsequent wire slice.' in appendix
    later={
        'Public record and variant evolution':'r5: exact stable-buffer v1/v2 owned outcomes; no generic evolution',
        'Pattern matching and exhaustiveness':'r5: exact old/current/relay client policy; no general match algorithm',
        'Sum-type layout, ABI, and interoperability':'r5: five-octet exact foreign buffer; no general target layout',
    }
    scoped={
        'Floating-point format, edge behavior, and reproducibility':'F64: finite binary64 addition and grouping; not other formats, rounding modes, special/signed-zero cases, targets or lowering',
        'Numeric semantics and arithmetic modes':'INT,F64: fixed-width conversion and parenthesized addition; no full operators, literal/user grammar, traps or target semantics',
        'Operators, conversions, and precedence':'INT,F64: parametric conversion and two already-parenthesized operations; no parser, implicit precedence or operator system',
        'Optional values and nullability':'PRESENCE: four distinct abstract wire states; no LLMLang pointer/initialization/serialization guarantees',
        'Public record and variant evolution':'PRESENCE: optional-field meaning under projection; no changed record layout, live owner or general evolution',
        'Generics, constraints, dispatch, and inference':'RESOLVE: exact named modules and one explicit type parameter plus fixed hypothetical inference control; no coherence, constrained unification or dynamic dispatch',
        'Function signature and call surface':'RESOLVE: one generic-parameter-presence rule and qualified ordinary call; no defaults, labels, variadics or receiver lowering',
        'Source import binding and qualification':'RESOLVE: exact two aliased modules and shared export; no general resolver, imports of code or manifest/shadowing precedence',
        'Modules, imports, and initialization':'RESOLVE: finite namespace selection only; no module initialization or dependency-cycle execution',
        'Recursion, termination, and execution budgets':'BUDGET: source-semantic finite step/cleanup grant; no recursion, language termination, VM gas or optimization equivalence',
        'Automatic disposal and resource lifetime':'BUDGET: sequential cleanup debt under a declared finite budget; no concurrent cancel/reentry, general dispose order or native release',
    }
    # Each residual disclaims an unmeasured requirement, not inherent inconsistency.
    for name,row in rows.items():
        row['r5_overlap']=later.get(name)
        row['new_scoped_projection']=scoped.get(name)
        row['overall']='unresolved-outside-named-scopes'
        if name in scoped:
            row['required_unmeasured_boundary']=scoped[name].split('; no ',1)[-1].split('; not ',1)[-1]
        elif name in later:
            row['required_unmeasured_boundary']=later[name].split('; no ',1)[-1]
        else:
            row['required_unmeasured_boundary']=row['prior_scope_limit']
    totals=dict(Counter(x['prior_census_status'] for x in rows.values()))
    assert totals=={'new_bounded':6,'related_bounded':14,'unresolved_in_enum':39}
    remaining=[n for n in named if rows[n]['prior_census_status']=='unresolved_in_enum' and n not in later and n not in scoped]
    return {'totals':totals,'rows':{n:rows[n] for n in named},
            'unmapped_original_39':remaining,
            'new_touched':len(scoped),'new_touched_original_unresolved':sum(rows[n]['prior_census_status']=='unresolved_in_enum' for n in scoped),
            'r5_touched':len(later),'original_unresolved_without_r5_or_new':sum(rows[n]['prior_census_status']=='unresolved_in_enum' and n not in later and n not in scoped for n in rows),
            'broad_rows_still_open':len(rows)}

def collect(factory):
    c=Counter()
    per_policy=defaultdict(Counter)
    tables=defaultdict(dict)
    witnessed={}
    for key, policy, value, predicates in factory():
        assert (key,policy) not in tables[policy],(key,policy)
        tables[policy][key,policy]=value
        c['rows']+=1
        per_policy[policy]['rows']+=1
        for label, result in predicates.items():
            if result:
                c[label]+=1
                per_policy[policy][label]+=1
                witnessed.setdefault(label,{'input':key,'policy':policy,'observation':value})
    signatures=defaultdict(list)
    for policy,t in tables.items():
        seq=[(k[0],v) for k,v in sorted(t.items(),key=lambda kv:repr(kv[0][0]))]
        signature=json.dumps(seq,sort_keys=True,separators=(',',':'))
        signatures[signature].append(policy)
    return {'counts':dict(c),'counts_by_exact_policy':{p:dict(v) for p,v in per_policy.items()},'first_witnesses':witnessed,'equivalence_classes':sorted(sorted(p) for p in signatures.values())}

def int_rows():
    for width, kind, n in itertools.product((3,4,8),('signed','unsigned'),range(-258,259)):
        ring=2**width
        lo,hi=(-ring//2,ring//2-1) if kind=='signed' else (0,ring-1)
        allowed=lo<=n<=hi
        wrapped=(n-lo)%ring+lo
        for p in ('checked','wrap','saturating'):
            got = (n if allowed else None) if p=='checked' else wrapped if p=='wrap' else min(hi,max(lo,n))
            # Independent bit-position transducer, not modulo.
            bits=0
            for b in range(width):
                if (n>>b)&1:
                    bits |= 1<<b
            twin=bits-ring if kind=='signed' and (bits>>(width-1)) else bits
            clipped=next((x for x in range(lo,hi+1) if x>=n),hi)
            expected=twin if p=='wrap' else clipped if p=='saturating' else n if n in range(lo,hi+1) else None
            assert got==expected
            yield ((width,kind,n),p,got,{'exact_or_overflow':got==n if allowed else got is None,
                'exact_value':got==n,'low_bits_match':got is not None and (got^n)&(ring-1)==0,
                'low_bits_false_for_exact_demand':not allowed and got is not None and (got^n)&(ring-1)==0})

NUMBERS=(0,1,-1,2**53,-2**53,2**53+2,-(2**53+2),Fraction(1,2**53),Fraction(-1,2**53))
def exact_round64(x):
    if not x: return Fraction()
    sign=-1 if x<0 else 1
    x=abs(x)
    e=x.numerator.bit_length()-x.denominator.bit_length()
    if x < Fraction(2)**e: e-=1
    step=Fraction(2)**(e-52)
    quotient=x/step
    whole,rem=divmod(quotient.numerator,quotient.denominator)
    if 2*rem>quotient.denominator or (2*rem==quotient.denominator and whole&1):
        whole+=1
    return sign*whole*step

def float_rows():
    assert (sys.float_info.radix,sys.float_info.mant_dig,sys.float_info.max_exp,sys.float_info.rounds)==(2,53,1024,1)
    for ia,ib,ic in itertools.product(range(len(NUMBERS)),repeat=3):
        a,b,c=(Fraction(NUMBERS[i]) for i in (ia,ib,ic))
        af,bf,cf=map(float,(a,b,c))
        ab,bc=af+bf,bf+cf
        choices=(('left',ab+cf,exact_round64(exact_round64(a+b)+c)),('right',af+bc,exact_round64(a+exact_round64(b+c))))
        for p,g,w in choices:
            assert Fraction.from_float(g)==w and math.isfinite(g)
            yield ((ia,ib,ic),p,[w.numerator,w.denominator],{'agrees_with_rational_rounding':True,
                    'equal_under_regrouping':choices[0][2]==choices[1][2],
                    'regrouping_changes_value':choices[0][2]!=choices[1][2]})

def presence_rows():
    st=('omitted','null',0,7)
    for i,t,m in itertools.product(range(len(st)),('implicit','tagged','default-zero'),('exact','fallback-zero')):
        v=st[i]
        packet=(i,) if t=='tagged' else (None if v in ('omitted','null') else v,) if t=='implicit' else (0 if v=='omitted' else None if v=='null' else v,)
        if t=='tagged': got=st[packet[0]]
        elif packet[0] is None: got='null'
        else: got=packet[0]
        if m=='fallback-zero' and got in ('omitted','null'):
            got=0
        wire_maps={'implicit':('null','null',0,7),'tagged':st,'default-zero':(0,'null',0,7)}
        table=wire_maps[t]
        expect = (0 if table[i] in ('omitted','null') else table[i]) if m=='fallback-zero' else table[i]
        assert got==expect
        value=lambda a: 0 if a in ('omitted','null') else a
        yield ((i,),t+'/'+m,got,{'exact_state':got==v,'same_defaulted_read':value(got)==value(v),
              'defaulted_false_for_exact':value(got)==value(v) and got!=v})

def resolve_rows():
    for a,b,q,arg,policy in itertools.product(('absent','ordinary','generic'),('absent','ordinary','generic'),('none','A','B'),('none','I32'),('explicit','infer-fixed')):
        choices=[(m,k) for m,k in [('A',a),('B',b)] if k!='absent' and q in ('none',m)]
        if len(choices)>1: got=('ambiguous',)
        elif not choices: got=('missing',)
        else:
            m,k=choices[0]
            if arg=='none' and k=='generic' and policy=='explicit':
                got=('missing-type',m)
            elif arg!='none' and k=='ordinary':
                got=('unexpected-type',m)
            else:
                got=('call',m,'I32' if k=='generic' else 'ordinary')
        pair=(a!='absent',b!='absent')
        routing={'A':('A' if pair[0] else None),'B':('B' if pair[1] else None),
                 'none':{(False,False):None,(False,True):'B',(True,False):'A',(True,True):'ambiguous'}[pair]}
        r=routing[q]
        signatures={
            ('ordinary',False):('call',r,'ordinary'),
            ('ordinary',True):('unexpected-type',r),
            ('generic',False):('missing-type',r) if policy=='explicit' else ('call',r,'I32'),
            ('generic',True):('call',r,'I32'),
        }
        expected=('missing',) if r is None else ('ambiguous',) if r=='ambiguous' else signatures[(a if r=='A' else b,arg!='none')]
        assert got==expected
        yield ((a,b,q,arg),policy,got,{got[0]:True,
            'hypothetical_inference_adds_call':policy=='infer-fixed' and got[0]=='call' and got[2]=='I32' and arg=='none'})

def budget_rows():
    for body,k,limit,p in itertools.product(range(6),range(4),range(6),('pre-reserve','body-first','ignore-cleanup')):
        # Explicit token walk. acquired=False means no terminal obligation was created.
        balance=limit
        acquired=not (p=='pre-reserve' and balance<k)
        n=b=0
        settled=False
        if acquired:
            for _ in range(body):
                if balance==(k if p=='pre-reserve' else 0):
                    break
                balance-=1
                n+=1
            if p!='ignore-cleanup' and balance>=k:
                for _ in range(k):
                    balance-=1
                    b+=1
                settled=True
            elif k==0:
                settled=True
        got=(acquired,n,b,acquired and not settled)
        if p=='pre-reserve':
            expect=(False,0,0,False) if limit<k else (True,min(body,limit-k),k,False)
        else:
            left=limit-min(limit,body)
            settle=(k==0) or (p=='body-first' and k<=left)
            expect=(True,min(limit,body),k if settle else 0,not settle)
        assert got==expect and n+b<=limit
        success=acquired and n==body
        yield ((body,k,limit),p,got,{'within_budget_no_debt':not got[-1],
              'body_complete':success,'body_complete_with_debt':success and got[-1],
              'refusal_before_acquisition':not acquired})

def evidence(protocol):
    cov=coverage(source_files(protocol))
    if cov['new_touched_original_unresolved']!=10:
        raise ValueError(cov['new_touched_original_unresolved'])
    families={name:collect(fn) for name,fn in [('INT',int_rows),('F64',float_rows),('PRESENCE',presence_rows),('RESOLVE',resolve_rows),('BUDGET',budget_rows)]}
    expected={'INT':9306,'F64':1458,'PRESENCE':24,'RESOLVE':108,'BUDGET':432}
    assert {k:v['counts']['rows'] for k,v in families.items()}==expected
    negatives={
      'low_bits_drop_overflow':families['INT']['counts']['low_bits_false_for_exact_demand']>0,
      'regrouping_not_full_equivalent':families['F64']['counts']['regrouping_changes_value']>0,
      'scalar_drop_presence':families['PRESENCE']['counts']['defaulted_false_for_exact']>0,
      'inference_differs_from_explicit':families['RESOLVE']['counts']['hypothetical_inference_adds_call']>0,
      'complete_body_not_discharged':families['BUDGET']['counts']['body_complete_with_debt']>0,
      'unknown_corpus_is_not_full_coverage':cov['original_unresolved_without_r5_or_new']>0,
    }
    assert all(negatives.values())
    return {'coverage':cov,'controls':negatives,'families':families,'python':sys.version.split()[0],
            'units':'Independent finite enumeration, not integrated executions or a pooled score.'}

if __name__=='__main__':
    protocol=json.load(sys.stdin) if '--protocol-stdin' in sys.argv else json.loads(Path(PROTOCOL).read_bytes())
    print(json.dumps(evidence(protocol),sort_keys=True,indent=2))
