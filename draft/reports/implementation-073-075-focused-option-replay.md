# Replaying focused F80 discovery

Base `985aaea0823dc9d5aedfa484476291b0257f9cb8`. The
[previous replay](implementation-073-075-stdio-index-replay.md) saw two
SQLite omissions of try_to_i64_f80. Their failure logs were no longer
present. This investigation reproduced the symptom independently with
the saved binary, focused publication, regenerated index and three
Linux provider directories from that run.

## What failed

The [trace](implementation-073-075-focused-option-replay.json) records
the exact eight interface names, implementations, signatures, public
contract, selected versions, feature and proof identities. All runs used
the same four input directories by content. Unfiltered MCP enumeration
returned all eight. The stock server omitted I64 on the first, warm and
restarted File queries during a concurrent Rust build. SQLite ran second
and returned all eight. Earlier uninstrumented native replay on the same
binary succeeded on both stores.

A separate diagnostic build recorded the ordinary leaf verifier's return
immediately after check_plan. SQLite ran first, sharing one CPU with
the stdio witness. The first and warm filtered requests omitted both I64
and U64. Restart omitted I64. The first File query omitted I64, then the
warm and restart queries succeeded. The diagnostic build differed only
by local logging and was excluded from the fix.

Each of these six omissions coincided with a body_conformance UNKNOWN
for checked_integral_conversion and diagnostic `verification time limit`.
The [leaf check](../src/server/dependency_upgrade/effects/concrete/leaf.rs)
requires verified body and refinement. Discovery correctly excludes the
unproved candidate. A warm query can reuse successful checks while a
timed-out leaf still requires proof. The same failure occurred with both
stores and unchanged indexes. These observations explain a reproducible
omission mechanism. They cannot establish the exact verdict of the two
original requests without their logs.

## Change

For the one-F80 checked Option<I64> and Option<U64> body postconditions,
the [verifier](../src/server/floating_native.rs) specializes the existing
query by bits 77 through 65 of the packed input. The 16 disjoint cases
cover biased exponents 0x4000 through 0x403f, four per case. A further
case uses the conjunction of their negations. This covers every other
input, including signed zeros, unit magnitudes, subnormals, infinities
and NaNs. Sign and significand remain free.

Each case uses the original body constraints, contract domain and
negated full postcondition. Every case must be UNSAT. SAT still yields
a counterexample and UNKNOWN still blocks eligibility. The existing
family deadline, individual solver limits, receipt checks, native
compiler checks and discovery policy are unchanged. A preliminary
bit-vector tactic alone still timed out under load and returned UNKNOWN
for a bad signed minimum, so it was discarded.

## Reproduction

Use a unified-conformance server on Linux x86-64. Each invocation
requires a new output path. The driver retains the response for each
query before checking it. By default it authors the eight existing
providers through MCP. To repeat with identical historical run IDs,
pass `--libm DIRECTORY` pointing at the same focused unified publication
with its regenerated feature index.

```sh
S=draft/build/server/target/debug/llmlang-server
T=draft/build/server/tests
D=$(mktemp -d)
python3 -B "$T/focused_option_replay_e2e.py" "$S" "$D/file-first"
taskset -c 0 python3 -B "$T/current_stdio_catalog_e2e.py" "$S" &
witness=$!
taskset -c 0 python3 -B "$T/focused_option_replay_e2e.py" "$S" "$D/sqlite-first" --sqlite-first
wait "$witness"
```

## Results

The stock File-first replay is labeled `baseline` in the trace. The
diagnostic SQLite-first run is `traced2`. The final server ran three
pairs in fresh state directories, each with a second daemon on the
same durable state. `clean` ran File first on CPUs 1 through 4.
`loaded` ran SQLite first on CPU 0 alongside the stdio check.
`new-author` staged a fresh publication on CPUs 1 through 4. The latter
changed only the two per-run history files. The native witnesses and
other pairs ran concurrently. Timings are observations under these
conditions, not a performance guarantee.

* All 18 filtered first, warm and restart queries returned the same eight
  ordered records, including the original successful eligibility and
  verification context hashes. All six unfiltered queries returned all
  eight signatures. Removing only lang.type.i64 returned exactly seven
  in each pair and store. All six live stale-version controls failed.
* Twelve mutated workspaces failed verification, filtered discovery and
  commit. I64 returned zero for the signed minimum, with F80 input
  `0xc03e8000000000000000`. U64 dropped the zero result. Z3 produced
  counterexamples for both. The independent f80_integer_option_symbolic
  check passed eight widths and signedness combinations and found all
  three deliberate errors.
* The focused native replay passed 1,603 observations at each of O0
  and O3 in each store, 6,412 total. The current stdio replay matched
  the four proof inputs and emitted source at both optimization levels
  on both stores. It retained unchecked package status and refused the
  eight missing or stale obligations. The maintained-feature check
  matched the previous 25 generated indexes and rejected all 50
  wrong-version imports without publishing state.

The comparison digest for the seven-record response is SHA-256 of the
ordered matches serialized as compact JSON with sorted object keys.
The trace keeps each selected public binding once and records missing
names per request. No catalog contents changed. Unexpected future
timeouts must still withhold eligibility.
