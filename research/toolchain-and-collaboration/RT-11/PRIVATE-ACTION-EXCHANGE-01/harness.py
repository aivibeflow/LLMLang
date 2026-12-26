"""Launch isolated MCP peers and collect exchange and physical compiler events."""
from contextlib import contextmanager
from hashlib import sha256, file_digest
import json
import os
from pathlib import Path
import runpy
import shutil
import secrets
import subprocess
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BROKER = ROOT / 'draft/build/server/native_action_exchange.py'
static = runpy.run_path(str(HERE.parent / 'STATIC-SEARCH-ORDER-01/run.py'))
ordinary = static['ordinary']


def digest(path):
    with open(path, 'rb') as f:
        return file_digest(f, 'sha256').hexdigest()


def executable(path, body):
    path.write_text('#!' + sys.executable + '\n' + body)
    path.chmod(0o700)
    return path


def driver(root, alternate=False):
    # The transcript is independent of the exchange. Only the actual backend
    # writes it, including fresh invocations that never use the exchange.
    path = root / 'driver'
    body = (HERE / 'compiler.py').read_text()
    config = dict(rustc=shutil.which('rustc'), log=str(root / 'physical'),
                  flags=['-C', 'codegen-units=1'] if alternate else [])
    return executable(path, 'config = ' + repr(config) + '\n' + body)


def policy(root, writers, readers):
    path = root / 'next.json'
    value = dict(publishers=writers, readers=readers)
    path.write_text(json.dumps(value))
    path.replace(root / 'policy.json')
    return value


def peer(folder):
    return digest(folder / 'peer-key')


def launcher(root, folder, server):
    secret = secrets.token_bytes(32)
    public = sha256(secret).hexdigest()
    (root / 'peers' / public).write_bytes(secret)
    # Test-only bootstrap. Give each daemon its own disposable key file.
    return executable(root / ('start-' + folder.name), f"""import os, shutil
key = {str(folder / 'peer-key')!r}
shutil.copyfile({str(root / 'peers' / public)!r}, key)
os.environ['LLMLANG_ACTION_KEY'] = key
import sys
os.execv({str(server)!r}, [{str(server)!r}, *sys.argv[1:]])
""")


def image_files():
    # Fixed image assumption still applies to loader state and negative lookups.
    rustlib = Path(ordinary['invoke']('rustc', '--print', 'target-libdir'))
    files = set(rustlib.glob('*.rlib')) | set(rustlib.glob('*.so'))
    files.update((rustlib.parents[2]).glob('*.so*'))
    for name in ('collect2', 'as', 'ld'):
        path = ordinary['invoke']('cc', '-print-prog-name=' + name)
        files.add(Path(shutil.which(path)))
    for name in ('crti.o', 'crtbeginS.o', 'crtendS.o', 'crtn.o', 'libgcc_s.so',
                 'libgcc.a', 'libgcc_s.so.1', 'libc.so', 'libc.so.6', 'libm.so', 'libm.so.6'):
        files.add(Path(ordinary['invoke']('cc', '-print-file-name=' + name)))
    return {str(p): digest(p) for p in sorted(files)}


@contextmanager
def exchange(root, server, data):
    tools = data['tools'] = {}
    for name in ('rustc', 'cc', 'ld', 'ar', 'readelf', 'objcopy', 'python3', str(server), str(BROKER)):
        path = Path(shutil.which(name))
        tools[name] = dict(path=str(path), sha256=digest(path))
    data['system'] = image_files()
    image = sha256(json.dumps([tools, data['system']], sort_keys=True).encode()).hexdigest()
    data.update(image=image, path=os.environ['PATH'], server=str(server), root=str(root))
    assert not os.environ.get('LLMLANG_FIXED_TOOLCHAIN_CACHE')
    assert root.stat().st_mode & 0o077 == 0
    for name in ('physical', 'events'):
        (root / name).touch()
    (root / 'peers').mkdir()
    policy(root, [], [])
    shutil.copyfile(ROOT / 'language-components.toml', root / 'registry.toml')
    env = dict(LLMLANG_ACTION_COMPILER=str(driver(root)), LLMLANG_ACTION_IMAGE=image,
               LLMLANG_ACTION_DIR=str(root), LLMLANG_ACTION_REGISTRY=str(root / 'registry.toml'),
               LLMLANG_ACTION_JOURNAL=str(root / 'events'))
    with patch.dict(os.environ, env), (root / 'broker').open('wb') as output:
        with subprocess.Popen([BROKER, '--serve', root], stdout=output, stderr=subprocess.PIPE) as process:
            try:
                import time
                for _ in range(500):
                    if (root / 'broker').read_bytes().startswith(b'ready\n'):
                        break
                    if process.poll() is not None:
                        raise RuntimeError(process.stderr.read())
                    time.sleep(.02)
                else:
                    raise TimeoutError('broker readiness')
                yield
                data['system_after'] = image_files()
                data['tool_hashes_after'] = {k: digest(v['path']) for k, v in tools.items()}
            finally:
                process.terminate()
                data['broker_stderr'] = process.communicate(timeout=10)[1].decode()


def cursors(root):
    return {name: (root / name).stat().st_size for name in ('physical', 'broker', 'events')}


def collect(root, offsets):
    return {name: ordinary['read_log'](root / name, pos) for name, pos in offsets.items()}
