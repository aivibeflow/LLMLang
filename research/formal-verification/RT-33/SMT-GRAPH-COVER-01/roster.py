"""Frozen typed state requests and extension expressions, before observation."""
BASE='ac4a5b4170b7c2a13bd58ad1311ccafa084020fd'
# Root fixes (part.amount, part.active, peer.amount, peer.active).
CASES={'zero':(0,False,0,False),'one':(1,True,1,True),'two':(2,True,2,True),
       'distinct':(0,False,1,True),'reverse':(2,True,0,False),
       'bad_part':(0,True,2,True),'bad_peer':(2,True,0,True),
       'limit':(0,False,0,False),'sort':(0,0,0,False)}
STEPS=(0,3)
MODES=('match','address','function','store','frame_error','option','product','signed')


def operations(shared,name):
    ops=shared.operations('relax_numeric')
    fields=[]
    predicates=[]
    for i,label in enumerate(('part','peer')):
        for j,(field,sort) in enumerate((('amount','I64'),('active','Bool'))):
            fields.append(([label,field],sort))
            predicates.append(shared.binary('eq',shared.field([label],field),
                                            shared.literal(CASES[name][2*i+j])))
    ops[3]=shared.contract('root_rule',fields,predicates)
    child=ops[5]['fields'][0]
    ops[5]['fields'].append(dict(child,name='peer'))
    return ops


def extension(step,mode):
    """Separate finite graph. Field leaves resolve in the ordinary graph."""
    arms=[]
    for pos,child in enumerate(('part','peer')):
        i=['path',child,'amount']
        b=['path',child,'active']
        w=['read','A',i]
        plus=(step+int(pos==1 and mode=='address'))%4
        flag=['not',b] if pos and mode=='function' else b
        arms.append([['eq',w,['add2',['pack',i],['word',plus]]],
                     ['eq',['call','F',w],flag]])
    i=['path','part','amount']
    j=['path','peer','amount']
    updated=['store','A',i,['word',2]]
    if mode in ('store','frame_error'):
        # Full index sort, with a bound variable distinct from state fields.
        k=['bound','k']
        after=['read',updated,k]
        expected=['read','A',k]
        if mode=='store':
            expected=['ite',['eq',k,i],['word',2],expected]
        arms[1].append(['forall3','k',['eq',after,expected]])
    if mode=='option':
        seq=['pair',['read','A',i],['read','A',j]]
        arms[1].append(['isSome',['at',seq,i]])
    if mode=='product':
        arms[1].append(['le',['mul',i,j],['int',2]])
    if mode=='signed':
        arms[1].append(['slt',['read','A',j],['word',0]])
    return dict(symbols={'A':'Array3Word2','F':'Word2ToBool'},arms=arms)
