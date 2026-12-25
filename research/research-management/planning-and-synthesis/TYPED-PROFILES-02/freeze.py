"""Generate the finite source roster and discriminators before observation."""
from copy import deepcopy
from itertools import product
import json

programs = []
for target, initial, grant, keep in product('ab', (0, 2), (False, True), (False, True)):
    # Family a has three independent senders. In b a producer reads back
    # after its credit, while another producer cancels before its debit.
    messages = [['a', 'p', 'credit', 2], ['b', 'q', 'debit', 3],
                ['x', 'r', 'cancel', target]]
    if target == 'b':
        messages = [messages[0], ['s','p','read',None], ['x','q','cancel',target], messages[1]]
    ops = sorted({m[2] for m in messages})
    programs.append(dict(target=target, initial=initial, grant=grant, keep=keep,
                         messages=messages, payload='value', mode='describe',
                         rights={op:'ledger' for op in ops}, row=ops,
                         scopes=[{'credit':['Status',1],'debit':['Status',1]},
                                 {'cancel':['Bool',1],'read':['Int',1]}],
                         body=[['move','root','account'],['borrow','account','view'],
                               ['observe','view'],['end','view'],['apply','account'],
                               ['finish','account']]))
mutants = {
    'immediate': ('mode','direct'),
    'foreign': ('rights.credit','other'),
    'hidden': ('row',['cancel','credit']),
    'live': ('body', [['borrow','root','view'],['apply','root'],['end','view'],['finish','root']]),
    'moved': ('body.4.1','root'),
    'leak': ('body', [['apply','root']]),
    'expired': ('body', [['borrow','root','view'],['end','view'],['observe','view'],
                         ['apply','root'],['finish','root']]),
    'alias': ('payload','local'),
    'sender': ('messages.0.1','q'),
    'unhandled': ('scopes.0',{'debit':['Status',1]}),
    'resumption': ('scopes.0.credit',['Status',2]),
    'result': ('scopes.1.cancel',['Int',1]),
    'wrong_type': ('messages.0.3',True),
    'duplicate': ('messages.1.0','a'),
    'positive_nested': ('scopes',[{}, {'credit':['Status',1],'debit':['Status',1]},
                                  {'read':['Int',1],'cancel':['Bool',1]}]),
    'two_reads': ('body',[['borrow','root','v'],['borrow','root','w'],['observe','v'],
                          ['observe','w'],['end','w'],['end','v'],['apply','root'],['finish','root']])
}
out = []
for i,p in enumerate(programs):
    out.append([i,'base',p])
    for name,(path,value) in mutants.items():
        q = deepcopy(p)
        node = q
        *prefix, key = path.split('.')
        for part in prefix:
            node = node[int(part) if part.isdigit() else part]
        node[int(key) if key.isdigit() else key] = value
        out.append([i,name,q])
print(json.dumps(out,separators=(',',':')))
