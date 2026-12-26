"""Produce both complete local covers, a decision and a separate Z3 comparison."""
import gzip
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import time

from derive import derive, digest, solve
import roster


def smt(node,env=None):
    if type(node)==str:
        return node
    op,*args=node
    if op=='path':
        return '.'.join(args)
    if op in ('int','bool'):
        return str(args[0]).lower()
    if op=='word':
        return f'(_ bv{args[0]} 2)'
    if op=='bound':
        return str(env[args[0]])
    if op=='forall3':
        return '(and '+' '.join(smt(args[1],{args[0]:i}) for i in range(3))+')'
    vs=[smt(a,env) for a in args]
    if op=='call':
        return '('+' '.join(vs)+')'
    if op=='pair':
        return '(seq.++ '+' '.join('(seq.unit '+v+')' for v in vs)+')'
    if op=='at':
        seq,k=vs
        return f'(ite (and (>= {k} 0) (< {k} (seq.len {seq}))) (some (seq.nth {seq} {k})) none)'
    symbol={'eq':'=','ge':'>=','le':'<=','and':'and','not':'not','mul':'*','pack':'(_ int2bv 2)',
            'add2':'bvadd','read':'select','store':'store','ite':'ite','isSome':'(_ is some)','slt':'bvslt'}[op]
    return '('+symbol+' '+' '.join(vs)+')'


def wire(query,programs,model):
    lines=['(set-option :produce-models true)',
           '(declare-datatypes ((Opt 0)) (((none) (some (value (_ BitVec 2))))))',
           '(declare-const A (Array Int (_ BitVec 2)))','(declare-fun F ((_ BitVec 2)) Bool)']
    terms=[]
    for name,index,ty in query['slots']:
        if index is None:
            sort='Int' if ty=='I64' else 'Bool'
            lines.append(f'(declare-const {name} {sort})')
            terms.append(name)
        elif name=='A':
            terms.append(f'(select A {index})')
        else:
            terms.append(f'(F (_ bv{index} 2))')
    for exprs,_ in programs:
        lines.extend('(assert '+smt(node)+')' for node in exprs)
    names=[]
    for i,((_,_,ty),term) in enumerate(zip(query['slots'],terms,strict=True)):
        n=f'o{i}'
        names.append(n)
        sort={'Bool':'Bool','BV2':'(_ BitVec 2)','I64':'Int'}[ty]
        lines.append(f'(define-fun {n} () {sort} {term})')
    lines.append('(check-sat)')
    if model:
        lines.append('(get-value ('+' '.join(names)+'))')
    return '\n'.join(lines)+'\n'


def main(exe,source,target):
    start=time.perf_counter_ns()
    meta,*native=map(json.loads,gzip.open(source))
    assert sha256(Path(exe).read_bytes()).hexdigest()==meta['solver']
    with gzip.open(target,'xt') as out:
        def emit(**kw):
            print(json.dumps(kw,separators=(',',':')),file=out)
        emit(protocol=meta['protocol'],ordinary=sha256(Path(source).read_bytes()).hexdigest(),
             modules={f:sha256(Path(__file__).with_name(f).read_bytes()).hexdigest()
                      for f in ('derive.py','collect.py','roster.py')})
        for record in native:
            if record['case'] in ('sort','limit'):
                continue
            for step in roster.STEPS:
                for mode in roster.MODES:
                    t=time.perf_counter_ns()
                    query,programs=derive(record,step,mode)
                    covers,witness=solve(query,programs)
                    elapsed=time.perf_counter_ns()-t
                    formula=wire(query,programs,witness is not None)
                    t=time.perf_counter_ns()
                    result=subprocess.run([exe,'-in','-smt2'],input=formula,text=True,
                                          capture_output=True,timeout=10)
                    spent=time.perf_counter_ns()-t
                    status='SAT' if witness else 'UNSAT'
                    emit(query=query,subject=digest([query,status]),status=status,
                         covers=covers,model=witness,excluded=None if witness else covers[0],
                         wire=formula,stdout=result.stdout,stderr=result.stderr,exit=result.returncode,
                         ns=elapsed,external_ns=spent)
            print(record['case'],flush=True)
        emit(ns=time.perf_counter_ns()-start)


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    main(*sys.argv[1:])
