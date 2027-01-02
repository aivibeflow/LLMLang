"""Frozen signed-CNF commands. Only CANCEL and CONTINUE request a signal."""
from itertools import product


def sessions():
    for i in range(8):
        def gadget(x):
            return [[x, a*(x+1), b*(x+2)] for a,b in product((1,-1),repeat=2)]
        def transform(c):
            return [(-v if i&1 and abs(v) in (2,6) else v) for v in (c[::-1] if i&2 else c)]
        def db(rows):
            return [transform(c) for c in (rows[::-1] if i&4 else rows)]
        base = db(gadget(1)+[[-7]+c for c in gadget(4)])
        ops = []
        def query(*args, cut='none', action='RUN'):
            ops.append(['solve',list(args),cut,action])
        def triplet(*args,cut='analysis'):
            query(*args,cut=cut,action='CANCEL')
            query(*args,cut=cut,action='CONTINUE')
            query(*args)
        triplet()
        query(-1)
        query(7,-7)
        triplet(7)
        triplet(7,-4)
        triplet(7,cut='discharge')
        query(-7,-4)
        ops.append(['push',[[7]],'none','RUN'])
        triplet()
        query(-4)
        ops.append(['push',[[-4]],'none','RUN'])
        query()
        ops.append(['pop',[],'pop','CANCEL'])
        query()
        ops.append(['pop',[],'pop','CONTINUE'])
        query()
        ops.append(['pop',[],'pop','CANCEL'])
        query(-4)
        ops.append(['pop',[],'pop','CONTINUE'])
        query(-4)
        ops.append(['push',[[-7],[-4]],'none','RUN'])
        query()
        ops.append(['pop',[],'none','RUN'])
        query()
        yield i,7,base,ops
