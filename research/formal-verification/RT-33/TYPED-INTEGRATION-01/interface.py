"""Closed research API. Neither route accepts a default solver or silent downgrade."""
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import re
import roster

HERE=Path(__file__).resolve().parent
SESSION=HERE.parent/'SAT-INCREMENTAL-01'
HEADER=['(set-logic QF_UF)']+[f'(declare-const x{i} Bool)' for i in range(1,8)]
VALUES='(get-value (x1 x2 x3 x4 x5 x6 x7))'
CAPS={'session':('model+rup','cancel'),'z3':('model+status','rlimit'),
      'cvc5':('model+status','rlimit')}


class Refusal(Exception):
    pass


def require(ok,label):
    if not ok:
        raise Refusal(label)


def digest(obj):
    return sha256(json.dumps(obj,sort_keys=True,separators=(',',':')).encode()).hexdigest()


def sha(path):
    return sha256(Path(path).read_bytes()).hexdigest()


@dataclass(frozen=True)
class Command:
    op: str
    args: tuple=()

    def text(self):
        require(type(self.args) is tuple and all(type(i) is int and 1<=abs(i)<=7 for i in self.args),'literal')
        words=' '.join('x'+str(i) if i>0 else f'(not x{-i})' for i in self.args)
        if self.op=='assert':
            require(bool(words) and len(set(map(abs,self.args)))==len(self.args),'clause')
            return '(assert '+(words if len(self.args)==1 else '(or '+words+')')+')'
        if self.op=='check':
            return '(check-sat-assuming ('+words+'))' if words else '(check-sat)'
        require(self.op in ('push','pop') and not words,'command')
        return '('+self.op+' 1)'


def encode(program):
    require(type(program) is tuple and all(type(c) is Command for c in program),'typed')
    depth=0
    lines=HEADER.copy()
    for c in program:
        depth+=(c.op=='push')-(c.op=='pop')
        require(depth>=0,'underflow')
        lines.append(c.text())
    require(depth==0 and any(c.op=='check' for c in program),'scope')
    return '\n'.join(lines+['(exit)',''])


def decode(wire):
    require(type(wire) is str and wire.isascii(),'wire')
    lines=wire.splitlines()
    require(lines[:8]==HEADER and lines[-1]=='(exit)','header')
    cmds=[]
    for line in lines[8:-1]:
        if line in ('(push 1)','(pop 1)','(check-sat)'):
            op=line[1:].split()[0]
            cmds.append(Command('check' if op=='check-sat)' else op))
        else:
            require(line.startswith(('(assert ','(check-sat-assuming (')),'command')
            args=tuple((-1 if neg else 1)*int(i) for neg,i in re.findall(r'(\(not )?x([1-7])',line))
            cmds.append(Command('assert' if line.startswith('(assert ') else 'check',args))
    require(encode(tuple(cmds))==wire,'canonical')
    return tuple(cmds)


@dataclass(frozen=True)
class Request:
    job: str
    rev: int
    kind: str
    route: str
    engine: str
    evidence: str
    program: object
    source: dict
    limit: int
    profile: str='bool7-v1'
    resource: int=0
    cancel: str=''


def request(job,rev,kind,route,engine):
    commands=tuple(Command(*p) for p in roster.commands(kind))
    wire=encode(commands)
    return Request(job,rev,kind,route,engine,CAPS[engine][0],
                   wire if route=='text' else commands,roster.source(kind),len(wire))


def negotiate(req):
    require(req.profile=='bool7-v1' and req.engine in CAPS and req.route in roster.ROUTES,'profile')
    evidence,option=CAPS[req.engine]
    require(req.evidence==evidence,'evidence')
    require(type(req.resource) is int and req.resource in (0,1) and
            (not req.resource or option=='rlimit'),'resource')
    require(not req.cancel or option=='cancel' and req.kind=='cut','cancel')
    cmds=decode(req.program) if req.route=='text' else req.program
    wire=encode(cmds)
    require(type(req.limit) is int and len(wire)<=req.limit,'bytes')
    require(req.kind in (*roster.KINDS,'cut') and req.source==roster.source(req.kind)
            and cmds==tuple(Command(*r) for r in roster.commands(req.kind)),'subject')
    require(decode(wire)==cmds,'roundtrip')
    return cmds,wire


def identity(req,cmds,wire):
    return dict(job=req.job,revision=req.rev,kind=req.kind,route=req.route,source=req.source,
                profile=req.profile,solver=req.engine,binary=roster.BINS[req.engine],wire=wire,
                commands=[[c.op,list(c.args)] for c in cmds],policy=req.evidence,
                budget=[req.limit,req.resource],cancel=req.cancel,
                algorithm=sha(HERE/'execute.py'),checker=sha(HERE/'admission.py'),
                adapter=sha(HERE/'interface.py'),cache=sha(HERE/'store.py'),base=roster.PIN)
