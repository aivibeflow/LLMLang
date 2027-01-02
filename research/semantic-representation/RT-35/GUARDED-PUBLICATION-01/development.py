"""Exercise collector and audit on three separate development histories."""
from copy import deepcopy
from pathlib import Path
import json
import sys
from tempfile import TemporaryDirectory
from run import collect, server, shutdown_suite_daemons
from assess import audit


def controls(data):
    results = audit(data, development=True)
    print([row['outcome'] for row in results])
    for mutation in ['drop', 'duplicate', 'receipt', 'effect', 'catalog']:
        broken = deepcopy(data)
        calls = broken['calls']
        if mutation == 'drop':
            calls.pop()
        elif mutation == 'duplicate':
            calls.append(calls[0])
        elif mutation == 'effect':
            broken['effects']['00.']['value'] += 1
        else:
            key = '00.publish' if mutation == 'receipt' else '01.catalog'
            reply = next(row['reply'] for row in calls if row['key']==key)
            if mutation == 'receipt':
                reply['structuredContent']['provider_selection']['impl_hash'] = '0'*64
            else:
                reply['structuredContent']['packages'].pop()
            reply['content'][0]['text'] = json.dumps(reply['structuredContent'])
        try:
            audit(broken, development=True)
        except (AssertionError, KeyError):
            continue
        raise AssertionError(mutation)


if __name__=='__main__':
    binary = Path(sys.argv[1]).resolve()
    path = Path(sys.argv[2])
    receipt = dict(calls=[], effects={})
    with TemporaryDirectory() as temp:
        try:
            with server(binary, Path(temp), timeout=160) as a, server(binary, Path(temp), timeout=160) as b:
                collect(a,b,receipt,development=True)
        finally:
            shutdown_suite_daemons()
            path.write_text(json.dumps(receipt))
    controls(receipt)
