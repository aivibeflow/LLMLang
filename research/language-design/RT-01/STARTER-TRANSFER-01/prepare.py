"""Export a single public assignment, never the organizer's control edits."""
from pathlib import Path
import argparse
import json
import shutil
import subprocess
import sys
from audit import check, digest, HERE


def prepare(task, out, root=None, lock=None, dev=False):
    if task in ('T02','T03'):
        if not root or not lock:
            raise ValueError('need audited T01 publication and externally recorded digest')
        check(root,lock,dev)
    elif root is not None or lock is not None:
        raise ValueError('T01 must start empty')
    cli=HERE.parents[3]/'agent-test-tasks/assignment.py'
    brief=subprocess.check_output([sys.executable,'-B',cli,task])
    out.mkdir(mode=0o700)
    (out/'brief.md').write_bytes(brief)
    if task=='T01':
        steps=[['create_package',dict(name='pricing',language_version='2.5.8.1.1')]]
    else:
        source=root/'starter'
        if any(p.is_symlink() for p in source.rglob('*')):
            raise ValueError('linked starter')
        target=out/'starter'
        shutil.copytree(source,target)
        for name, expected in json.loads((root/'pins.json').read_bytes()).items():
            if name.startswith('starter/') and digest(out/name)!=expected:
                raise ValueError(name)
        snapshot=json.loads((target/'package.json').read_bytes())['snapshot_id']
        steps=[['import_package',{'path':'ABSOLUTE_STARTER_DIRECTORY'}],
               ['open_workspace',{'snapshot_id':snapshot}]]
    (out/'start.json').write_text(json.dumps(steps,indent=2)+'\n')


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('enable assertions')
    cli=argparse.ArgumentParser()
    cli.add_argument('task',choices=('T01','T02','T03'))
    cli.add_argument('out',type=Path)
    cli.add_argument('--root',type=Path)
    cli.add_argument('--lock')
    args=cli.parse_args()
    prepare(args.task,args.out,args.root,args.lock)
