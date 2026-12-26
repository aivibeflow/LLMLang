"""Independently derive the expected calls from the archived transform instructions."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

PINS = {
    'first': '8318e1226e47c5c0a685b9260a76838558b328c5',
    'raw': '70f9e7fa3173c244b66410f65b5788ea48685911',
    'clean': '5d16e478d3f308d044f3879dcf10e0851ada9f67',
}


def require(value, reason):
    if not value:
        raise ValueError(reason)


def delta(payload):
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / 'input.a'
        archive.write_bytes(payload)
        members = subprocess.check_output(['ar', 't', archive], timeout=5).splitlines()
        require(members == [b'rtprobe.o'], 'wrong member')
        listing = subprocess.check_output(['objdump', '-dr', '-Mintel', '--no-show-raw-insn',
                                           archive], text=True, timeout=5)
    require('elf64-x86-64' in listing and listing.count('<transform>:') == 1,
            'transform definition')
    lines = listing.split('<transform>:')[1].strip().splitlines()
    ops = [re.sub(r'\s+', ' ', x.split(':', 1)[-1].strip()) for x in lines]
    if ops[:1] == ['endbr64']:
        ops.pop(0)
    require(ops[:4] == ['push rbp', 'mov rbp,rsp', 'mov DWORD PTR [rbp-0x4],edi',
                        'mov eax,DWORD PTR [rbp-0x4]'] and ops[5:] == ['pop rbp', 'ret'],
            'unsupported transform ' + repr(ops))
    require(re.fullmatch(r'add eax,0x[0-9a-f]+', ops[4]), 'unexpected arithmetic')
    return int(ops[4].split(',')[1], 16)


def unique(pairs):
    require(len(dict(pairs)) == len(pairs), 'duplicate key')
    return dict(pairs)


def expect():
    for name, oid in PINS.items():
        packed = subprocess.check_output(['git', 'show', oid])
        source = subprocess.check_output(['gzip', '-dc'], input=packed, timeout=10)
        doc = json.loads(source, object_pairs_hook=unique)
        require(doc['base'] == 'd1d19c4e8336fc9198ed859508c5dab35d874704', 'base')
        require(len(doc['rows']) == 10, 'row count')
        by_pair = {(x['phase'], x['role']): x for x in doc['rows']}
        edit = by_pair['edit', 'warm']
        for phase in ('prime', 'edit', 'repeat', 'replace', 'unoptimized'):
            for role in ('warm', 'fresh'):
                row = by_pair[phase, role]
                payload = bytes.fromhex(row['archive_hex'])
                inc = delta(payload)
                require(sha256(payload).hexdigest() == row['archive']['sha256'], 'digest')
                a, = row['sources']
                b, = edit['sources']
                yield dict(subject=[name, phase, role], archive=row['archive']['sha256'],
                           native=[inc - 13, inc, inc + 7], recorded=row['second'],
                           scalar=row['probe'], artifact=row['files']['artifact']['sha256'],
                           same_source=a['text'].encode() == b['text'].encode(),
                           same_response=edit['response'] == row['response'],
                           same_request=edit['request'] == row['request'])


def validate(actual, expected):
    require(json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True),
            'native evidence disagrees with reconstructed roster')


def controls(expected):
    for altered in (expected[1:], expected + expected[:1], expected[::-1]):
        try:
            validate(altered, expected)
        except ValueError:
            continue
        raise ValueError('roster mutation accepted')
    for key, value in [('archive', 'stale'), ('subject', ['wrong']), ('native', [0]),
                       ('recorded', 'wrong'), ('same_response', not expected[0]['same_response'])]:
        altered = deepcopy(expected)
        altered[0][key] = value
        try:
            validate(altered, expected)
        except ValueError:
            continue
        raise ValueError('mutation accepted ' + key)


def claims(rows):
    phase = {x['subject'][1]: x for x in rows if x['subject'][2] == 'warm'}
    edit, changed = phase['edit'], phase['replace']
    return {
        'A': all(x['native'][1] == (9 if x['subject'][1] in ('replace', 'unoptimized')
                                    else 1) for x in rows),
        'B': all(str(x['native'][2]) == x['recorded'] for x in rows),
        'C': all(x['scalar'] == dict(exit=0, stdout='41\n', stderr='') for x in rows),
        'D': all(rows[i]['native'] == rows[i+1]['native'] for i in range(0, 10, 2)),
        'E': changed['same_request'] and changed['same_response'] and changed['same_source']
             and changed['recorded'] != edit['recorded'],
        'F': changed['archive'] != edit['archive'] and changed['artifact'] != edit['artifact'],
        'G': all(phase[k]['archive'] == phase[prior]['archive']
                 for k, prior in [('edit', 'prime'), ('repeat', 'edit'), ('unoptimized', 'replace')])
    }


if __name__ == '__main__':
    if sys.argv[1:] == ['dev']:
        from run import development
        require(delta(development()) == 3, 'development oracle')
        controls([dict(same_response=True), dict(same_response=False)])
        print('development decoder and controls passed')
    elif len(sys.argv) == 3 and sys.argv[1] == 'registered':
        observed = [json.loads(x, object_pairs_hook=unique)
                    for x in Path(sys.argv[2]).read_bytes().splitlines()]
        predicted = list(expect())
        validate(observed, predicted)
        controls(predicted)
        for i in (0, 10, 20):
            print(json.dumps([predicted[i]['subject'][0], claims(predicted[i:i+10])]))
    else:
        raise SystemExit('use dev or registered FILE')
