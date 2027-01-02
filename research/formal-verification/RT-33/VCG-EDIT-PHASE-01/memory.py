"""Repeat unchanged workload with Linux PPid-walk RSS sampling."""
from collections import defaultdict
from pathlib import Path
import os
import runpy
import sys

import run

sizes = []


def sample(pid):
    children = defaultdict(list)
    for path in Path('/proc').glob('[0-9]*/stat'):
        try:
            parent = int(path.read_text().rsplit(')',1)[1].split()[1])
            children[parent].append(int(path.parent.name))
        except (OSError,IndexError,ValueError,UnicodeError):
            pass
    seen = set()
    queue = [pid]
    total = 0
    while queue:
        child = queue.pop()
        if child in seen:
            continue
        seen.add(child)
        queue.extend(children[child])
        try:
            total += int(Path(f'/proc/{child}/statm').read_text().split()[1])
        except (OSError,IndexError,ValueError):
            continue
    sizes.append(len(seen))
    return total * os.sysconf('SC_PAGE_SIZE') // 1024



if __name__=='__main__':
    route = sys.argv.pop(1)
    assert route in ('run','extra')
    # Load the identical collector with only sampling and recording replaced.
    path = Path(run.__file__)
    src = path.read_text()
    before='return dict(reply=reply, ns=elapsed, samples=len(samples), kib=max(samples),'
    after='return dict(reply=reply, ns=elapsed, samples=len(samples), kib=max(samples), peak_process_count=take(),'
    assert src.count(before)==1
    def take():
        result=max(sizes)
        sizes.clear()
        return result
    src=src.replace(before,after).replace('samples.append(rss(pid))','samples.append(sample(pid))')
    run.sample=sample
    run.take=take
    if route=='run':
        run.__name__='__main__'
    exec(compile(src,str(path),'exec'),run.__dict__)
    if route=='extra':
        runpy.run_path(str(path.with_name('extra.py')),run_name='__main__')
