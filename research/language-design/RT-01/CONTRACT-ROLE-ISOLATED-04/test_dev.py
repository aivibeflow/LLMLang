"""Unit controls on published keys only. No trials or simulated model traces."""
import json
import unittest

from assess import inventory, unique, verdict
from controls import FAMILIES, ORACLE
from packets import HERE


class Controls(unittest.TestCase):
    def test_keys(self):
        oracle = json.loads(ORACLE.read_bytes())['cohorts']
        for row in json.loads((HERE / 'roster.json').read_bytes())[2:]:
            task = row['task']
            n = int(task[1:])
            units = inventory(task, row['rules'])
            if n % 2:
                cohort = oracle[FAMILIES[(n-56)//2]]
                expected = {k: 'clean' if v.startswith('aligned') else 'fault'
                            for k,v in cohort['supplied_clauses'].items()}
                self.assertEqual(expected, {k:v for k,v in units.items() if k.startswith('C')})
            labels = {k: [v, 'unit control'] for k,v in units.items()}
            self.assertEqual(verdict(units, [labels, labels], True)['accepted'], 1)
            self.assertEqual(verdict(units, [labels, labels], False)['accepted'], 0)
            changed = dict(labels, body=['unknown', 'omission'])
            self.assertEqual(verdict(units, [labels, changed], True)['accepted'], 0)
            with self.assertRaises(ValueError):
                verdict(units, [labels, {}], True)

    def test_duplicate(self):
        with self.assertRaises(ValueError):
            unique([('C1', 0), ('C1', 1)])


if __name__ == '__main__':
    unittest.main()
