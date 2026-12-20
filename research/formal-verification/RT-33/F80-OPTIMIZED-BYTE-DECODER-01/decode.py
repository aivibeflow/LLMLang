"""Bounded F80 byte interpreter (no disassembler or historical runner imports)."""

import argparse
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess

MASK = (1 << 64) - 1
HIGH = 1 << 63
SIGN = 0x8000
BASE = ((16, 32, 48), (64, 112, 160))
EXPECTED_TRACE = (
    ('read', 'magnitude', 8, 2), ('read', 'donor', 8, 2),
    ('read', 'magnitude', 0, 8), ('write', 'result', 0, 8), ('write', 'result', 8, 2),
)


def digest(data):
    return sha256(data).hexdigest()


def insist(condition, reason):
    if not condition:
        raise ValueError(reason)


def decode(data):
    pos = 0
    instructions = []

    def take(size=1):
        nonlocal pos
        start = pos
        pos += size
        insist(pos <= len(data), 'truncated instruction')
        return int.from_bytes(data[start:pos], 'little')

    while pos < len(data):
        start = pos
        op = take()
        word, rex = op == 0x66, False
        if word:
            op = take()
        if op in (0x40, 0x48):
            insist(not word, 'combined prefixes outside profile')
            rex = op
            op = take()
        wide = rex == 0x48

        def operands(mode_expected):
            modrm = take()
            mode, reg, rm = modrm >> 6, (modrm >> 3) & 7, modrm & 7
            insist(mode in mode_expected, f'unsupported addressing at {start}')
            disp = 0
            if mode != 3:
                insist(rm not in (4, 5), f'SIB/RIP or special base at {start}')
                if mode == 1:
                    raw = take()
                    disp = raw - (256 if raw >= 128 else 0)
            return (mode, reg, rm, disp)

        width = 8 if wide else 2 if word else 4
        if op == 0x0f:
            op2 = take()
            if op2 == 0xb7 and not word and not rex:
                _, reg, rm, disp = operands((0, 1))
                ins = ('load', 2, reg, rm, disp, 4)
            elif op2 in (0x95, 0x99) and not wide and not word:
                _, ext, rm, _ = operands((3,))
                insist(ext == 0 and (rex or rm < 4), 'unsupported byte register')
                ins = ('set', 'nz' if op2 == 0x95 else 'ns', rm)
            elif op2 == 0x45 and not word and rex in (False, 0x48):
                _, reg, rm, _ = operands((3,))
                ins = ('cmov', width, reg, rm)
            else:
                raise ValueError(f'unsupported 0f opcode at {start}')
        elif op in (0x25, 0x81) and not word and not rex:
            reg = 0
            if op == 0x81:
                _, ext, reg, _ = operands((3,))
                insist(ext == 4, 'unsupported 81 extension')
            ins = ('and', 4, reg, take(4))
        elif op in (0x09, 0x85) and not word and rex in (False, 0x48):
            _, reg, rm, _ = operands((3,))
            ins = ('or' if op == 0x09 else 'test', width, rm, reg)
        elif op == 0x30 and rex == 0x40 and not word:
            _, reg, rm, _ = operands((3,))
            ins = ('xor', 1, rm, reg)
        elif op == 0x8b and wide and not word:
            _, reg, rm, disp = operands((0, 1))
            ins = ('load', 8, reg, rm, disp, 8)
        elif 0xb8 <= op <= 0xbf and not word and rex in (False, 0x48):
            ins = ('const', width, op - 0xb8, take(width))
        elif op == 0x89 and (wide or word):
            mode, reg, rm, disp = operands((0, 1, 3))
            ins = ('copy', width, rm, reg) if mode == 3 else ('store', width, rm, reg, disp)
        elif op == 0xc3 and not word and not rex:
            insist(pos == len(data), 'bytes after return')
            ins = ('ret',)
        else:
            raise ValueError(f'unsupported opcode {op:02x} at {start}')
        instructions.append((start, pos, ins))
    insist(instructions and instructions[-1][2] == ('ret',), 'no return')
    return instructions


def execute(program, magnitude, donor, addresses=BASE[0], pad=0xa5):
    result, mp, dp = addresses
    regs = [None, None, dp, None, None, None, mp, result]
    segments = (('result', result, bytearray([pad] * 10)), ('magnitude', mp, magnitude), ('donor', dp, donor))
    zf = sf = None
    trace = []

    def read(reg, width):
        value = regs[reg]
        insist(value is not None, f'unspecified register {reg}')
        return value & ((1 << (8 * width)) - 1)

    def write(reg, width, value):
        mask = (1 << (8 * width)) - 1
        # 32-bit destination zero-extends; 8/16-bit destination preserves upper bits.
        regs[reg] = (value & mask) | (0 if width >= 4 else read(reg, 8) & (MASK ^ mask))

    def memory(address, size, write_value=None):
        for name, base, buf in segments:
            if 0 <= address - base <= len(buf) - size:
                off = address - base
                if write_value is None:
                    trace.append(('read', name, off, size))
                    return int.from_bytes(buf[off:off + size], 'little')
                insist(name == 'result', 'input write')
                trace.append(('write', name, off, size))
                buf[off:off + size] = write_value.to_bytes(size, 'little')
                return None
        raise ValueError('out-of-scope memory operation')

    for _, _, ins in program:
        kind, *args = ins
        if kind in ('and', 'or', 'xor', 'test'):
            width, dst, operand = args
            left = read(dst, width)
            right = operand if kind == 'and' else read(operand, width)
            value = (left & right if kind in ('and', 'test') else
                     left | right if kind == 'or' else left ^ right)
            zf = value == 0
            sf = bool(value & (1 << (8 * width - 1)))
            if kind != 'test':
                write(dst, width, value)
        elif kind == 'load':
            width, dst, base, disp, target_width = args
            write(dst, target_width, memory(read(base, 8) + disp, width))
        elif kind == 'store':
            width, base, src, disp = args
            memory(read(base, 8) + disp, width, read(src, width))
        elif kind in ('const', 'copy'):
            width, dst, src = args
            write(dst, width, src if kind == 'const' else read(src, width))
        elif kind == 'set':
            which, dst = args
            flag = zf if which == 'nz' else sf
            insist(flag is not None, 'test of undefined flag')
            write(dst, 1, int(not flag))
        elif kind == 'cmov':
            width, dst, src = args
            insist(zf is not None, 'move on undefined flag')
            if not zf:
                write(dst, width, read(src, width))
        elif kind == 'ret':
            insist(read(0, 8) == result, 'wrong ABI return pointer')
            insist(tuple(trace) == EXPECTED_TRACE, 'wrong ABI memory trace')
            return bytes(segments[0][2])
    raise ValueError('fell through symbol')


def pack(exp_sign, payload):
    return payload.to_bytes(8, 'little') + exp_sign.to_bytes(2, 'little')


def oracle(magnitude, donor):
    # Bytes 0–8 and seven bits of byte 9 are magnitude; donor contributes one bit.
    return magnitude[:9] + bytes([(magnitude[9] % 128) + (128 if donor[9] >= 128 else 0)])


def forget_zero_sign(word):
    return bytes(10) if not any(word[:9]) and word[9] in (0, 128) else word


def git_blob(repo, ref, path):
    return subprocess.check_output(['git', '-C', str(repo), 'show', f'{ref}:{path}'], timeout=20)


def archive(repo, plan, seed, zero_cases):
    base = plan['baseline']
    start = f"{plan['historical_archive']}/raw/{seed}"
    record = json.loads(git_blob(repo, base, start + '.json'))['ordinary']
    chosen, = (row for row in record['artifacts'] if row['level'] == 3)
    reference, = (row for row in record['authoring'] if row['label'] == 'f80_sign_copy')
    function, = (row for row in reference['ops'] if row['op'] == 'put_function')
    impl = reference['identities']['copy_sign']
    subject = record['stored_subject']
    insist(impl == subject['implHash'] and impl in chosen['export'], 'wrong linked subject identity')
    insist(function['canonical_body'] == subject['canonicalBody'], 'wrong exact source body')
    insist(record['snapshot'] and function['signature'] == '(magnitude: F80, sign: F80) -> F80',
           'wrong verified signature or missing publication')
    doc = git_blob(repo, base, start + '/' + chosen['instruction_file'])
    stream = decompress(git_blob(repo, base, start + '/' + chosen['output_file']))
    insist(digest(doc) == chosen['instruction_digest'], 'changed instruction receipt')
    insist(digest(stream) == chosen['output_sha256'] and len(stream) == 131472 * 10, 'changed native stream')
    listing = json.loads(doc)
    symbol, = listing['symbols']
    insist(chosen['export'] in symbol, 'wrong selected symbol')
    rows = listing['instructions']
    data = b''.join(bytes.fromhex(row['bytes']) for row in rows)
    program = decode(data)
    insist([i[0] for i in program] == [r['offset'] for r in rows] and len(data) == 72, 'incorrect boundaries')
    for idx, (mag, donor) in enumerate(zero_cases):
        i, j = divmod(idx, 2)
        offset = (131072 + i * 20 + j) * 10
        want = oracle(mag, donor)
        insist(stream[offset:offset+10] == want == execute(program, mag, donor), 'signed-zero archive mismatch')
    return data, {
        'seed': seed, 'implementation': impl, 'snapshot': record['snapshot'],
        'artifact_sha256': chosen['artifact_sha256'], 'reader_sha256': chosen['reader_sha256'],
        'instruction_receipt_sha256': digest(doc), 'linked_code_projection_sha256': digest(data),
        'source_body_sha256': digest(function['canonical_body'].encode()), 'native_stream_sha256': digest(stream),
        'zero_rows_checked': 4,
    }


def controls(data, zero_cases):
    program = decode(data)
    changed = data[:15] + bytes(4) + data[19:]
    insist(changed != data and digest(changed) != digest(data), 'mutation did not change association')
    altered = decode(changed)
    try:
        decode(data[:71] + b'\xcc')
    except ValueError as exc:
        unsupported = str(exc)
        insist('unsupported opcode cc at 71' == unsupported, 'wrong rejection')
    else:
        raise ValueError('unsupported opcode was accepted')
    count = positive = weak = 0
    zero_rows = []
    for magnitude, donor in zero_cases:
        want = oracle(magnitude, donor)
        got = execute(program, magnitude, donor, BASE[1], pad=0x51)
        bad = execute(altered, magnitude, donor, BASE[1], pad=0x51)
        insist(got == want, 'positive alternate memory layout mismatch')
        zero_rows.append({'magnitude': magnitude.hex(), 'donor': donor.hex(),
                          'expected': want.hex(), 'reference': got.hex(), 'altered': bad.hex(),
                          'strong_rejected': bad != want,
                          'zero_insensitive_rejected': forget_zero_sign(bad) != forget_zero_sign(want)})
    for exponent, mag_sign, donor_sign in product(range(SIGN), (0, SIGN), (0, SIGN)):
        magnitude = pack(exponent | mag_sign, (HIGH | 0x35) if exponent else 0)
        donor = pack(donor_sign, 0)
        want = oracle(magnitude, donor)
        insist(execute(program, magnitude, donor) == want, 'positive grid mismatch')
        bad = execute(altered, magnitude, donor)
        positive += bad != want
        weak += forget_zero_sign(bad) != forget_zero_sign(want)
        count += 1
    insist((count, positive, weak) == (131072, 65536, 65534), 'altered grid outcomes')
    insist(sum(r['strong_rejected'] for r in zero_rows) == 2 and
           sum(r['zero_insensitive_rejected'] for r in zero_rows) == 0, 'altered zero outcomes')
    return {'signed_zero': zero_rows, 'grid_cases': count, 'positive_differences': 0,
            'altered_strong_rejections': positive, 'altered_zero_insensitive_rejections': weak,
            'altered_bytes_sha256': digest(changed), 'unsupported_opcode': unsupported,
            'decoded': [{'offset': start, 'end': end, 'semantics': ins} for start, end, ins in program]}


def code_projection(listing):
    return b''.join(bytes.fromhex(row['bytes']) for row in listing['instructions'])


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--repo', type=Path, required=True)
    ap.add_argument('--protocol', type=Path, required=True)
    args = ap.parse_args()
    plan = json.loads(args.protocol.read_bytes())
    z = (pack(0, 0), pack(SIGN, 0))
    zero_cases = tuple(product(z, repeat=2))
    original = json.loads(git_blob(args.repo, plan['baseline'], plan['historical_archive'] + '/protocol.json'))
    pins = {}
    for path, wanted in sorted(original['inputs'].items()):
        got = digest(git_blob(args.repo, plan['baseline'], path))
        pins[path] = {'recorded': wanted, 'main': got, 'matches': got == wanted}
    data, first = archive(args.repo, plan, 37, zero_cases)
    other, second = archive(args.repo, plan, 91, zero_cases)
    insist(data == other, 'archive seeds disagree on the selected bytes')
    raw = (plan['historical_archive'] + '/raw/37/instructions-O3.json')
    listing = json.loads(git_blob(args.repo, plan['baseline'], raw))
    for row in listing['instructions']:
        row['operation'] = 'not an instruction'
    insist(decode(code_projection(listing)) == decode(data), 'decoder depends on mnemonic prose')
    print(json.dumps({'baseline': plan['baseline'], 'pins': pins, 'archived_seeds': [first, second],
                      'assumed_abi_memory_trace': EXPECTED_TRACE, 'result': controls(data, zero_cases),
                      'mnemonic_independence': True}, indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
