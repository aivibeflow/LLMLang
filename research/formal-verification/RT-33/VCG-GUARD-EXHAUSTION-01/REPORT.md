# RT-33 exhaustive loop guards and backedge decrease

**VCG-GUARD-EXHAUSTION-01** · vcg-04-modular-generation c3 and c4, both open.
Exploratory compiler integration under [ADR-082](../../../../draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](../../../../draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
Main baseline 3ea0cc1181545f2a4d770d5d7ec8cc3eccb81a89.
The isolated branch research/vcg04-termination-613633d8 was checked with
git ls-remote after publishing the [protocol](protocol.md) and [inputs](cases.json)
at b4e49184b958a031b270baf9d28a361f92d72b8e and again after publishing
the [generator](../../../../draft/src/server/sequence_proof.rs), collector
and audit at a8dc5d9840f86ea7ede5daac2a51d32c9009baf1,
tree 54b841cbd89b3536d00c0ce7ac114107172c4841. One pass followed, no retries.

## Can decrease alone distinguish either guard error?

No. The [previous review](../VCG-RANK-ADMISSION-01/protocol.md)
requires strict decrease on continuing paths. The new opt-in MCP
`guarded_remaining` profile additionally requires the loop to enter with
positive remaining length and a false guard to imply exhaustion.
These are stronger specifications of exhaustive scans. They do not
constrain a successful return from inside the loop.

```mermaid
flowchart LR
  A[Stored first-byte implementation] --> B[Head invariant and parsed guard]
  B --> C[Entry positive and exit exhausted]
  B --> D[Body and per-path checks]
  C --> E[Ordered preview bound to ordinary query]
  D --> E
  E --> F[Exact pin and regenerated goals at commit]
```

The new checks use the invariant before any branch assumptions.
The [review](../../../../draft/src/server/obligation_review.rs) retains
the ordinary combined query digest, rule, implementation, run identities
and original verification gates. Default behavior stays unchanged.

| Stored scan | Entry failures / 45 | Exhaustion failures / 45 | SAT roles in preview | Commit |
|---|---:|---:|---|---|
| Normal | 0 | 0 | None | Accepted |
| Reversed operands and renamed locals | 0 | 0 | None | Accepted |
| Inclusive | 9 | 0 | Entry, body, preservation, rank domain | Refused |
| Premature | 0 | 36 | Exhaustion, exit | Refused |

[Raw MCP calls, stored programs and solver streams](raw.json) and
[recomputed results](summary.json) cover four isolated JSON catalogs.
The [audit](audit.py) interprets the stored comparisons at every legal
head through length eight, checks the guard claims against the emitted
wires, reconstructs the ordinary query and preview identities, and checks
the ordered roles. All 36 preview goals matched fresh Z3 replays.
The premature guard never enters under the invariant, so its decrease
check passes vacuously. Inclusive entry allows an out-of-range iteration
while still decreasing the integer measure. Nine altered rosters failed
before the two intact positive commits. Five offline evidence changes
(verdict, implementation, duplicate, omission and stale goal) also failed.
The finite head counts are exhaustive within that bound, with no
statistical extrapolation. Z3 replay shares the solver implementation.
This is neither a kernel proof of correspondence nor evidence for
arbitrary loops, recursive groups or changed providers. Next check a
multi-backedge exhaustive scan with a single stalled path and retain
separate decrease diagnostics for each path.

## Reproduce

Use a clean implementation checkout, Linux x86_64, rustc 1.91.1,
Python 3.12.14 and Debian Z3 4.13.3. Binary fingerprints are in raw.json.
The build completed with seven existing dead-code warnings. The separate
development test exited 0. Collection took 2.949 seconds wall time
including setup and teardown, and audit took 1.038 seconds. No failures
or unavailable cases. The table reports categorical controls directly.

```sh
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3
export Z3="$(command -v z3)"
study=research/formal-verification/RT-33/VCG-GUARD-EXHAUSTION-01
exe=draft/build/server/target/debug/llmlang-server
cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
python3 -B draft/build/server/tests/obligation_review_target.py "$exe"
out=$(mktemp -d)
timeout 300 python3 -B "$study/collect.py" "$exe" "$out/raw.json"
timeout 300 python3 -B "$study/audit.py" "$out/raw.json" "$Z3"
```
