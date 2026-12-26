# U079 candidate catalog cost

**No material regression was demonstrated on the two maintained graphs.**
Keep the isolated catalog and fresh proof receipts. The measurements describe
one implementation under contention. They do not establish a speedup,
a before/after difference, a bound for larger graphs or a physical allocation cost.

The [subject](https://github.com/aivibeflow/LLMLang/commit/e3e4b988cc94052d2b9595cefb974f1978f28d56)
and local commit `3b814be756914e7eb77e7420709a4347d7424e0c` share tree
`a3acdad6461122085159dd44701bf7f1066d0254`. The Linux unified-conformance
debug server had SHA-256
`88b71f602ca60351e0964c248f8a0b150ab3a10542c76b115b801c7a265564a2`.
The runs used Boogie 3.5.5 and Z3 4.13.3.

## What the profiles cover

GNU gprofng sampled the SQLite server process only, excluding descendants.
Each denominator below is the profiler's sampled CPU total. Counts are
approximate, reconstructed from displayed seconds divided by the recorded
997 µs interval and rounded to the nearest sample. Percentages come directly
from the profiler. Inclusive rows overlap.

| Server scope | Sampled CPU | Approx. samples | In `replacement_catalog` | Share |
| --- | ---: | ---: | ---: | ---: |
| Syscall repin, frozen caller daemon | 18.896 s | 18,953 | 10 | 0.05% |
| Same daemon, verify after repin through shutdown | 2.460 s | 2,467 | 10 | 0.41% |
| Transitive graph, source daemon | 0.534 s | 536 | 1 | 0.19% |

The frozen daemon's ten catalog samples split between snapshot map clone
(2), candidate program clone (2), activation (3) and catalog construction
(3). All three construction samples reached BodyIndex rebuilding. The
whole daemon attributed 0.036 sampled seconds to all BodyIndex rebuilds,
including 0.003 under replacement. The transitive catalog sample reached
index rebuilding. A missing sample cannot establish zero cost.

The shorter window includes verification, the refused commit, inspection
and shutdown. It attributed 0.264 sampled seconds (10.74%) to
`stdio_entry::replay` through `Gate::check_sites`, and 1.823 (74.10%)
to `Gate::check_owner` including nested work. Neither is an exclusive
cost of cloning. The profiler recorded 77.783 user and 0.549 system CPU
seconds for the full frozen daemon, and 2.268 and 0.172 for the source
daemon. Sampling covered only part of that CPU time.

## Correctness and limits

The unprofiled [syscall repin](../build/server/tests/maintained_syscall_repin_e2e.py)
passed on File and SQLite with equal build inputs and receipts. It checked
the unchanged stdlib version, changed syscall pin, frozen hosted obligation
refusal, preservation of the live selection, cleanup edges and cold replay.
The [three-package graph](../build/server/tests/unified_transitive_e2e.py)
passed on both stores, including changed transitive resolution, stale replay,
missing providers and conflicting replacements. The control runner called
each test's existing Python entry function serially. Each store ran its own
transitive assertions. Only the repin returned receipts to compare.

Both SQLite profile runs passed. File profiling pilots stopped on the
profiler banner at daemon shutdown and do not count as passes. The SQLite
wrapper filtered that banner from stdout. Earlier control attempts lacked Z3
or returned an inconclusive proof under load. The successful controls used
the normal solver checks. Attempts to compile direct stage probes were killed
under memory pressure. The SQLite repin runner recorded 153,184 KiB maximum
child RSS across the run. This cannot identify the catalog's heap use or
stage peak. Concurrent work precludes comparisons of elapsed times.

## Retained evidence

The separately retained `spg079receipt.tar.gz` (285,014 bytes) has SHA-256
`24fc7f18d596a7081a299591e235e275b5cfdb63555d18bbac1d99db19675128`.
It contains the invocation scripts, control log `spg079orig3.log`, request
timestamps `spg079-R2.log`, SQLite summaries `spg079R2.txt` and
`spg079t2.txt`, and the caller report `spg079-replay.txt`. The archive
contains text reports. Raw gprofng experiment directories were not retained.

The recorded commands below use the original temporary paths. The working
directory was the isolated checkout, with Rust, Boogie and Z3 on PATH and
`DOTNET_PROCESSOR_COUNT=2`. The profiler wrapper selected only the
`frozen` or `source` state directory. The filter starts at the client
verify timestamp 3432.691219150 s minus the profiler start 3359.741932754 s.
A fresh run would require its own timestamps.

```sh
python3 -B /tmp/spg079orig.py /tmp/u079-build/debug/llmlang-server orig
LABEL=T2 python3 -B draft/build/server/tests/unified_transitive_e2e.py /tmp/spg079profile --state-store sqlite
LABEL=R2 python3 -B /tmp/spg079session.py
# Inside the wrapper, with the original daemon arguments
gprofng collect app -a off -F off -p hi -o /tmp/spg079-$LABEL.er "$bin" "$@"
gprofng display text -statistics 1 -functions -csingle llmlang_server::Server::replacement_catalog 1 /tmp/spg079-T2.er
gprofng display text -statistics 1 -functions -csingle llmlang_server::Server::replacement_catalog 1 -cappend llmlang_server::Server::from_catalog 1 -filters 'TSTAMP >= 72949286396' -functions -csingle llmlang_server::dependency_upgrade::Gate::check_owner 1 /tmp/spg079-R2.er
gprofng display text -filters 'TSTAMP >= 72949286396' -csingle llmlang_server::stdio_entry::replay 1 /tmp/spg079-R2.er
```
