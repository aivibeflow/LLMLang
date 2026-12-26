# Exact live reads for maintained parameter discovery

Base `60c5390d2803ed8ec338a3d5fd19ddfe9a99396b`. The
[maintained search report](implementation-054-maintained-search.md) describes
the original failure, selected graph, row counts and result digests.

## Read boundary

A search resolves the selected provider closure once. For each current base and
transitive provider the daemon reads package.pb, checks for conflicting metadata
and compares name and complete selection with the active catalog. The SPG
reader checks the manifest against supported versions, requires the closed
table set, reads and validates each mandatory index and compares its entries
to the successful scan. Every dump must match in size, magic, frame headers,
content hashes and compressed bytes through EOF. The decoder captures the bytes
from the same reader that validates the records, avoiding a second open to
construct a fingerprint. No file timestamp or inode participates in reuse.

The server retains up to eight decoded unified inputs in process memory.
Only a complete capture can be reused. The total dump size per retained scan
is limited to 16 MiB. Larger inputs use ordinary streaming validation.
Decoded rows and indexes require additional memory. The server compares the
retained program with the current catalog including verification history,
independent of VersionHash. An input change either fails validation or goes
through full decoding and graph checks followed by comparison with the
catalog. A change to selection alone also invalidates reuse. The derived
feature index is checked on every query, including its existing missing-file
behavior. A restart discards all retained parses. Proof decisions, selection
results, cursor validity and pages are recomputed. This preserves the
existing live-read boundary without providing atomic snapshots against
concurrent out-of-band writers.

## Reproduce on Linux

Use the same Cargo settings as the maintained search report for both
binaries. From draft/build/server use a fresh directory for the first run.
The timing driver expects already restored private states. It opens a new
server per graph and store, inspects the selected inputs before timing,
and checks the base inventory and raw rows after search. Each timing row
contains profile, store, root, page count, daemon user plus system CPU seconds
from procfs and elapsed client seconds. Import, daemon startup and the
surrounding inspections are outside the timed search. The latter do not
populate the discovery scan. Timings include the first full discovery decode.
Wall time also includes Python and HTTP overhead.

```sh
work=$(mktemp -d)
python3 -Bu tests/maintained_parameter_search_e2e.py "$base" "$work/catalog"
python3 -Bu tests/maintained_parameter_timing.py "$base" "$work/catalog"
python3 -Bu tests/maintained_parameter_timing.py "$changed" "$work/catalog"
python3 -Bu tests/maintained_parameter_repin_e2e.py "$changed" "$work/repin"
python3 -Bu tests/unified_parameter_discovery.py "$changed"
python3 -Bu tests/unified_concrete_eligibility.py "$changed"
touch "$work/timing.jsonl"
LLMLANG_TIMING_JOURNAL="$work/timing.jsonl" python3 -Bu tests/maintained_parameter_timing.py \
  "$changed" "$work/catalog" --profile linux-core --store file
```

The journal's discovery category times live inputs, graph combination,
and result sorting and pagination. Table decode and feature derivation
are nested inside live inputs. The latter two stages run on cold reads
or after invalidation. Separate eligibility checks still apply for filtered
queries. All catalog-scale timings here are for unfiltered inventory.

## Evidence

The binaries used the same locked dev opt-level 1, debug 0, 128 codegen
units and unified-conformance feature. The ordinary File and SQLite states
were restored by MCP and reopened in independent processes. Each run used
seven matches per page. Timings are single observations on a shared four-CPU
allocation with overlapping builds and test jobs. Wall time varies with
load. CPU is the more useful comparison. These runs cannot be compared
directly to the old unguarded query, which omitted live checks.

A separate journal-enabled File run took 10.893 seconds for libm. In its
55 live checks, one initial full table and graph decode took 3.0941 seconds
and one feature derivation took 0.0624 seconds. The entire first live check
took 3.1695 seconds. The next 54 live checks together took 1.8423 seconds.
Combining the selected graph on all 55 pages took 2.9206 seconds and
sorting and pagination took 0.0061 seconds. These stages do not include
all work, such as signature matching, protocol framing or client checks.

The unified SPG suite passed 43 tests, including all mandatory dump/index
pairs, modified compressed bytes and unsupported versions. The MCP
continuation test changes bytes in place while preserving file length,
inode and modification time. It probes extra tables, ambiguous metadata,
missing indexes, mismatched verification history and incompatible layout
files on private copies. Optional missing features remain reconstructible
without writing the sidecar.

The libm row is included in linux-core. CPU and wall columns are seconds.
Totals sum the individual root timings on each backend.

| Graph or root | Store | Pages | Base CPU | New CPU | Base wall | New wall |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| libm | file | 55 | 135.04 | 7.35 | 145.365 | 10.805 |
| libm | sqlite | 55 | 121.38 | 6.22 | 128.195 | 11.179 |
| linux-core | file | 114 | 160.49 | 12.75 | 177.025 | 17.643 |
| linux-core | sqlite | 114 | 139.09 | 12.08 | 150.273 | 21.969 |
| darwin | file | 14 | 1.97 | 0.52 | 2.511 | 0.777 |
| darwin | sqlite | 14 | 1.17 | 0.46 | 1.521 | 1.007 |
| linux-examples | file | 135 | 90.18 | 14.93 | 186.718 | 27.224 |
| linux-examples | sqlite | 135 | 94.82 | 14.36 | 159.578 | 22.195 |
| linux-syscall-examples | file | 28 | 2.63 | 0.21 | 3.431 | 0.395 |
| linux-syscall-examples | sqlite | 28 | 1.81 | 0.15 | 2.396 | 0.291 |
| linux-framing | file | 128 | 474.08 | 27.27 | 720.054 | 27.434 |
| linux-framing | sqlite | 128 | 509.63 | 26.63 | 757.990 | 26.963 |
| All | file | 419 | 729.35 | 55.68 | 1089.739 | 73.473 |
| All | sqlite | 419 | 746.52 | 53.68 | 1071.758 | 72.425 |

The complete comparison matched all 1,043 exact rows across 377 multisets
and 419 pages per store, including 16 multi-page groups. The ordered result
digests, VersionHashes and table oracle are unchanged. The compatible stdlib
repin invalidated the previous cursor with the same caller VersionHash
and result rows, including after restart. Both stores passed the selected
caller checks at Linux O0 and O3 for 180 observations combined, plus the
existing parameter discovery and concrete eligibility suites. Darwin was
queried for metadata only. No new libm proof campaign was run.
