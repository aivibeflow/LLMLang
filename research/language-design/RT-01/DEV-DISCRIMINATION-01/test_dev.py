"""Development only. Do not call registered generation or open private material."""
import json
import unittest
import runpy
from pathlib import Path

import custody
from independent import derive, audit
import payments
from review import score
from route import packets, probes


class Dev(unittest.TestCase):
    def test_export(self):
        rows = probes()
        self.assertEqual(len(rows),69)
        self.assertIn(rows[15]['anchor'].encode(), packets('T16')[0])
        self.assertNotIn(b'due_by', packets('T30')[0])

    def test_scratch(self):
        rt = Path(__file__).resolve().parents[1]
        for alias, path, name in [('allocate','T17-DISCOUNT-ALLOCATION-01','allocations'),
                                  ('convert','T18-CURRENCY-SETTLEMENT-01','oracle'),
                                  ('credit','T16-PARTIAL-REFUND-01','entitlement')]:
            setattr(payments,alias,runpy.run_path(str(rt / path / 'run.py'))[name])
        scratch = ([41,41],[2,2],1,3,4)
        self.assertNotIn(scratch,payments.CASES)
        for mode in ('none','position','line','increment'):
            raw = json.loads(json.dumps(payments.observed(scratch,mode)))
            self.assertEqual(raw,derive(scratch,mode))
        with self.assertRaises(ValueError):
            audit([])

    def test_admission(self):
        with self.assertRaises(ValueError):
            custody.check([],set())
        key = [{'card':'control','answer':'A'}]
        observation = dict(card='control',choice='A',starter='missing',reason='test',source='fixture')
        for stale in ([],[observation]*2,[dict(observation,card='stale')]):
            with self.assertRaises(ValueError):
                score(key,[observation],stale)
        changed = dict(observation,choice='B')
        self.assertEqual(score(key,[observation],[changed]),{'disputed':1})
        self.assertEqual(score(key,[changed],[changed]),{'contradicted':1})


if __name__ == '__main__':
    unittest.main()
