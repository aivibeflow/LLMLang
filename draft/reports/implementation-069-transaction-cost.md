# Request-local graph work during import and workspace transactions

Baseline `13494ae970c4fe7a2abe7b98df29693d69689a9d`.
Implementation `a87098307a4317b7d1af965bf2cfc03f1c0002c2`.

## Measurement and change

Profiling the maintained builtin, syscalls, stdlib and bootstrap_spg_framing
closure found 186 owner graph builds across four imports for 93 functions.
The stdlib and framing imports alone built 130 and 51. Other graph views
also repeatedly deserialized, checked and hashed the same unified FUNCTIONS
row, even when typed function validation was already memoized.

* Import now scopes the existing publication Views across validation,
  selection reconstruction and upgrade checks. The server and candidate
  remain immutably borrowed. Only that candidate and actual active unified
  snapshot references qualify. Transient comparison owners still build
  separately. The scope ends before activation. Selection projection,
  membership, lifecycle and live provider checks still run.
* The existing synchronous record validation scope retains successful
  unified in-memory function objects by storage key and full serialized
  manifest and row bytes. This includes exact registry, dependency pins,
  canonical AST, named text, contract and target. The table, wire profile
  and workspace publication flag are constant here. Graph-specific checks
  including signature lookup, byte-program calls and primitive ownership
  run again on each hit. The graph still inserts the object, resolves
  edges and checks its own publication. Stored graph loads and live byte
  comparisons retain their existing rules.
* The map retains up to 512 entries with an 8 MiB logical budget charging
  the key and twice the serialized input. This bounds retained inputs,
  without claiming an exact allocator footprint. Overflow and mismatches
  take the ordinary path. Nested requests start empty. Nothing is persisted
  or used as proof authority.

## Replay

Build both revisions with the same Rust profile from draft/build/server.
Use absolute paths to separate executables and a fresh output directory.

```sh
CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=128 \
  cargo build --locked --features unified-conformance --bin llmlang-server
cd tests
taskset -c 0 python3 -B verification_transaction_cost.py "$base" "$candidate" "$out" file &
taskset -c 2 python3 -B verification_transaction_cost.py "$base" "$candidate" "$out" sqlite --reverse &
wait
```

Linux HTTP MCP, 36 requests per binary per store. Cold, warm and restart
each reopen framing, explicitly put the same exact stdlib pin, repeat the
identical apply request with its idempotency key, verify and commit.
Restart uses a new daemon on the same store. A separate two-package Linux
case edits the selected I32 provider from 7 to 8 with its positive contract
unchanged. The caller fails with MissingDependency before explicit repin,
then verifies and commits. This edit exercises a small dependency graph,
not an edit to the maintained publication.

One CPU-pinned pair per store with opposite binary orders after compilation.
Times are summed daemon CPU / HTTP wall seconds, excluding child process CPU.
Combined covers imports and the three framing transactions. Apply and Commit
are subtotals of those transactions, excluding idempotent retries. Edit is
the separate 15-request scenario including initial publication and repin.

| Store and phase | Baseline | Candidate |
| --- | ---: | ---: |
| file Imports | 12.81 / 14.23 | 7.83 / 8.76 |
| file Cold | 21.61 / 22.17 | 16.25 / 16.79 |
| file Warm | 26.65 / 27.08 | 26.36 / 27.05 |
| file Restart | 18.55 / 19.03 | 15.05 / 15.47 |
| file Apply | 11.11 / 11.30 | 8.84 / 8.93 |
| file Commit | 30.27 / 30.77 | 23.65 / 24.21 |
| file Edit | 0.51 / 3.88 | 0.64 / 4.18 |
| file Combined | 79.62 / 82.52 | 65.49 / 68.07 |
| sqlite Imports | 10.77 / 11.51 | 7.82 / 8.56 |
| sqlite Cold | 15.78 / 16.03 | 14.61 / 14.94 |
| sqlite Warm | 15.87 / 15.95 | 13.32 / 13.45 |
| sqlite Restart | 16.16 / 16.28 | 12.29 / 12.46 |
| sqlite Apply | 8.95 / 8.96 | 6.46 / 6.47 |
| sqlite Commit | 19.35 / 19.46 | 16.48 / 16.67 |
| sqlite Edit | 0.49 / 3.50 | 1.17 / 5.58 |
| sqlite Combined | 58.58 / 59.77 | 48.04 / 49.41 |

The dominant repeated import work fell from 186 owner builds to 10.
Their elapsed time fell from 2430 to 149 ms on File and 1770 to 117 ms
on SQLite. Both stores built 148 graph function objects and reused 747
during imports. The three transactions built 947 and reused 3152, with
605 ms File and 371 ms SQLite spent encoding lookup inputs. Both sides
performed 119 dump scans and 148 full function validations on import,
then 136 scans and 947 validations during the three transactions.
These counts also matched a preliminary replay under concurrent build load.

Warm File elapsed time was essentially flat. Both small edit runs slowed.
On SQLite the first provider commit alone rose from 836 to 2573 ms,
including Boogie and Z3 from 491 to 1523 ms and probe input validation
from 97 to 381 ms. Encoding graph function keys took under 1 ms in that
commit. These are observations from one matched timing pair per store,
with no claim of a reliable small-edit speedup.

## Exact checks

* Each paired store compared 140 publication files including obligations
  and derived indexes. The timestamped, binary-specific verification_runs
  dump and its index are excluded. Apply retry responses matched exactly.
  The comparison checks returned revisions, identities, versions, imports,
  operation outcomes, admission obligation counts and all cache statistics
  and history misses. It excludes transient workspace IDs.
* Each journal contained 15 operations and 214 retained trace events.
  The bounded trace dropped 184 events per side. Every retained obligation,
  decision and outcome matched. Direct Z3 events matched in full.
  Sequence and batch contexts matched. The toolchain hashes for those
  routes and both the context and toolchain of Boogie receipt lookups
  changed as expected with the server executable. Import started 10
  direct Z3 checks and cold verification started 52. First commit reused
  52 local rows. Warm and restarted verify and commit started zero solvers.
  The separate edit workload started three Boogie batches. No package
  run or certificate recheck contributed to this comparison.
* The replay rejects a corrupted live dependency manifest. An additional
  verification_live_decode.damage pass per store rejected eight opens
  with modified or missing publication files and one commit with a damaged
  provider function dump. Both paired verification_provider_generation.py
  and verification_record_generation.py passed per store, covering changed
  provider requirements, target and ABI, failed commit, changed renderer,
  corrupt or lost generation data and proof loss. Missing derived data
  regenerates under existing rules.
* Eight record_checks library tests and 24 focused server tests passed.
  The server filters covered graph reuse, imported selection reconstruction,
  unified imports, rejected apply rollback, state write failure, unchecked
  verdict rejection and transaction recovery including competing writers.
