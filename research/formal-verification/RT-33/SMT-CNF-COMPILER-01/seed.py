"""Independent assembler path and finite semantic oracle. No Lean invocation."""
from pathlib import Path
from itertools import product
import ctypes
import mmap
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
INPUTS = list(product((0, 1), repeat=2))


def oracle(rows):
    return [int(all(any(bits[abs(i)-1] == (i > 0) for i in row)
                    for row in rows)) for bits in INPUTS]


def assembly(rows):
    lines = ['.text', 'mov $1, %eax']
    for row in rows:
        lines.append('xor %ecx, %ecx')
        for i in row:
            reg = {1: '%edi', 2: '%esi'}[abs(i)]
            lines.append(f'mov {reg}, %edx')
            if i < 0:
                lines.append('xor $1, %edx')
            lines.append('or %edx, %ecx')
        lines.append('and %ecx, %eax')
    return '\n'.join(lines + ['ret', ''])


def assemble(folder, source):
    (folder / 'model.s').write_text(source)
    for cmd in [['/usr/bin/as', '--64', '-o', 'model.o', 'model.s'],
                ['/usr/bin/objcopy', '-j', '.text', '-O', 'binary', 'model.o', 'model.bin']]:
        subprocess.run(cmd, cwd=folder, timeout=180, check=True, env={'LC_ALL': 'C'})
    return (folder / 'model.bin').read_bytes()


def execute(code):
    # Only called on locally assembled fixtures or byte-identical output.
    with mmap.mmap(-1, len(code), flags=mmap.MAP_PRIVATE | mmap.MAP_ANONYMOUS,
                   prot=mmap.PROT_READ | mmap.PROT_WRITE) as mem:
        mem.write(code)
        start = ctypes.addressof(ctypes.c_char.from_buffer(mem))
        protect = ctypes.CDLL(None, use_errno=True).mprotect
        protect.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int]
        if protect(start, len(code), mmap.PROT_READ | mmap.PROT_EXEC):
            raise OSError(ctypes.get_errno())
        bit = ctypes.c_uint32
        check = ctypes.CFUNCTYPE(bit, bit, bit)(start)
        return [check(*args) for args in INPUTS]


def recover():
    with tempfile.TemporaryDirectory() as tmp:
        code = assemble(Path(tmp), (HERE / 'seed.s').read_text())
        return {'bytes': code.hex(), 'outputs': execute(code)}


if __name__ == '__main__':
    import json
    print(json.dumps(recover()))
