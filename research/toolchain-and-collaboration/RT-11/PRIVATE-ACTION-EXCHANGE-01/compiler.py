"""Physical compiler observer. The harness prepends paths and selected flags."""
import json
import os
from pathlib import Path
import sys

args = sys.argv[1:]
if args[-1].endswith('package.rs'):
    args[-1] = 'package.rs'
    with open(config['log'], 'a') as stream:
        print(json.dumps(dict(cwd=os.getcwd(), argv=args, flags=config['flags'],
                              source=Path('package.rs').read_bytes().hex(),
                              archives={p.name: p.read_bytes().hex() for p in Path.cwd().glob('lib*.a')})),
              file=stream)
    args = config['flags'] + args
os.execve(config['rustc'], [config['rustc'], *args], {'PATH': os.environ['PATH'], 'LC_ALL': 'C'})
