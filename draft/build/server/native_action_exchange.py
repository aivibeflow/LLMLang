#!/usr/bin/env python3
"""Private Linux cdylib exchange. Run as RUSTC or with --serve DIRECTORY."""
from hashlib import file_digest, sha256
import json
import hmac
import secrets
import os
from pathlib import Path
import re
import socket
import struct
import subprocess
import sys
import tempfile
import tomllib

LIMIT = 16 * 1024 * 1024
ROOT = Path(__file__).resolve().parents[3]


def digest(path):
    with open(path, 'rb') as stream:
        return file_digest(stream, 'sha256').hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':')).encode()


def read_exact(client, size):
    if size > LIMIT:
        raise ValueError('oversize frame')
    data = bytearray()
    while len(data) < size:
        block = client.recv(min(size - len(data), 65536))
        if not block:
            raise EOFError('short frame')
        data.extend(block)
    return bytes(data)


def receive(client):
    size, payload = struct.unpack('!II', read_exact(client, 8))
    if size > 65536:
        raise ValueError('oversize envelope')
    return json.loads(read_exact(client, size)), read_exact(client, payload)


def send(client, message, payload=b''):
    info = canonical(message)
    client.sendall(struct.pack('!II', len(info), len(payload)) + info)
    client.sendall(payload)


def decision(entries, policy, who, request, payload):
    key = request['key']
    if not re.fullmatch('[0-9a-f]{64}', key):
        raise ValueError('invalid action key')
    if not isinstance(policy, dict) or set(policy) != {'readers', 'publishers'}:
        raise ValueError('invalid policy')
    for members in policy.values():
        if not isinstance(members, list) or not all(
                isinstance(member, str) and re.fullmatch('[0-9a-f]{64}', member) for member in members):
            raise ValueError('invalid principal list')
    publishers = policy['publishers']
    if request['op'] == 'put':
        if who not in publishers:
            return 'deny-write', None
        if not payload.startswith(b'\x7fELF') or sha256(payload).hexdigest() != request['digest']:
            return 'invalid', None
        if key in entries:
            return 'occupied', None
        if len(entries) == 8:
            del entries[next(iter(entries))]
        entries[key] = (who, request['digest'], payload)
        return 'stored', None
    if request['op'] != 'get' or payload:
        raise ValueError('invalid operation')
    if who not in policy['readers']:
        return 'deny-read', None
    if key not in entries:
        return 'miss', None
    entry = entries[key]
    if entry[0] not in publishers:
        return 'revoked', None
    return 'hit', entry


def authenticate(secret, nonce, kind, message, payload):
    # Domain-separated envelope, binding payload bytes by digest.
    return hmac.digest(secret, nonce + kind + sha256(payload).digest() + canonical(message), 'sha256')


def serve(root):
    entries = {}
    if root.stat().st_uid != os.getuid() or root.stat().st_mode & 0o077:
        raise PermissionError('require an owner-private exchange directory')
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        listener.listen(8)
        (root / 'port').write_text(str(listener.getsockname()[1]))
        print('ready', flush=True)
        while True:
            client, _ = listener.accept()
            with client:
                client.settimeout(15)
                try:
                    nonce = secrets.token_bytes(32)
                    client.sendall(nonce)
                    request, payload = receive(client)
                    who = request['who']
                    if not re.fullmatch('[0-9a-f]{64}', who):
                        continue
                    secret = (root / 'peers' / who).read_bytes()
                    if len(secret) != 32 or sha256(secret).hexdigest() != who:
                        continue
                    signature = read_exact(client, 32)
                    if not hmac.compare_digest(signature, authenticate(secret, nonce, b'Q', request, payload)):
                        continue
                    policy = json.loads((root / 'policy.json').read_bytes())
                    verdict, entry = decision(entries, policy, who, request, payload)
                    result = dict(who=who, key=request['key'], decision=verdict)
                    if entry:
                        result.update(producer=entry[0], digest=entry[1])
                    print(json.dumps(result), flush=True)
                    body = entry[2] if entry else b''
                    send(client, result, body)
                    client.sendall(authenticate(secret, nonce + bytes.fromhex(request['challenge']),
                                                b'R', result, body))
                except (OSError, EOFError, ValueError, KeyError, TypeError, IndexError) as error:
                    print(type(error).__name__, file=sys.stderr, flush=True)


def exchange(root, op, key, data=b''):
    secret = Path(os.environ['LLMLANG_ACTION_KEY']).read_bytes()
    if len(secret) != 32:
        raise ValueError('expected 32-byte private peer key')
    who = sha256(secret).hexdigest()
    challenge = secrets.token_bytes(32)
    request = dict(op=op, key=key, who=who, challenge=challenge.hex(), digest=sha256(data).hexdigest())
    port = int((root / 'port').read_text())
    with socket.create_connection(('127.0.0.1', port), timeout=20) as client:
        nonce = read_exact(client, 32)
        send(client, request, data)
        client.sendall(authenticate(secret, nonce, b'Q', request, data))
        result, payload = receive(client)
        signature = read_exact(client, 32)
        if not hmac.compare_digest(signature, authenticate(secret, nonce + challenge, b'R', result, payload)):
            raise ValueError('invalid response')
        if result['key'] != key or result['who'] != who:
            raise ValueError('wrong action or principal')
        return result, payload


PREFIX = ('--edition=2021 --target x86_64-unknown-linux-gnu --crate-name llmlang_native '
          '--crate-type cdylib -C overflow-checks=yes -C target-cpu=x86-64 -L').split()
SUFFIX = ('-C link-arg=-Wl,-z,defs -C panic=abort -C relocation-model=pic -C opt-level=3 -o').split()


def eligible(args):
    cwd = Path.cwd()
    return (len(args) == len(PREFIX) + 3 + len(SUFFIX) + 2
            and args[:len(PREFIX)] == PREFIX and args[12:14] == [str(cwd), '-l']
            and re.fullmatch('static=llmlang_import_[0-9a-f]{64}', args[14])
            and args[15:-2] == SUFFIX and Path(args[-2]).is_absolute()
            and args[-1] == str(cwd / 'package.rs'))


def compile_action(args):
    compiler = os.environ['LLMLANG_ACTION_COMPILER']
    root = Path(os.environ['LLMLANG_ACTION_DIR'])
    # Only opt in to a closed command shape on a fixed trusted image.
    if not eligible(args):
        return subprocess.call([compiler, *args])
    registry = Path(os.environ.get('LLMLANG_ACTION_REGISTRY', ROOT / 'language-components.toml'))
    components = tomllib.loads(registry.read_text())['components']
    approved = tomllib.loads((ROOT / 'language-components.toml').read_text())['components']
    output = Path(args[-2])
    staged = Path('lib' + args[14][7:] + '.a')
    env = {'PATH': os.environ['PATH'], 'LC_ALL': 'C'}
    image = os.environ['LLMLANG_ACTION_IMAGE']
    if not re.fullmatch('[0-9a-f]{64}', image) or not Path(compiler).is_absolute():
        raise ValueError('need absolute compiler and fixed image digest')
    action = dict(schema='linux-cdylib-v1', registry=components, image=image, env=env,
                  server=digest(f'/proc/{os.getppid()}/exe'), launcher=digest(__file__),
                  compiler=digest(compiler), program=compiler, source=digest('package.rs'),
                  argv=args[:12] + ['<stage>'] + args[13:-2] + ['<output>', 'package.rs'],
                  libraries={staged.name: digest(staged)})
    key = sha256(canonical(action)).hexdigest()
    event = dict(action=action, key=key, decision='registry-denied')
    if components == approved:
        result, data = exchange(root, 'get', key)
        event.update(result)
        if result['decision'] == 'hit':
            if not data.startswith(b'\x7fELF') or sha256(data).hexdigest() != result['digest']:
                raise ValueError('invalid ELF payload')
            with tempfile.TemporaryDirectory(dir=output.parent) as restore:
                candidate = Path(restore) / 'program'
                candidate.write_bytes(data)
                candidate.chmod(0o755)
                os.replace(candidate, output)
    if event['decision'] != 'hit':
        status = subprocess.call([compiler, *args[:-1], 'package.rs'], env=env)
        if status:
            return status
        if event['decision'] == 'miss' and output.stat().st_size <= LIMIT:
            event['publication'], _ = exchange(root, 'put', key, output.read_bytes())
    if log := os.environ.get('LLMLANG_ACTION_JOURNAL'):
        with open(log, 'a') as stream:
            print(json.dumps(event), file=stream)
    return 0


if __name__ == '__main__':
    if sys.argv[1:2] == ['--serve']:
        serve(Path(sys.argv[2]))
    else:
        sys.exit(compile_action(sys.argv[1:]))
