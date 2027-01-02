#!/usr/bin/env python3
"""Journal actual compiler inputs then replace this process with rustc."""
import json
import os
from pathlib import Path
import sys

args = sys.argv[1:]
if args and Path(args[-1]).name == 'package.rs':
    source = Path(args[-1]).read_bytes()
    event = dict(compiler=sys.argv[0], cwd=os.getcwd(), source=source.hex(), args=args, archives={
        p.name: p.read_bytes().hex() for p in sorted(Path.cwd().glob('lib*.a'))})
    with open(os.environ['RT11_LOG'], 'a') as out:
        print(json.dumps(event), file=out)
os.execv(os.environ['RT11_RUSTC'], [os.environ['RT11_RUSTC'], *args])
