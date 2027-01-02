"""Rebuild the four staged packages, then check applicability independently."""
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from seed import HERE, assemble, assembly, execute

if not __debug__ or platform.machine() != 'x86_64':
    raise SystemExit('requires assertions and Linux x86-64')
BIN = Path(os.environ.get('LEAN','/workspace/.llmlang-tools/elan/toolchains/leanprover--lean4---v4.36.0/bin/lean')).resolve().parent
PLAN = json.loads((HERE/'protocol.json').read_text())
CASES = PLAN['cases']
CLOSURE = HERE.parent/'SMT-LRAT-CLEAN-SEED-01/Closure.lean'
GRID = HERE.parent/'SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/profile-crosswalk.json'
SOURCES = [HERE/p for p in PLAN['inputs'][:2]] + [HERE/'Compiler.lean']


def sha(data):
    return hashlib.sha256(data).hexdigest()


def digest(path):
    return sha(path.read_bytes())


def invoke(folder, *args, data=None, reject=False):
    p = subprocess.run(args, cwd=folder, capture_output=True, timeout=180, input=data,
                       env=dict(PATH=f'{BIN}:/usr/bin:/bin', LEAN_PATH='.', LC_ALL='C'))
    assert p.returncode == int(reject), (args, p.returncode, p.stdout[:800], p.stderr[:800])
    assert not p.stderr, p.stderr
    return p.stdout


def dependencies():
    paths = [Path('/usr/bin/'+x) for x in ['as','objcopy','ldd']] + [
        BIN/x for x in ['lean','leanchecker','leanexport','nanoda_bin']]
    paths.extend([Path(sys.executable).resolve(), Path(__import__('_ctypes').__file__)])
    libs = {}
    for p in paths:
        if p.name == 'ldd':
            continue
        result = subprocess.run(['/usr/bin/ldd',p], capture_output=True, timeout=180,
                                env={'LC_ALL':'C','PATH':'/usr/bin:/bin'})
        lines = (result.stdout+result.stderr).decode().splitlines()
        assert not result.returncode or 'not a dynamic executable' in ''.join(lines)
        assert 'not found' not in ''.join(lines)
        libs[p.name] = sorted({str(Path(x).resolve()) for line in lines
                               for x in line.split() if x.startswith('/')})
    return {'ldd':libs, 'files':{str(p):digest(p) for p in set(paths) |
                                {Path(x) for row in libs.values() for x in row}}}


def typed(rows):
    if any(type(i) is not int or abs(i) not in (1,2) for r in rows for i in r):
        raise ValueError('unsupported literal')
    return '[' + ','.join('['+','.join(f'({abs(i)-1},{str(i>0).lower()})'
                                      for i in r)+']' for r in rows)+']'


def source(codes, active):
    lines = ['import Compiler','open Sat Bootstrap','set_option maxRecDepth 4096']
    terms, actions = [], []
    for name, rows in list(CASES.items()) + [('selected', CASES[active])]:
        code = list(codes[active if name == 'selected' else name])
        lines.append(f'def f_{name} : DB 2 := {typed(rows)}')
        lines.append(f'def b_{name} : Bytes := {code}')
        terms.append(f'emit f_{name} = b_{name}')
        actions.append(f'  IO.println (emit f_{name}).toString')
    lines.append('theorem images : '+' ∧ '.join(terms)+' := by repeat first | constructor | rfl')
    lines += ['theorem selectedCorrect (answer : Option (Model 2)) :',
              '    checkBytes b_selected answer = true ↔ Correct f_selected answer := by',
              '  rw [← images.2.2.2.2.2.2, checker]']
    lines.append('def main : IO Unit := do')
    return '\n'.join(lines+actions)+'\n'


def independent(folder):
    roots = ['Bootstrap.search','Bootstrap.checker','images','selectedCorrect']
    raw = invoke(folder,'leanexport','Images','--',*roots)
    names, found, axioms = {0:''}, [], []
    for line in raw.splitlines():
        obj = json.loads(line)
        if 'in' in obj:
            part = obj.get('str') or obj['num']
            names[obj['in']] = (names[part['pre']]+'.'+str(part.get('str',part.get('num')))).lstrip('.')
        if 'axiom' in obj:
            axioms.append(names[obj['axiom']['name']])
        if 'thm' in obj and names[obj['thm']['name']] in roots:
            found.append(names[obj['thm']['name']])
    assert sorted(found)==sorted(roots)
    assert sorted(axioms)==sorted(json.loads((HERE/'policy.json').read_text())['permitted_axioms'])
    result = invoke(folder,'nanoda_bin',HERE/'policy.json',data=raw).decode()
    assert 'no typechecker errors' in result
    return dict(export=sha(raw), size=len(raw), roots=found, axioms=axioms, nanoda=result)


def build(folder, active, first):
    for p in SOURCES:
        shutil.copy(p,folder)
    codes = {key:assemble(folder,assembly(rows)) for key,rows in CASES.items()}
    text = source(codes,active)
    (folder/'Images.lean').write_text(text)
    modules = {}
    for mod in ['Search','CDCL','Compiler','Images']:
        msg = invoke(folder,'lean','-DwarningAsError=true','-o',mod+'.olean',mod+'.lean')
        replay = invoke(folder,'leanchecker','--verbose',mod)
        modules[mod] = dict(source=digest(folder/(mod+'.lean')), artifact=digest(folder/(mod+'.olean')),
                            output=msg.decode(), replay=replay.decode())
    proof = independent(folder)
    out = invoke(folder,'lean','--run','Images.lean').decode().splitlines()
    roster = list(codes)+[active]
    assert len(out)==len(roster)
    records = []
    for name,line in zip(roster,out,strict=True):
        emitted = bytes(json.loads(line))
        assert emitted==codes[name]
        records.append(dict(name=name, rows=CASES[name], asm=assembly(CASES[name]),
                            bytes=emitted.hex(), outputs=execute(emitted)))
    result = dict(modules=modules, proof=proof, records=records)
    if first:
        altered = dict(codes)
        altered['pair'] = assemble(folder,assembly([[1,1],[1,-2]]))
        assert altered['pair'] != codes['pair']
        (folder/'Wrong.lean').write_text(source(altered,active))
        failure = invoke(folder,'lean','Wrong.lean',reject=True).decode()
        assert 'error' in failure
        result['negative'] = dict(code=altered['pair'].hex(), outputs=execute(altered['pair']),
                                  rejection=failure)
        loaded = invoke(folder,'lean','--run',CLOSURE,'Images').decode().splitlines()
        files = {}
        lib = BIN.parent/'lib/lean'
        for name in sorted(set(loaded)-set(modules)):
            base = lib/name.replace('.','/')
            assert base.with_suffix('.olean').is_file()
            for p in sorted(base.parent.glob(base.name+'.olean*')):
                files[str(p.relative_to(lib))] = digest(p)
        result['imports'] = dict(names=sorted(loaded), count=len(files),
                                 sha256=sha(json.dumps(files,sort_keys=True).encode()))
    return result


def main():
    paths = [HERE/p for p in ['policy.json','protocol.json','seed.py','seed.s','check.py','audit.py']]
    report = dict(versions={name:invoke(HERE,name,'--version').decode().splitlines()[0]
                            for name in ['lean','as','objcopy']}, inputs={p.name:digest(p) for p in paths+[CLOSURE,GRID]+SOURCES},
                  tools=dependencies(), python=sys.version, profile=PLAN['profiles'], builds=[])
    for i,active in enumerate(['pair','pair','other','pair']):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            if i == 3:
                report['recovery'] = json.loads(invoke(folder,sys.executable,'-B',HERE/'seed.py'))
            report['builds'].append(build(folder,active,i==0))
    print(json.dumps(report,indent=2,sort_keys=True))


if __name__ == '__main__':
    main()
