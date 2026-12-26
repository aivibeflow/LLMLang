# U135 reachable proof graph and named-text replay

Partial engineering evidence for the unified candidate. The earlier
[50671aae baseline](../checkpoint-50671aae/README.md) is unchanged.
The initial [protocol](protocol.md) was committed at 65c59e8b and the pilot
amendment at 1fd0195f before collecting the matched trials. The first
checkpoint is a local preregistration in branch history. This is a Linux
debug study with the unified-conformance feature enabled, outside the
production adoption decision.

## Results

**Named index time fell by 65% and sampled RSS growth fell by 77% in
the isolated loop. No end-to-end workspace speedup was established.**
The [stage tables](observations.md) give arm medians and medians of
within-pair B minus A differences, in milliseconds unless marked KiB.
A is instrumented 1fd0195f, B is 4550a1cb. All three pairs agreed across
25 stages on checked identities, verification behavior and cache counts.
All 42 replay mutations were refused. Compressed record SHA-256 is
`1fb7b99787a345daff56735983f56b895f028098dfc29a98e3300d6bfe0918aa`.

* Sixty named rebuilds went from 5272.481 to 1855.448 ms. All pairs
  improved. Final RSS growth was 2500 versus 568 KiB in each pair.
  Without named metadata the same work took 1772.877 versus 580.773 ms,
  with 4 KiB RSS growth in both. Both semantic validation and text replay
  benefit. The remaining positive growth keeps the lifetime question open.
* Summed wall time for the 25 measured requests changed by +1137.046,
  −2642.086 and +255.245 ms. Initial consumer verify, repeat and commit
  were slower by paired medians of 622.259, 241.017 and 211.010 ms.
  The initial solver interval alone increased by 369.520 ms. These small
  samples cannot assign the differences to the change. The largest
  sampled RSS median went from 117660 to 117372 KiB.
* First consumer verify had 6 generation hits and 102 misses, with 2
  verdict hits and 99 misses. Both repeat and commit had 7 generation
  hits and 101 verdict hits with no misses or solver search. The replacement
  provider had 2 verdict hits and 1 miss. Repinning had 4 generation hits
  and 104 misses, yet 101 verdict hits. The retained public guarantees
  remained exact. Both clean recoveries reproduced the 101-member closure
  and initial 2-hit, 99-miss verdict split.
* On the B arm repeat, three Boogie version probes totaled a median
  633.777 ms, three Z3 probes 17.101 ms, fingerprinting 33.391 ms and
  deriving keys and restoring receipts 33.278 ms. Repeat wall time was
  2217.677 ms. These measurements do not explain the full residual.
  Keep probes mandatory. Investigate a separately validated batched
  provider path and remaining repeated graph validation before any broader
  optimization. Release builds, large external fan-out, deep call chains,
  certificate backends and process-tree memory remain open for U135.

## Work and interpretation

The authored library exposes one ordinary named root. It makes 98 exact
local calls and two cross-package calls, then returns the second imported
result. Each leaf returns a distinct nonnegative I32 literal. Every body
and interface promises a nonnegative result. The closed expected result
is 1 before substitution and 1001 after. This is a wide graph with simple
arithmetic. Every edge is reachable in the straight-line source, though
only the last contributes to the returned value. The measured build closure
is the portable publication projection, without compiler or native timing.

The provider and consumer are separately verified twice then committed.
The consumer is opened again, verified twice and recommitted. The provider
is replaced under the same public contract and the consumer repinned.
Two separate clean daemons import copies of the original publications
without state, local receipts or derivations. Import itself checks providers
so the first consumer verify after import is already warm for two verdicts.
Each arm uses its own private state and HTTP session. The client retains
compact measurements and identities, not prior verify response trees.
The daemon's normal retained history stays enabled. There is no OS cache flush.

The replay checks closure sets, body proof source hashes, package versions,
tool versions and digests, counts, provider proofs and verification contexts.
The dependency report has 28 target-specific records for two selected
implementations. Substitution changes one implementation proof and all
selection contexts. The 99 local procedures keep identical Boogie source
and valid premises. The newly selected body requires its own successful
proof. The root mixes direct calls and qualified calls, so the modular-only
shortcut is inapplicable. Reuse after repinning still pays for regeneration.
The provider publication also retains the previous unbound function for
verification. It does not enter the two-member provider closure.

The cache counters cover the whole verification request, including provider
checks. The local report's 198 reused procedures count 99 body and 99
refinement procedures. Domain checks are tracked separately. No certificate
is generated, replayed or rechecked on this Boogie path. A zero certificate
count is not evidence of a successful certificate lookup. The study does
not test certificate-bearing backends.

## Narrow change

FunctionIndex now validates each row through SemanticFunction::from_row
and passes that owned value directly to private insertion and warning
helpers. The public object-based insert and warning entry points still
validate independently. The server uses the row entry point for catalog
and staged duplicate indexes. No validation result survives a call.
Collision checks, immutable payload conflicts, ordering, candidate
compatibility and transactional behavior are unchanged. No proof input,
cache lifetime, toolchain check, solver call policy or eligibility rule
was changed. The common instrumentation adds a single journal interval
around query-key derivation and receipt restoration.

The retention treatment loads the same published 100-function fixture
once per process. Each of six consecutive windows drops ten freshly rebuilt
indexes on the same thread. From the call paths this changes 18,000
validations to 6,000 per named run. The control removes only optional
named metadata from copied rows, leaving typed AST and identity validation
active. It is an attribution experiment and never a publication shortcut.
This change reduces repeated parsing. It cannot release the proc-macro2
source map, establish bounded lifetime memory, or eliminate unrelated
validation elsewhere.

## Reproduction

Use Linux x86-64, rustc 1.85.1, Boogie 3.5.5 and Z3 4.13.3 with the
repository test environment enabled. At 1fd0195f (A) and then the candidate
(B) use the same checkout path. Build and save each pair of executables
before switching. From the repository root, with arm set to a or b, run

```sh
study=research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/reachable-1fdbc716
(cd draft/build/server && cargo build --locked --offline --features unified-conformance --bin llmlang-server)
cp draft/build/server/target/debug/llmlang-server "/tmp/server-$arm"
bash "$study/compile.sh" "/tmp/index-$arm"
```

Use a clean target directory or a single matching rlib for each dependency.
From the candidate study directory run

```sh
work=$(mktemp -d)
fixture=$(python -B fixture.py /tmp/server-a "$work/state")
bash pairs.sh /tmp/server-a /tmp/server-b /tmp/index-a /tmp/index-b "$fixture" "$work/samples"
python -B check.py "$work/samples" "$work/raw.json.gz"
python -B check.py raw.json.gz | diff -u observations.md -
python -B controls.py /tmp/server-b
```

The raw data include nanosecond durations, not nanosecond accuracy.
Nested event rows are count and summed duration in ns per request.
They overlap and must not be added. The receipt interval includes key
construction, integrity checking, file reads and restoration. It excludes
tool discovery and fingerprinting. VmRSS and VmHWM are daemon-only Linux
procfs samples in KiB taken around each request. HWM readings sometimes
decreased in this environment. Use largest sampled RSS as a lower bound,
not a true peak. No process-tree memory, solver RSS or live Rust heap is
inferred. Compiler artifacts, state paths, daemon tokens and timing journal
paths are deliberately private to each process. No cross-binary cache
sharing is assumed.

## Correctness controls

* The candidate at 4550a1cb passed eight semantic identity tests including
  wrong key, forged body hash, mismatched canonical text, changed payload
  under one ImplHash and unchanged index after each rejection. The HTTP
  duplicate discovery suite passed on both file and SQLite storage with
  restart, compatibility classifications and rollback.
* The separate [controls](controls.py) reused an equivalent proof across
  packages. A changed body and a changed postcondition each produced
  one verdict miss and failed verification. The original still hit.
  The existing solver substitution exercise changed a Z3 wrapper without
  changing its version and invalidated the verdict. The existing two
  provider-admission tests marked toolchain-required passed explicitly
  with Boogie and Z3, including provider rechecks on a caller cache hit.
* The Boogie lowering unit test changes the target premise from Linux
  x86-64 to Linux AArch64 and checks unequal receipt keys despite identical
  generated source. This is a lowerer and key control only. The matched
  graph uses portable I32 semantics. No cross-target execution is inferred.
  Existing tests passed for truncated platform scope, generation eviction
  and failure, corrupt receipts and imported uncertified evidence.
* The independent [mutation checks](compare_mutations.py) alter a closure,
  a generation count, a selected provider record, a changed-body miss, a
  source digest, a certificate counter or a recovered version. Replay with
  `python -B compare_mutations.py raw.json.gz`. These test observation
  consistency and cannot establish solver correctness.

The retention driver executable SHA-256 values were
`82243c3aa30fd6085d3c0a3affaae9c6647c9fbd472117c1f4bcd1d995499a11`
for A and `7179fc07340bdb577947ebc27920a21e5d8f9ba8efb13856cff95b9e5a363545`
for B. The [raw records](raw.json.gz) include server executable digests.
The first A trial was saved before candidate compilation. The pair driver
resumed with B1 after tests, then ran B2, A2, A3 and B3 sequentially.
Index trials are separate processes in the same order, named first and
metadata-free second. Toolchain-private process identities are deliberately
not normalized. Only public evidence is compared across arms.
