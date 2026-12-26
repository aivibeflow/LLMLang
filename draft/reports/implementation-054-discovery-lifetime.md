# Discovery scan lifetime under publication changes

Base `b211c00f32adab8d246bfab1ac32fc78fb43a4a7`. This extends the
[exact live read tests](implementation-054-live-read.md).

## Retention and consistency

The original deque was bounded at eight entries. Changing cursors, targets or
feature filters did not append entries for every query. It retained previously
decoded publications after replacement until another insertion or lookup
displaced them. Its insertion order could also evict the most frequently
read provider during a scan across many roots. A 16 MiB per-scan ceiling
on compressed dumps left the size of the decoded records unaccounted for.

The daemon now discards discovery entries in the existing publication
invalidation hook, including recovery of a completed replacement. It promotes
recently accessed slots and evicts the least recently accessed first. The
eight-entry bound and the per-scan wire limit are unchanged. A separate
16 MiB aggregate budget charges compact serialized program and feature bytes.
A counting writer stops at the admission threshold without allocating another
serialized copy. If accounting fails or one decoded program exceeds the
budget, the current read still succeeds after full validation and the daemon
does not retain the new parse. This is a private retention policy. It places
no limit on query results or publication size.

That budget is a logical payload measure. It excludes allocator overhead,
the original catalog, temporary work, compressed frames and decoded indexes.
RSS includes those costs and other server state. An in-flight Arc can keep a
displaced entry alive until the reader finishes. Daemon requests share the
HTTP service mutex. Concurrent HTTP requests therefore see a serial order.
The checks make no atomicity claim about simultaneous external filesystem
writes. The corruption probes change private files between complete requests
and restore each after checking the refusal.

## Exercise

The ten-root Linux examples graph exceeds the eight retained slots. Four
rounds alternate each root with stdlib, vary page sizes and argument order,
continue older cursors and reject cross-target cursor reuse. The test compares
ordered results with the maintained raw-table oracle and compares the raw
catalog before and after. The daemon journal separately counts live checks
and full table decodes. The pressure test uses settings matching the base
build in the live read report. Search timings exclude startup and inspection.
Daemon CPU counts user plus system ticks. Wall time also includes the HTTP
client and assertions. RSS is sampled from Linux procfs after each round.

The repin test launches three independent MCP readers alongside the actual
stdlib commit, then again alongside the client repin. Each reader checks an
unfiltered result, a continuation or an auto-profile result with an explicit
feature set. Its entire success response or failure code must agree with the
serial query immediately before or after the commit. Across File and SQLite
all 12 observations met that condition. The unchanged caller VersionHash
still required a new cursor. Stale bindings, same-size file substitutions,
substituted proof history, incompatible layouts and altered feature indexes
were refused. After reopening, both stores passed Linux O0 and O3 with 45
ordered calls per build.

## Reproduction

Use the changed checkout's test drivers with either binary. From
draft/build/server, set base and changed to the corresponding conformance
executables. The inventory restoration can be omitted when reusing the
private linux-examples graph from the previous test.

```sh
work=$(mktemp -d)
python3 -Bu tests/maintained_parameter_search_e2e.py "$base" "$work/catalog" --profile linux-examples
for store in file sqlite
do
  for server in "$base" "$changed"
  do
    journal=$(mktemp)
    LLMLANG_TIMING_JOURNAL="$journal" python3 -Bu tests/maintained_discovery_pressure.py \
      "$server" "$work/catalog" "$store"
    grep -c 'live inputs' "$journal"
    grep -c 'decode tables and graph' "$journal"
  done
  python3 -Bu tests/maintained_discovery_pressure.py "$changed" "$work/versions" "$store" --versions
done
python3 -Bu tests/maintained_parameter_repin_e2e.py "$changed" "$work/repin"
cargo test --locked --features unified-conformance --lib -- scan_payload_budget_counts unified_publication_replaces_one_live_directory
```

## Observations

The paired run used fresh processes against the same restored state,
one benchmark at a time. All four runs returned the expected rows and
left the catalog unchanged. Every run made 200 calls, with 200 live checks.
Full decodes fell from 44 to 29 per backend. Timings include rejected
cross-target cursor attempts. These are observations on a shared machine
with other build jobs running, so wall time and RSS can vary.

| Store | Binary | Daemon CPU s | Wall s | Mean ms/call | Initial RSS KiB | RSS KiB after rounds 1, 2, 3, 4 |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| File | Base | 20.94 | 30.802 | 154.01 | 59596 | 71664, 72060, 72060, 72064 |
| File | Changed | 18.82 | 25.088 | 125.44 | 59544 | 65136, 69544, 69548, 69548 |
| SQLite | Base | 23.79 | 24.807 | 124.04 | 61112 | 63796, 63796, 63796, 67368 |
| SQLite | Changed | 18.72 | 19.446 | 97.23 | 60856 | 66088, 67096, 67352, 67400 |

The SQLite final RSS difference was 32 KiB. Four rounds cannot establish
a process-wide memory ceiling. A second run with both backends active also
gave 200 live checks and 44 versus 29 full decodes on each backend.

For version churn, each private store started from the shipped
syscall_example_ops. The test added one new verified I32 function per
publication and explicitly repinned the client after each change. It held
the client's VersionHash and three original I64 interface and implementation
pairs fixed. Both stores produced the same nine successive versions, ending
at `9612ba71e75a6e0348aade5c33c86ce76953b3a21fd8fe8d9a71d8d06dc64bd9`.
Each store refused the nine missing dependencies during transitions and
45 stale filtered continuations after repinning. After cold recovery it
returned the identical eligible rows and refused all nine old cursors again.
Only private test publications changed.
