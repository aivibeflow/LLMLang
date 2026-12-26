# Boogie input preparation and local proof lookups

Baseline `626f699b0165aefb988bd3a67ff19f74de66e732`.
Implementation `ccd3de8f497cf6f2f50c7e2f3ff6beda2ac0ae3b`.
Linux x86-64, Boogie 3.5.5.0 and Z3 4.13.3.

## What can safely be reused

The existing scalar projection cache binds the language edition and registry,
version and entry, checked functions, interfaces, contracts and rules,
bindings, obligations and public declarations. Per-function Boogie chunks
already bind the name, full function including platform premises, contracts,
consumed callees and error labels. Both use the existing bounded store and
server digest. Even on a disk hit the assembler reconstructs each query from
the current support text, parameters, result, body, target premises, contracts,
normalized procedure declarations and required callee declarations. Provider
admission remains independent of the caller.

[Prepared](../src/server/boogie_verify.rs) now derives the source hash and
both the modular and canonical receipt query digests at assembly. It retains
them in the projection's existing in-memory OnceLock alongside the source
and unverified checks. This releases the expanded proof inputs. The
portable caller still takes its exact proof input before preparation.
No prepared digest, toolchain, proof status or selected provider evidence
is deserialized into this slot. On restart the server uses current
projection and chunk inputs and derives the digests again. Each lookup
combines the canonical query digest with the current proof scope before
reading and validating the receipt. The query and receipt domains,
preimages and storage format did not change.

The [probe](../src/server/boogie_verify/probe.rs) previously took an extra
metadata snapshot of each file after digest validation. Now the batch
returns the exact identities it already checked before and after hashing.
This also avoids pairing a later inode with earlier bytes. Each identity
includes device, inode, length, modification and change timestamps. The
219-file test installation and 21 successful snapshots imply 4,599 fewer
metadata calls per measured arm by inspection. Current discovery and
the two batch identity checks remain mandatory. The one-entry request
scope compares sorted native environment bytes and exact server and
toolchain inputs directly. Its digest serializes the same v2 tuple
without constructing a JSON number object per byte.

A successful version response from the previously recognized apphost
is still shared only within one synchronous verify or commit after
revalidation. New requests resolve paths, commands and environment anew.
Managed files and runtime discovery still run. Each plan probes Z3
separately and fingerprints its loaded mappings. A fresh solver batch
still requires a post-search toolchain match before saving receipts.
Arbitrary wrappers and changed installations can depend on untracked
inputs. Reusing a prior daemon request's version response or inferring
loaded Z3 dependencies from an executable digest alone would lose those
checks. This is the remaining major cost. No solver, certificate or
publication rule changed.

## MCP evidence

Each nine-request sample follows authoring the existing unified cycle
consumer and its provider, then applying the stock calculator functions.
It includes calculator cold verify, three warm verifies, commit, selected
consumer verify and repeat, then both after daemon restart. Setup,
negative controls and the named repin suite are outside the timing sums.
The calculator Boogie source digest was
`d49f0986e75d2c56ddcc2754a1361cc09ce2598a29e6614ba6f86e70c526b4be`
and the consumer digest was
`8357f4bbb1b552f3acb4e34479ffe9c78855349bb67fb02d2cdab7d6d8667766`.
All compared reports, procedure checks, source digests, versions, tools,
ordered obligation digests, decisions, outcomes and cache counters matched.
The different server digests and environments produced distinct toolchain
and receipt keys. Within each arm those keys matched through restart.

Each arm made 36 procedure receipt lookups, with five cold misses and
31 hits. There was one Boogie batch and no direct Z3 proof starts,
certificate operations or package/local history hits in those requests.
The original code constructed and hashed 36 canonical receipt queries.
The candidate prepared 12 across four assemblies (five cold, five on
restart, two selected on restart). The first selected plan was already
prepared during setup. All five calculator chunks were generated on
cold verify and zero on restart. Scalar projections were already
available from apply or recovery. There were nine Boogie version processes,
12 Z3 version processes, 12 eligibility fingerprints and 13 live Z3
fingerprints including the post-search check per arm, in both builds.

## Timing

Milliseconds, elapsed / daemon CPU in the phase and total columns.
Child process CPU is excluded. Warm is the median of three calculator
repeats. Consumer is the second selected verification. The total also
includes the first selected verification. The final four columns give
cumulative elapsed milliseconds for Boogie version, input validation
for version sharing, query preparation and receipt lookup, respectively.
AB ran baseline first and BA ran candidate first.

| Order | Store | Build | Cold | Warm | Commit | Restart | Consumer | Consumer restart | Total | Version | Validation | Prepare | Keys |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| AB | file | after | 1077/60 | 226/30 | 292/50 | 391/230 | 300/40 | 271/40 | 3291/570 | 1781.36 | 111.79 | 1.13 | 2.72 |
| AB | file | before | 987/40 | 269/40 | 359/50 | 521/270 | 360/40 | 355/60 | 3581/610 | 1987.27 | 173.76 | 0.0 | 12.58 |
| AB | sqlite | after | 1144/50 | 240/30 | 274/50 | 418/240 | 304/50 | 292/50 | 3428/590 | 1891.05 | 115.0 | 0.97 | 3.72 |
| AB | sqlite | before | 1015/30 | 242/30 | 383/40 | 558/240 | 305/40 | 347/50 | 3626/540 | 2119.23 | 184.11 | 0.0 | 7.76 |
| BA | file | after | 1042/40 | 230/40 | 397/90 | 518/240 | 236/50 | 269/50 | 3607/710 | 1987.3 | 163.44 | 0.69 | 5.13 |
| BA | file | before | 1085/50 | 254/40 | 550/110 | 549/280 | 246/50 | 263/40 | 3747/710 | 2037.13 | 194.26 | 0.0 | 13.84 |
| BA | sqlite | after | 991/80 | 224/30 | 512/160 | 414/230 | 234/40 | 317/70 | 3420/710 | 1792.47 | 169.41 | 1.08 | 4.18 |
| BA | sqlite | before | 965/50 | 225/40 | 267/50 | 416/220 | 263/40 | 253/40 | 3220/590 | 1754.61 | 160.42 | 0.0 | 9.91 |

The keys column includes live receipt reads, decoding, integrity checks
and restore. In the baseline it also includes query construction and
hashing. In the candidate add the separate preparation timer for that
work. The source hash now moves into preparation. The largest remaining
wall-time contributor was the independent managed version launch.
Run order and concurrent compilation affect elapsed times, so the table
does not establish a general speedup.

## Refusals and recovery

Each pair also ran a candidate-only private installation test. Removing
the executable blocked verification and commit with zero receipt hits.
Changing bytes under the same executable path forced a new batch and
changed the proof keys while retaining all five obligation digests.
Restoring the original executable recovered all five receipts. Damaged
generation slots forced regeneration, with successful proof checks still
available. Damaged proof slots and an environment change each required
a new batch. These tests used a private Linux apphost and a link to the
original managed store. They never modified the installed tools.

Both stores additionally passed unified_duplicates_e2e.exercise and
unified_selected_repin_e2e.platforms. They covered changed scopes and
false contracts, blocked stale proof selection, compatible repin with
identical modular query hashes, incompatible feature changes, stronger
caller guarantees, cold import and selected Linux execution. Non-host
target coverage was metadata only. Twelve focused Rust tests passed,
including old and new digest preimages, changed platform premises,
registry, toolchain and raw environment bytes, and replacement during
hashing.

## Reproduction

Build both revisions with the [sequence report](implementation-069-sequence-generation.md)
settings. With absolute binary paths and the recognized Linux installation
on PATH, from draft/build/server run

```sh
work=$(mktemp -d)
for store in file sqlite; do
  python3 -Bu tests/verification_boogie_preparation.py "$base" "$candidate" "$work/ab" "$store" || exit 1
  taskset -c 0 python3 -Bu tests/verification_boogie_preparation.py "$base" "$candidate" "$work/ba" "$store" --reverse || exit 1
  PYTHONPATH=tests python3 -Bu -c "from unified_duplicates_e2e import *; exercise(Path('$candidate'),Path('$work/admit-$store'),'$store')" || exit 1
  PYTHONPATH=tests python3 -Bu -c "from unified_selected_repin_e2e import *; platforms(Path('$candidate'),Path('$work/repin-$store'),'$store')" || exit 1
done
cargo test --locked --features unified-conformance --lib -- boogie_verify:: boogie_lower:: z3_solver::fingerprint_tests proof_receipts:: proof_derivations::
```

The driver writes metrics.json with per-phase timings, counters, selected
checks and hashed proof identities under each before/after directory.
The original AB measurement ran both stores concurrently while unit
tests compiled. BA ran one store at a time on CPU 0 after compilation.
No full matrix or external certificate evaluation was performed.
