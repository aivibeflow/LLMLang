"""Independently specify each admitted SMT-LIB formula and validate the full returned model."""
import re
from gate import rank


def expected(plan,assertions=True):
    q,_,_,common=plan
    step=q['step']
    mode=q['mode']
    lines=['(set-option :produce-models true)',
           '(declare-datatypes ((Opt 0)) (((none) (some (value (_ BitVec 2))))))',
           '(declare-const A (Array Int (_ BitVec 2)))','(declare-fun F ((_ BitVec 2)) Bool)']
    terms=[]
    for label in ('part','peer'):
        for suffix,t in [('active','Bool'),('amount','Int')]:
            name=label+'.'+suffix
            terms.append((t,name))
            lines.append(f'(declare-const {name} {t})')
    def add(statement):
        lines.append('(assert '+statement+')')
    for label in ('part','peer'):
        add(f'(= {label}.active (>= {label}.amount 1))')
        add(f'(and (>= {label}.amount 0) (<= {label}.amount 2))')
    def apply(label,offset,answer):
        select=f'(select A {label}.amount)'
        add(f'(= {select} (bvadd ((_ int2bv 2) {label}.amount) (_ bv{offset} 2)))')
        add(f'(= (F {select}) {answer})')
    apply('part',step,'part.active')
    for record in q['premises'][:4]:
        _,(_,label,suffix),(_,v)=record[-1]
        add(f'(= {label}.{suffix} {str(v).lower()})')
    apply('peer',(step+(mode=='address'))&3,'(not peer.active)' if mode=='function' else 'peer.active')
    if mode in ('frame_error','store'):
        expr=[]
        for k in range(3):
            current=f'(select A {k})'
            value=current if mode=='frame_error' else f'(ite (= {k} part.amount) (_ bv2 2) {current})'
            expr.append(f'(= (select (store A part.amount (_ bv2 2)) {k}) {value})')
        add('(and '+' '.join(expr)+')')
    if mode=='option':
        seq='(seq.++ (seq.unit (select A part.amount)) (seq.unit (select A peer.amount)))'
        add(f'((_ is some) (ite (and (>= part.amount 0) (< part.amount (seq.len {seq}))) (some (seq.nth {seq} part.amount)) none))')
    if mode=='product':
        add('(<= (* part.amount peer.amount) 2)')
    if mode=='signed':
        add('(bvslt (select A peer.amount) (_ bv0 2))')
    terms.extend(('(_ BitVec 2)',f'(select A {k})') for k in range(3))
    terms.extend(('Bool',f'(F (_ bv{k} 2))') for k in range(4))
    lines.extend(f'(define-fun o{i} () {t} {expr})' for i,(t,expr) in enumerate(terms))
    lines.append('(check-sat)')
    if common:
        lines.append('(get-value (o0 o1 o2 o3 o4 o5 o6 o7 o8 o9 o10))')
    return '\n'.join(lines)+'\n'


def check_external(plan,row):
    assert row['exit']==0 and not row['stderr'] and row['wire']==expected(plan)
    text=row['stdout']
    if not plan[-1]:
        assert text=='unsat\n'
        return None
    assert text.startswith('sat\n')
    pairs=re.findall(r'\(o(\d+) (true|false|[012]|#b[01]{2})\)',text)
    assert [n for n,_ in pairs]==list(map(str,range(11)))
    assert text.split()==('sat ('+' '.join(f'(o{n} {v})' for n,v in pairs)+')').split()
    vals=[v=='true' if v in ('true','false') else int(v[2:],2) if v.startswith('#b') else int(v)
          for _,v in pairs]
    assert all(v.startswith('#b')==(4<=int(n)<=6) for n,v in pairs)
    index=rank(vals)
    assert (plan[-1]>>index)&1
    return index
