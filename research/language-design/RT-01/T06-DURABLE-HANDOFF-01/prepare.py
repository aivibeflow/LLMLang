"""Organizer-only development authoring of public SPG files."""
from pathlib import Path
import runpy
import shutil
import sys
import tempfile

HERE = Path(__file__).resolve().parent
replay = runpy.run_path(str(HERE.parent / 'T05-T06-PROVIDER-REPLAY-01/run.py'))
replay['NAMES'].update(equivalent='74', weaker='51', positive_gross='93')


def copy(publication, dest):
    shutil.copytree(publication['package_path'], dest)


def prepare(binary, directory):
    with tempfile.TemporaryDirectory() as temp:
        try:
            with replay['server'](binary, Path(temp)/'author', timeout=160) as client:
                base, ids = replay['provider'](client, 'base')
                copy(base, directory/'base/pricing')
                for package in ('checkout', 'receipt'):
                    work = replay['consumer'](client, package, '1', ids)
                    copy(replay['commit'](client, work, '1'), directory/'base'/package)
                for name in ('weaker', 'equivalent', 'positive_gross'):
                    copy(replay['provider'](client, name)[0], directory/'offers'/replay['NAMES'][name])
        finally:
            replay['shutdown_suite_daemons']()


if __name__ == '__main__':
    prepare(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
