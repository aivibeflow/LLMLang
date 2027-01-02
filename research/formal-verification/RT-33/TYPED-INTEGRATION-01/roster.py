"""Independent signed input manifest. The claim is that x1 must hold."""
from itertools import product

PIN = '24d7c4f40ab8f71474a4c612d620f93cd7967720'
ENGINES = ('session','z3','cvc5')
ROUTES = ('typed','text')
BINS = {'z3':'1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c',
        'cvc5':'6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102',
        'session':'4c6941827184afa177b521c911b1046199542bd6d9460b8599ebdd61ab292a36'}


def source(kind):
    def force(x):
        return [[x,a*(x+1),b*(x+2)] for a,b in product([1,-1],repeat=2)]
    body=force(1)
    if kind=='edit':
        body=body[:-1]
    return dict(origin='other' if kind=='alias' else 'main',body=body,
                dependency=[[-7]+c for c in force(4)],goal=1,
                polarity='positive' if kind=='positive' else 'counterexample',
                binding='d2' if kind=='dependency' else 'd1')


def commands(kind):
    s=source(kind)
    q=-1 if s['polarity']=='counterexample' else 1
    if kind=='session':
        tail=[('check',()),('check',(q,)),('push',()),('assert',(7,)),
              ('check',()),('check',(-4,)),('push',()),('assert',(-4,)),
              ('check',()),('pop',()),('check',()),('pop',()),('check',(-4,)),
              ('check',(7,-7)),('check',(7,)),('check',(-7,-4))]
    elif kind=='cut':
        tail=[('check',())]
    elif kind=='scope':
        tail=[('push',()),('assert',(7,)),('check',(-4,)),('pop',())]
    else:
        tail=[('check',(q,7) if kind=='assumption' else (q,))]
    return [('assert',tuple(row)) for row in s['body']+s['dependency']]+tail


KINDS=('base','edit','alias','positive','dependency','assumption','scope','session')
