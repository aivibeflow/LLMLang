"""Independent finite edit and state semantics, not the producer wire grammar."""
import json
from pathlib import Path

D=Path(__file__).resolve().parent
C=json.loads((D/'common.json').read_text())
OPER={'name':'rename_output','limit':'set_limit','format':'set_format','window':'set_window'}
def assess(reply,item):
    if not isinstance(reply,str) or reply.count('|')!=3: return ('shape',None)
    op,key,val,rev=reply.split('|')
    rule=C['catalog'].get(op)
    if rule is None or key!=rule['key'] or val not in rule['values']: return ('dependent',None)
    if rev!=item['revision']: return ('stale',None)
    actual=dict(item['state'])
    actual[key]=val
    expected=dict(item['state'])
    expected[item['key']]=item['value']
    if expected!=actual or key!=item['key'] or op!=OPER[item['key']]: return ('edit-refused',actual)
    return ('accepted',actual)
def known(item): return '|'.join([OPER[item['key']],item['key'],item['value'],item['revision']])
def controls(item):
    answer=known(item)
    assert assess(answer,item)[0]=='accepted'
    assert assess(answer.rsplit('|',1)[0]+'|'+item['stale'],item)[0]=='stale'
    op,key,val,rev=answer.split('|')
    wrong_key=next(x for x in OPER if x!=key)
    assert assess('|'.join([op,wrong_key,val,rev]),item)[0]=='dependent'
    wrong_val=next(x for x in C['catalog'][op]['values'] if x!=val)
    assert assess('|'.join([op,key,wrong_val,rev]),item)[0]=='edit-refused'
    return answer
