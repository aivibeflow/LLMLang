"""Sensitivity of the offline checker, with the stronger build checked separately."""
from copy import deepcopy
import gzip
import json
from statistics import median
import subprocess
import sys
from audit_integration import check
from roster import PIN


def controls(rows):
    result=[]
    def reject(reason,mutation):
        x=deepcopy(rows)
        mutation(x)
        try:
            check(x)
        except (AssertionError,KeyError,ValueError,IndexError,StopIteration):
            result.append(reason)
            return
        raise AssertionError(reason)
    reject('missing',lambda x:x.pop(1))
    reject('duplicate',lambda x:x.insert(1,x[1]))
    reject('reorder',lambda x:x.__setitem__(slice(1,3),x[2:0:-1]))
    reject('dropped assumption',lambda x:x[1]['cold']['value']['subject']['commands'][-1][1].clear())
    reject('hit origin',lambda x:x[1]['warm']['value']['subject']['source'].update(origin='other'))
    reject('wrong polarity',lambda x:x[1]['cold']['value']['subject']['source'].update(polarity='positive'))
    reject('solver substitution',lambda x:x[1]['cold']['value']['subject'].update(binary='external'))
    reject('isolated verdict',lambda x:x[3]['fresh'][0]['log']['io'][-2].__setitem__(1,'sat'))
    reject('lost cancellation',lambda x:x[49]['low']['value']['log']['io'].pop(4))
    reject('stale admission',lambda x:x[50]['old'].update(result='stored'))
    reject('wrong winner',lambda x:x[50]['db']['ledger'][0].__setitem__(1,x[50]['old']['key']))
    reject('no overlap',lambda x:x[50]['old']['times'].__setitem__(3,x[50]['old']['times'][2]))
    reject('second writer',lambda x:[v.update(result='stored') for v in x[58]['both']])
    print('rejected',result)


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    revs=('9e3bb2b35b58a4df4dd5627b1d60a0aa1af069af',PIN)
    trees=[subprocess.check_output(['git','rev-parse',r+':draft/src/server']).strip() for r in revs]
    assert trees[0]==trees[1]
    print('ordinary server source tree',trees[0].decode())
    for file in sys.argv[1:]:
        rows=list(map(json.loads,gzip.open(file)))
        if file==sys.argv[1]:
            check(rows)
            controls(rows)
        print(file,rows[-1])
        for engine in ('session','z3','cvc5'):
            cells=[x for x in rows[1:-1] if x['test']=='matrix' and x['job'].startswith(engine+'-')]
            deltas=[]
            for x in cells:
                def elapsed(key):
                    t=x[key]['times']
                    return t[3]-t[0]
                deltas.append((elapsed('cold')-elapsed('warm'))/1e6)
            assert len(deltas)==16
            print(engine,'warm faster',sum(d>0 for d in deltas),'median paired ms',round(median(deltas),3))
