"""Author T03 as checkout. Separately probe the public qualified syntax in development."""
from pathlib import Path
import json
import runpy
import shutil
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
api = runpy.run_path(str(HERE.parent/'PRICING-PILOT-PREFLIGHT-01/run.py'))
replay = runpy.run_path(str(HERE.parent/'T05-T06-PROVIDER-REPLAY-01/run.py'))
from mcp_e2e import local, scope, server, shutdown_suite_daemons


def source(key):
    return json.loads((HERE/'sources.json').read_bytes())[key]['canonicalBody']


def author(c, threshold):
    w = c.call('create_package', dict(name='checkout', language_version=replay['VERSION']))
    def rules(key):
        return [s.replace('1000', threshold) for s in api[key]]
    first = replay['change'](c, w, 'private', [
        replay['edition']('1'),
        api['contract']('policy', [replay['REBATE_DOMAIN']], rules('REBATE')),
        *api['function']('rebate', '(gross: I64) -> I64',
                         source('private').replace('THRESHOLD', threshold), local('policy')),
    ])
    h = first['identities']
    body = source('initial').replace('IMPL', h['rebate']).replace('GOAL', h['policy'])
    second = replay['change'](c, first, 'quote', replay['declaration'](
        'checkout', 'quote', api['PARAMETERS'], body, ' and '.join(api['DOMAIN']), rules('DISCOUNT')))
    return c.call('commit_workspace', scope(second))


if __name__ == '__main__':
    with TemporaryDirectory() as d:
        try:
            with server(Path(sys.argv[1]).resolve(), Path(d)/'author', timeout=160) as c:
                start = author(c, '1000')
                shutil.copytree(start['package_path'], sys.argv[2])
            shutdown_suite_daemons()
            with server(Path(sys.argv[1]).resolve(), Path(d)/'qualified', timeout=160) as c:
                replay['provider'](c, 'base')
                print(replay['consumer'](c, 'checkout', '1', succeeds=False))
        finally:
            shutdown_suite_daemons()
