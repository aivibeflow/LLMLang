"""Evidence validation used at every live publication and cache lookup."""
import json
import re
from interface import require, HEADER, VALUES


def check_model(db,m):
    require(len(m)==7 and sorted(abs(x) for x in m)==list(range(1,8)) and
            all(set(m).intersection(c) for c in db),'model')


def propagate(db,clause):
    fixed=set(-x for x in clause)
    while True:
        for c in db:
            if fixed.intersection(c):
                continue
            free=[x for x in c if -x not in fixed]
            if not free:
                return
            if len(free)==1:
                fixed.add(free[0])
                break
        else:
            raise ValueError('invalid RUP')


def validate(subject,log):
    stream=iter(log['io'])
    def send(s):
        require(next(stream)==['in',s],'request')
    def recv():
        tag,text=next(stream)
        require(tag=='out','response')
        return text
    def call(op,args,gate=False):
        nonlocal state
        send(' '.join([op,'analysis' if gate else 'none',str(len(args))]+
                      [str(x) for row in args for x in row+[0]]))
        ans=json.loads(recv())
        if gate:
            require(ans['pause']=='analysis' and ans['pid']==log['pid'],'paused')
            num=10 if subject['cancel']==subject['job'] else 12
            require(next(stream)==['signal',num],'signal')
            ans=json.loads(recv())
            require(ans['signal']==num and (ans['status']=='CANCELLED')==(num==10),'ack')
        require(ans['pid']==log['pid'],'PID')
        status=ans['status']
        if op=='push':
            state.append([args,[]])
        elif op=='pop':
            state.pop()
        elif status=='CANCELLED':
            require(not ans['model'],'cancel')
        else:
            db=[c for pair in state for group in pair for c in group]+args
            proof=[e[1:] for e in ans['events'] if e[0]==5]
            for c in proof:
                require(all(type(x) is int and 0<abs(x)<=7 for x in c),'proof literal')
                propagate(db,c)
                db.append(c)
            if status=='SAT':
                check_model(db,ans['model'])
            else:
                require(status=='UNSAT' and not ans['model'] and proof[-1:]==[[]],'empty')
            if not args:
                state[-1][1].extend(proof)
        require(state==ans['state'] and (op=='solve' or status=='OK'),'scope')
        return [status,ans['model']]
    answers=[]
    state=[]
    pending=[]
    if subject['solver']=='session':
        for op,xs in subject['commands']:
            if op=='assert':
                pending.append(xs)
                continue
            if pending:
                call('push',pending)
                pending=[]
            if op=='pop':
                call('pop',[])
            if op=='check':
                units=[[x] for x in xs]
                ans=call('solve',units,bool(subject['cancel']))
                answers.append(ans)
                if ans[0]=='CANCELLED':
                    answers.append(call('solve',units))
    else:
        for line in HEADER:
            send(line)
        state=[[]]
        for (op,xs),line in zip(subject['commands'],subject['wire'].splitlines()[8:-1],strict=True):
            send(line)
            if op=='assert':
                state[-1].append(xs)
            elif op=='push':
                state.append([])
            elif op=='pop':
                state.pop()
            else:
                status=recv()
                model=[]
                if status=='sat':
                    send(VALUES)
                    text=recv()
                    pairs=re.findall(r'\(x([1-7]) (true|false)\)',text)
                    require('('+' '.join(f'(x{i} {v})' for i,v in pairs)+')'==text,'values')
                    model=[int(i)*(1 if v=='true' else -1) for i,v in pairs]
                    check_model(sum(state,[])+[[x] for x in xs],model)
                elif status=='unknown':
                    send('(get-info :reason-unknown)')
                    reason=recv()
                    require(subject['budget'][1] and ('resource' in reason.lower() or
                            'rlimit' in reason.lower() or 'cancel' in reason.lower()),reason)
                else:
                    require(status=='unsat','status')
                answers.append([status.upper(),model])
        send('(exit)')
    require(next(stream,None) is None and log['exit']==0,'trailing evidence')
    return answers
