"""Synthetic, full-shape development test with one unrelated native call."""
from pathlib import Path
from tempfile import TemporaryDirectory
from design import HEAD, TABLES, roster
from run import produce
from check import reconstruct, controls, reference


with TemporaryDirectory() as tmp:
    directory = Path(tmp)
    for key, _, seed, _ in TABLES:
        kind = 0 if key == 'd' else 2 if key.startswith('m') else 1
        rows = [HEAD[kind]]
        for i, prefix in enumerate(roster(key, seed)):
            values = ([731 + i % 9, reference(True)], [50+i, 15+i//2, 37], [10+i%137])[kind]
            rows.append(','.join(map(str, [*prefix, *values])))
        (directory/key).write_text('\n'.join(rows)+'\n')
    controls(produce(directory), reconstruct(directory))
    path = directory / 'f37'
    path.write_text(path.read_text().replace('0,0,', '0,1,', 1))
    for implementation in (produce, reconstruct):
        try:
            implementation(directory)
        except ValueError:
            continue
        raise ValueError('malformed roster accepted')
    print('development tests passed')

from review import compare, reconcile, reports
assert compare([1, 0, 0, 125, 0, 0], ['1.25'], 10, [3])[0][-1]
assert not compare([1, 0, 0, 125, 0, 0], ['1.27'], 10, [3])[0][-1]
from collections import defaultdict
blank = defaultdict(lambda: [defaultdict(lambda: [0]*6)])
assert len(reconcile(blank, reports())) == 34
print('report schema passed on zero placeholders')
