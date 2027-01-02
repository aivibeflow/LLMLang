"""Check receipt identity, a separate signed-zero oracle and the CI boundary."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess

BASE = '153976c60f209f761da543f3a8b7e3e3760287f9'
DRAFT = 'b617cd30bd2c407cb17679585d8855d7b9f540eb'
ARCHIVE = 'research/formal-verification/RT-33/F80-COPYSIGN-CORRESPONDENCE-01'
SIGN = 1 << 79


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, required=True)
    parser.add_argument('receipt', type=Path)
    args = parser.parse_args()

    def git(*argv):
        return subprocess.check_output(['git', '-C', str(args.repo), *argv], timeout=30)

    receipt = json.loads(args.receipt.read_bytes())
    assert receipt['baseline'] == BASE
    listing = json.loads(git('show', f'{BASE}:{ARCHIVE}/raw/37/instructions-O3.json'))
    chunks = [bytes.fromhex(row['bytes']) for row in listing['instructions']]
    code = b''.join(chunks)
    claimed = receipt['result']
    assert [row['end'] - row['offset'] for row in claimed['decoded']] == [len(c) for c in chunks]
    assert len(code) == 72 and len(chunks) == 19
    assert all(row['linked_code_projection_sha256'] == sha256(code).hexdigest()
               for row in receipt['archived_seeds'])
    changed = b''.join(chunks[:3] + [chunks[3][:2] + bytes(4)] + chunks[4:])
    assert sha256(changed).hexdigest() == claimed['altered_bytes_sha256']
    assert changed[71:] == b'\xc3' and changed != code

    # Predicted purely from the source-visible word field relation, not from decoder output.
    zero_table = []
    for m, d in product((0, SIGN), repeat=2):
        zero_table.append((m, d, d, 0, bool(d), False))
    observed = []
    for row in claimed['signed_zero']:
        keys = ('magnitude', 'donor', 'expected', 'altered')
        assert row['expected'] == row['reference']
        observed.append(tuple(int.from_bytes(bytes.fromhex(row[k]), 'little') for k in keys)
                        + (row['strong_rejected'], row['zero_insensitive_rejected']))
    assert observed == zero_table
    assert claimed['grid_cases'] == (1 << 15) * 2 * 2
    assert claimed['altered_strong_rejections'] == (1 << 15) * 2
    assert claimed['altered_zero_insensitive_rejections'] == ((1 << 15) - 1) * 2
    assert claimed['positive_differences'] == 0
    assert receipt['mnemonic_independence']
    assert all(r['matches'] for r in receipt['pins'].values())
    paths = ('draft/src/server', 'draft/src/library', 'draft/build/server', '.github/workflows')
    diff = git('diff', '--name-only', BASE, DRAFT, '--', *paths)
    assert not diff
    for file, reference in {
        'rt13-optimization-research-replay.yml': 'RT-13/OPTIMIZATION-REPLAY-01/replay.sh',
        'rt01-t41-exact-replay.yml': 'RT-01/T41-HOSTED-REPLAY-01/replay.sh',
        'llmlang-server.yml': 'group: [authoring, numeric, abi, io, scheduling]',
    }.items():
        workflow = git('show', f'{BASE}:.github/workflows/{file}').decode()
        assert reference in workflow
        assert 'F80-OPTIMIZED-BYTE-DECODER-01' not in workflow
        assert 'F80-COPYSIGN-CORRESPONDENCE-01' not in workflow
    print(json.dumps({'checked': True, 'no_source_build_workflow_differences_from_comparison': list(paths),
                      'compared_draft': DRAFT, 'code_bytes': len(code), 'decoded_instructions': len(chunks),
                      'enforced_pins': len(receipt['pins']), 'zero_cases_independently_recomputed': len(observed),
                      'altered_rejection_counts': [65536, 65534],
                      'compared_workflows': ['RT13 archived optimization', 'T41 archived proof', 'numeric server']},
                     sort_keys=True))


if __name__ == '__main__':
    main()
