import run as r
import sys
from pathlib import Path

r.exe = Path(sys.argv[1]).resolve()
cpu = min(r.os.sched_getaffinity(0))
r.os.sched_setaffinity(0, {cpu})
out = dict(cpu=cpu, server=r.hashlib.sha256(r.exe.read_bytes()).hexdigest())
plain = r.state_ops


def exported(key, base):
    return plain(key, base) + ([] if base else r.export('probe', '{ return 0i32; }', 'result == 0'))


r.state_ops = exported
with r.TemporaryDirectory() as tmp:
    root = Path(tmp)
    try:
        for key in ('parent', 'embedded'):
            out[key] = {}
            with r.session(root / key) as (c, measure):
                out[key]['positive'] = r.test(c, measure, r.new(c, 'cells', 1, exported(key, None)))
            for tag in ('edit', 'fresh'):
                out[key][tag] = r.sequence(root/(key+tag), key, tag=='fresh', {})
        with r.session(root/'supply') as (c, measure):
            base = out['1'] = r.provider(c, measure, 1)
            ids = base['applied']['identities']
            w = c.call('open_workspace', dict(snapshot_id=base['commit']['snapshot_id']))
            ops = [dict(op='set_version', version='5', expected_version='1'),
                   r.contract('exact', 'result == 8'), r.function('{ return 8i32; }', 'exact')]
            stale = r.m.apply_request(w['workspace_id'], w['revision'], 'stale',
                                      ops+[r.bind(ids['api'], '0'*64)])
            out['stale'] = [stale, c.call('apply_change_set', stale, succeeds=False)]
            out['5'] = r.test(c, measure, r.edit(c, w, ops+[r.bind(ids['api'], ids['fn1'])]))
        for tag in ('edit', 'fresh'):
            out[tag] = r.sequence(root/tag, '5', tag=='fresh', out)
    finally:
        Path(sys.argv[2]).write_bytes(r.gzip.compress(r.json.dumps(out).encode(), mtime=0))
