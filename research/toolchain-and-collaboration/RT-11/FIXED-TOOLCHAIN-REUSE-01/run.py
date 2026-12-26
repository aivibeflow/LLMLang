"""Collect one series after confirming the published protocol commit."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import runpy
import shutil
import signal
import sys
from tempfile import TemporaryDirectory
from time import monotonic_ns

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / 'schedule.json').read_bytes())
base = runpy.run_path(str(HERE.parent / 'PRIMED-ARCHIVE-WITHDRAWAL-01/run.py'))
old, prior, invoke = (base[k] for k in ('old', 'prior', 'invoke'))


def collect(data, root, server):
    prior.update(export=base['exports'], verify=base['verify'])
    observer = HERE / 'observe.py'
    log = root / 'calls'
    log.touch()
    os.environ.update(RT11_LOG=str(log), LLMLANG_FIXED_TOOLCHAIN_CACHE='1')
    subjects = data['authored'] = old['author'](prior, server, observer, root / 'author')
    for subject in subjects.values():
        subject['rules'] = old['published_rows'](subject['provider'], ['contract_rules'])
        for kind in ('provider', 'consumer'):
            folder = Path(subject[kind]['package_path'])
            subject[kind + '_files'] = {str(p.relative_to(folder)): p.read_bytes().hex()
                                        for p in sorted(folder.rglob('*')) if p.is_file()}
    data['setup_ns'] = monotonic_ns() - data['start_ns']
    with ExitStack() as stack:
        warm = stack.enter_context(old['daemon'](server, observer, root / 'warm'))
        held = {}
        for pair in PLAN['pairs']:
            phase = pair['phase']
            paths = []
            for role in ('warm', 'fresh'):
                with ExitStack() as local:
                    folder = root / ('warm' if role == 'warm' else phase)
                    view = warm if role == 'warm' else local.enter_context(
                        old['daemon'](server, observer, folder))
                    offset = log.stat().st_size
                    try:
                        files = base['attempt'](data, view, folder, pair, role,
                                                held if role == 'warm' else {})
                    finally:
                        data['rows'][-1]['launches'] = old['read_log'](log, offset)
                    paths.append(files)
                    if role == 'warm' and phase == 'repeat':
                        for key, path in files.items():
                            held[key] = stack.enter_context(open(path, 'rb'))
            left, right = paths
            data['comparisons'][phase] = {
                k: Path(left[k]).read_bytes() == Path(right[k]).read_bytes()
                for k in left.keys() & right.keys()}


def main():
    pin, binary, destination = sys.argv[1:]
    server, dest = Path(binary).resolve(), Path(destination).resolve()
    if not __debug__ or pin != invoke('git', 'rev-parse', 'HEAD') or invoke(
            'git', 'status', '--porcelain', '--untracked-files=all'):
        raise SystemExit('require assertions and clean checkout of published SHA')
    os.environ.pop('LIBRARY_PATH', None)
    data = dict(protocol=pin, start_ns=monotonic_ns(), rows=[], comparisons={}, tools={})
    with dest.open('xb') as output:
        signal.signal(signal.SIGALRM, base['expired'])
        signal.alarm(300)
        try:
            assert invoke('cc', '-print-file-name=librtprobe.a') == 'librtprobe.a'
            rustc = os.environ['RT11_RUSTC'] = str(Path(shutil.which('rustc')).absolute())
            for name in ('cc', 'ar', 'ld', 'objcopy', 'readelf', 'sha256sum', 'dotnet',
                         'boogie', 'z3', sys.executable, rustc, str(server)):
                path = Path(shutil.which(name)).resolve()
                info = data['tools'][name] = dict(path=str(path), sha256=old['sha'](path.read_bytes()))
                if path != server:
                    flag = {'boogie': '/version', 'dotnet': '--list-runtimes'}.get(name, '--version')
                    info['version'] = invoke(name, flag)
            with TemporaryDirectory(dir=dest.parent) as scratch:
                collect(data, Path(scratch), server)
        except BaseException as error:
            data['failure'] = repr(error)
            raise
        finally:
            signal.alarm(0)
            data['total_ns'] = monotonic_ns() - data['start_ns']
            output.write(old['serial'](data))


if __name__ == '__main__':
    main()
