"""Challenge exact ordered evidence, including a verdict flip without query edits."""
from copy import deepcopy
from unittest.mock import patch
import verify

data = verify.audit.read('stock.gz')
qualification = verify.audit.read('stock.qualification.gz')


def challenge(change):
    altered = deepcopy(data)
    change(altered['pairs'])
    with patch.object(verify.audit, 'read', side_effect=[altered, qualification]):
        try:
            verify.ordinary('stock')
        except (AssertionError, ValueError, KeyError):
            return
    raise RuntimeError('admitted altered ordinary batch')


def stale(pairs):
    for phase in ('cold', 'warm'):
        pairs[0]['positive'][phase]['request']['expected_revision'] += 1


def flip(pairs):
    verify.audit.report(pairs[0]['positive']['warm'])[1]['status'] = 'REJECTED'


challenge(lambda pairs: pairs.pop())
challenge(lambda pairs: pairs.__setitem__(1, pairs[0]))
challenge(stale)
challenge(lambda pairs: pairs[0].__setitem__('positive', pairs[0]['negative']))
challenge(flip)
print('Refused omission, duplicate, stale revision, wrong subject and flipped verdict.')
