# RT-33 exhaustive loop guards and backedge decrease
> **Evidence correction — development validation only.** I collected the
> four cases without coordinator approval after publishing the protocol.
> Publication established order only. The run does not count as approved
> registered research, a criterion verdict or completion evidence. Both
> c3 and c4 remain open. This correction preserves all original observations
> and supersedes any stronger interpretation of the report or index links.
> No cases were repeated to change this classification.

### Provenance

All times below are UTC on 2026-12-26. Git times are local commit times.
The original session confirmed each of the first two remote heads with
git ls-remote after pushing and before collection. Exact remote publication
timestamps were not recorded.

| UTC | Record |
|---|---|
| 20:56:14 | Protocol and cases committed at b4e49184b958a031b270baf9d28a361f92d72b8e, then pushed and verified before implementation edits |
| 20:58:42 | Implementation, collector and audit committed at a8dc5d9840f86ea7ede5daac2a51d32c9009baf1 after the development integration test, then pushed and verified |
| 20:58:49.474237805–20:58:52.009860696 | Original collector output file birth and last modification in the development workspace |
| 20:58:50.016566–20:58:51.695225 | First and last verification run times in raw.json, rounded to microseconds |
| 21:00:57 | Original observations and report committed at e2f821cc4c8e599bcb8e9613ad14f7ecebb6fd51 and subsequently pushed |

The original workspace output and committed raw.json have SHA-256
`7e1419447a3b7c904d74f51c051bbc3c372fdff7d065c6d62512dfeac7d4c53c`.
The original report follows unchanged.

---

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
