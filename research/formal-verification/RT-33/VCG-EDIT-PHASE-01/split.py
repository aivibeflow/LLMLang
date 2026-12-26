import sys
from pathlib import Path
import run as r
from memory import sample, sizes
from stdlib_io_packages import next_declarations, split_declarations

BODIES = r.json.loads((r.HERE.parent/'VCG-SPLIT-LOOP-RANK-01/bodies.json').read_text())
r.rss = sample


def author(c):
    ops = next_declarations() + split_declarations(BODIES['reference']['canonicalBody'])
    return r.new(c, 'stdlib', 1, ops)


def record(c, measure, row, commit=True):
    selected = row['applied']['identities']['split']
    graph = c.call('inspect_spg', dict(workspace_id=row['applied']['workspace_id']))
    row['source'] = graph['tables']['functions'][selected]

    def measured(w):
        sizes.clear()
        return dict(measure(w), peak_process_count=max(sizes))
    return r.test(c, measured, row, commit)


def gather(root, key, tag):
    with r.session(root/(key+tag)) as (c, measure):
        base = author(c)
        if key == 'reference':
            return record(c, measure, base)
        if tag == 'edit':
            record(c, measure, base, False)
        ids = base['applied']['identities']
        _, fn, _, binding = split_declarations(BODIES[key]['canonicalBody'])
        fn['provided_contract'] = ids['split_contract']
        binding.update(interface=ids['split_api'], expected_implementation=ids['split'])
        target = r.edit(c, base['applied'], [fn, binding])
        return dict(base=base, target=record(c, measure, target))


if __name__ == '__main__':
    r.exe = Path(sys.argv[1]).resolve()
    cpu = min(r.os.sched_getaffinity(0))
    r.os.sched_setaffinity(0, {cpu})
    data = dict(cpu=cpu, server=r.hashlib.sha256(r.exe.read_bytes()).hexdigest())
    with r.TemporaryDirectory() as tmp:
        try:
            for key in BODIES:
                data[key] = {}
                for tag in (['cold'] if key=='reference' else ['edit','fresh']):
                    print(key,tag)
                    data[key][tag] = gather(Path(tmp),key,tag)
        finally:
            Path(sys.argv[2]).write_bytes(r.gzip.compress(r.json.dumps(data).encode(), mtime=0))
