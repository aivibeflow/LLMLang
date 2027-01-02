"""Collect only after confirming publication of the protocol SHA."""
from contextlib import ExitStack
import fcntl
import hashlib
import json
import os
import socket
from pathlib import Path
import shutil
import signal
import struct
import subprocess
import sys
import termios
from time import monotonic_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / 'plan.json').read_bytes())
MANIFEST = 'draft/build/read-executor/Cargo.toml'


def digest(path):
    with open(path, 'rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def command(data, args, timeout):
    row = dict(argv=list(map(str, args)))
    data['commands'].append(row)
    start = monotonic_ns()
    try:
        p = subprocess.run(args, text=True, capture_output=True, timeout=timeout, cwd=ROOT)
        row.update(exit=p.returncode, stdout=p.stdout, stderr=p.stderr)
        p.check_returncode()
        return p.stdout.strip()
    finally:
        row['elapsed_ns'] = monotonic_ns() - start


def build(data, out):
    target = out / 'target'
    command(data, ['cargo', 'build', '--locked', '--offline', '--release', '--manifest-path',
                   MANIFEST, '--target-dir', target], 180)
    library = target / 'release/libllmlang_read_executor.rlib'
    obj = out / 'observe.o'
    command(data, ['cc', '-std=c11', '-O2', '-Wall', '-Werror', '-c', HERE / 'observe.c', '-o', obj], 30)
    files = [library, obj]
    for mode in ('plain', 'probed'):
        args = ['rustc', '--edition=2021', '-O', HERE / 'client.rs', '--extern',
                f'llmlang_read_executor={library}', '-o', out / mode]
        if mode == 'probed':
            args += ['--cfg', 'probe', '-C', f'link-arg={obj}', '-C', 'link-arg=-Wl,--wrap=read,--wrap=clock_gettime,--wrap=mincore']
        command(data, args, 90)
        files.append(out / mode)
    data['artifacts'] = {str(p): digest(p) for p in files}


def queued(fd):
    return struct.unpack('i', fcntl.ioctl(fd, termios.FIONREAD, bytes(4)))[0]


def expired(*_):
    raise TimeoutError('trial exceeded 30 seconds')


def trial(row, out):
    mode, arm = row['case']
    with ExitStack() as stack:
        ends = [socket.socketpair() for _ in range(3)]
        for pair in ends:
            for endpoint in pair:
                stack.enter_context(endpoint)
        fds = [pair[0].fileno() for pair in ends]
        row['sockets'] = [os.fstat(f).st_ino for f in fds]
        source = (ROOT / PLAN['source']).read_bytes()
        payload = [source[i:i+n] for i,n in PLAN['slices']]
        row['prefill'] = ends[2][1].send(payload[2])
        argv = row['argv'] = [str(out / mode), *map(str, fds), arm]
        with subprocess.Popen(argv, pass_fds=fds, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as process:
            row['pid'] = process.pid
            signal.alarm(30)
            try:
                for line in process.stdout:
                    text = line.decode().rstrip('\n')
                    item = dict(raw=text)
                    row['events'].append(item)
                    if text.startswith('barrier '):
                        item['queued'] = [queued(f) for f in fds]
                        index = {'barrier C': 1, 'barrier A': 0}[text]
                        item['write'] = ends[index][1].send(payload[index])
                        process.stdin.write(b'next\n')
                        process.stdin.flush()
                row['exit'] = process.wait()
                row['after'] = [queued(f) for f in fds]
            finally:
                signal.alarm(0)
                if process.poll() is None:
                    process.kill()
                row['exit'] = process.wait()
                row['stderr'] = process.stderr.read().decode(errors='replace')
            if row['exit']:
                raise RuntimeError('failed client')


def main():
    pin, path = sys.argv[1:]
    out = Path(path).resolve()
    if not __debug__ or out.is_relative_to(ROOT):
        raise SystemExit('require assertions and a new directory outside checkout')
    out.mkdir()
    signal.signal(signal.SIGALRM, expired)
    data = dict(pin=pin, start_ns=monotonic_ns(), commands=[], tools={}, rows=[])
    with (out / 'raw.json').open('x') as stream:
        try:
            assert command(data, ['git', 'rev-parse', 'HEAD'], 10) == pin
            assert not command(data, ['git', 'status', '--porcelain'], 10)
            data['tree'] = command(data, ['git', 'rev-parse', 'HEAD^{tree}'], 10)
            for name in ('cargo', 'rustc', 'cc', 'ld', 'python3'):
                tool = shutil.which(name)
                data['tools'][name] = dict(path=tool, sha256=digest(tool),
                                           version=command(data, [name, '--version'], 15))
            assert data['tools']['rustc']['version'].startswith('rustc 1.85.1 ')
            assert data['tools']['cargo']['version'].startswith('cargo 1.85.1 ')
            data['inputs'] = {str(p.relative_to(ROOT)): digest(p) for p in [
                HERE / 'plan.json', HERE / 'client.rs', HERE / 'observe.c', HERE / 'run.py', HERE / 'audit.py',
                ROOT / MANIFEST, ROOT / MANIFEST.replace('toml', 'lock'),
                *(ROOT / 'draft/src/server' / f'{name}.rs' for name in
                  ('read_executor', 'read_meter', 'native_local_tasks', 'read_quota', 'mediated_read'))]}
            build(data, out)
            data['setup_ns'] = monotonic_ns() - data['start_ns']
            for index, cases in enumerate(PLAN['rounds']):
                for case in cases:
                    row = dict(round=index, case=case, events=[])
                    data['rows'].append(row)
                    start = monotonic_ns()
                    try:
                        trial(row, out)
                    finally:
                        row['elapsed_ns'] = monotonic_ns() - start
            data['after'] = {path: digest(path) for path in data['artifacts']}
        except BaseException as error:
            data['failure'] = repr(error)
            raise
        finally:
            data['elapsed_ns'] = monotonic_ns() - data['start_ns']
            json.dump(data, stream, indent=2, sort_keys=True)
            stream.write('\n')


if __name__ == '__main__':
    main()
