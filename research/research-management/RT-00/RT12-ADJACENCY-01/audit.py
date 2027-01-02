from collections import Counter, defaultdict
from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
from pathlib import PurePosixPath
from statistics import median
from subprocess import check_output
import sys

BASE = '153976c60f209f761da543f3a8b7e3e3760287f9'
FROZEN = '075f2166ff03b72d52c67579c9cfebe703611913'
COHORT = [349, 460, 461, 462, 463, 464, 466]
RT12 = 'research/packages-and-ecosystem/RT-12/'
RT00 = 'research/research-management/RT-00/'
REPLAY = RT12 + 'PUBLIC-SNAPSHOT-REPLAY-01/'
SCALE = RT12 + 'PUBLIC-SNAPSHOT-SCALE-01/'

def insist(value, message):
    if not value:
        raise ValueError(message)

def archive(replay, scale, current):
    """Re-aggregate retained observations, not the original workload."""
    replay_calls = dict(metadata_reads=2, dependency_reads=2, edges_streamed=131,
                         streams_opened=2, stream_reads=6, bytes_read=2099220,
                         largest_read_returned=1048576, streams_closed=2)
    labels = {'pinned', 'latest', 'memory'}
    insist(set(replay['public_api_calls']) == labels
           and set(replay['checked_archives']) == labels, 'replay roster')
    insist(len(set(replay['checked_archives'].values())) == 1, 'replay artifacts differ')
    insist(all(x == replay_calls for x in replay['public_api_calls'].values()), 'replay calls')
    checks = ['missing_dependency_refused_in_old_snapshot', 'existing_destination_preserved',
              'writer_committed_during_blob_read', 'old_snapshot_hid_append',
              'later_snapshot_observed_append', 'closed_snapshot_refused_new_metadata']
    insist(all(replay[x] is True for x in checks), 'replay outcomes')
    insist(replay['source_sha256'] == {k: v for k, v in current.items() if k != SCALE + 'run.py'},
           'concurrency replay source mismatch')

    grouped = defaultdict(list)
    identity_fields = ('manifest_sha256', 'stored_sha256', 'deflate_sha256', 'stored_bytes', 'deflate_bytes')
    by_size = defaultdict(set)
    size_receipts = {}
    for t in scale['trials']:
        n, p, b = t['count'], t['provider'], t['index_record_budget']
        grouped[n, p, b].append(t)
        want = dict(metadata_reads=n, dependency_reads=n, edges_streamed=n - 1,
                    streams_opened=n, stream_reads=2*n, bytes_read=1024*n,
                    largest_read_returned=1024, streams_closed=n)
        insist(t['public_operation_counts'] == want, 'scale per-trial operation counts')
        by_size[n].add(tuple(t[f] for f in identity_fields))
    want_groups = set(product((16, 128, 1024), ('memory', 'sqlite'), (32, 4096)))
    insist(set(grouped) == want_groups and scale['repetitions'] == 5, 'scale grouping')
    for n, rows in by_size.items():
        insist(len(rows) == 1, 'scale artifacts disagree within size')
        manifest, stored_hash, deflate_hash, stored, deflate = next(iter(rows))
        insist(stored_hash != deflate_hash and deflate < stored, 'scale codec distinction')
        size_receipts[n] = {'stored': stored, 'deflate': deflate}
    medians = {}
    for group, rows in grouped.items():
        name = '/'.join(map(str, group))
        insist(len(rows) == 5 and {r['trial'] for r in rows} == set(range(5)), 'scale repeats')
        medians[name] = {k: median(r[k] for r in rows) for k in scale['medians'][name]}
    insist(medians == scale['medians'], 'scale medians')

    basename_counts = Counter(PurePosixPath(k).name for k in current)
    archived_run = scale['input_sha256']['run.py']
    replay_run = current[REPLAY + 'run.py']
    scale_run = current[SCALE + 'run.py']
    insist(basename_counts['run.py'] == 2 and archived_run == replay_run
           and archived_run != scale_run, 'duplicate basename provenance discrepancy not reproduced')
    insist(set(scale['input_sha256']) == set(basename_counts), 'scale archive input roster')
    for path, digest in current.items():
        basename = PurePosixPath(path).name
        if basename_counts[basename] == 1:
            insist(scale['input_sha256'][basename] == digest, 'scale supporting source mismatch')
    return {'replay_receipts': len(labels), 'replay_boolean_observations_recounted': len(checks),
            'replay_current_source_digests_matched': len(current) - 1,
            'scale_trials': sum(map(len, grouped.values())), 'scale_cells': len(grouped),
            'scale_median_fields': sum(map(len, medians.values())), 'scale_archive_bytes': size_receipts,
            'scale_sqlite_1024_budget4096': medians['1024/sqlite/4096'],
            'scale_replay_digest_aliased_as_run.py': archived_run, 'distinct_scale_runner_digest': scale_run}

def audit_archive(replay, scale, current):
    out = archive(replay, scale, current)
    controls = [('one false snapshot disposition', replay, 'later_snapshot_observed_append'),
                ('one changed median', scale, 'medians'), ('one changed stored size', scale, 'trials')]
    out['rejected_mutations'] = []
    for name, original, kind in controls:
        x = deepcopy(original)
        if kind == 'medians':
            x[kind]['16/sqlite/32']['assemble_ns'] += 1
        elif kind == 'trials':
            x[kind][0]['stored_bytes'] += 1
        else:
            x[kind] = False
        try:
            archive(x if original is replay else replay, x if original is scale else scale, current)
        except ValueError:
            out['rejected_mutations'].append(name)
        else:
            raise ValueError('accepted mutant: ' + name)
    return out

def read(ref, path):
    return check_output(['git', 'show', ref + ':' + path])

def main():
    replay = json.loads(read(BASE, REPLAY + 'evidence.json'))
    scale = json.loads(read(BASE, SCALE + 'evidence.json'))
    current = {p: sha256(read(BASE, p)).hexdigest()
               for p in (*replay['source_sha256'], SCALE + 'run.py')}
    residual = json.loads(read(BASE, RT00 + 'RT05-ADJACENCY-01/evidence.json'))['queue']['remaining_ordinals']
    old = [json.loads(x) for x in read(FROZEN, RT00 + 'SUPERSESSION-CONTRADICTION-01/pairs.jsonl').splitlines()]
    selected = [n for n in residual if any(p.startswith(RT12) for p in old[n-1]['paths'])]
    insist(len(set(residual)) == len(residual) == 329 and selected == COHORT, 'queue partition')
    out = audit_archive(replay, scale, current)
    out.update(selected=selected, remaining=[n for n in residual if n not in selected])
    print(json.dumps(out, indent=2, sort_keys=True))

if __name__ == '__main__':
    if len(sys.argv) > 1 and sys.argv[1] == '--connector-input':
        print(json.dumps(audit_archive(*json.load(sys.stdin)), indent=2, sort_keys=True))
    else:
        main()
