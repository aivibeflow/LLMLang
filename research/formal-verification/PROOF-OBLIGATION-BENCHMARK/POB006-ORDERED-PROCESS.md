# POB-006 — Ordered one-close behavior through the ordinary process gate

- **Registry study** — `contract-corpus-routing`, criterion `c3`
- **Benchmark** — [POB-006](cases/POB-006.json), scoped O1
- **Local ID** — `POB006-ORDERED-PROCESS-01`
- **Baseline** — `3db116db5686e213c15240465a4b10269ee97a28`
- **Evidence** — Required process-case receipts, exact native compiler inputs and ELF identities, and actual descriptor states
- **Outcome** — Bounded ordinary admission distinguishes scope-correct cleanup from deferred cleanup
- **Decision status** — Exploratory
- **Updated** — 2026-12-20

## Problem and scope

The [earlier native study](POB006-NATIVE-OWNERSHIP-CLEANUP.md) recorded
ordered logical ownership events for every POB-006 input. Its ordinary
Toolchain reported an assumed foreign observer but produced no native
O1 proof. This experiment asks whether the maintained process-case
contract can make the same scoped ordering a required admission check
on the selected native executable and whether the observed resource
lifetime agrees with actual Linux descriptors.

The [seven original canonical bodies](POB006-NATIVE-OWNERS-01/bodies.json)
remain byte-for-byte the input templates. The [new process wrapper](POB006-ORDERED-PROCESS-01/bodies.json)
passes the original `n` and failure flag, with the length of the
process argument list encoding `2*n+failure`. It marks a second
boundary after the selected wrapper returns. Three candidates use the
same local archive and differ in the selected wrapper or the process
claim. The reference claim requires zero live descriptors at the
original inner marker. The truthful deferred claim explicitly allows
the newest descriptor to remain live at that marker for nonempty
failure and requires its close before the outer marker. Both claims
are positive statements about a precise scope and ordered trace.

The [observer](POB006-ORDERED-PROCESS-01/observer.c) opens a distinct
live private `/dev/null` descriptor on each acquisition event.
Every close checks that its corresponding ID is live, executes
`close` once and verifies the resulting `EBADF` with `F_GETFD`.
It also scans active descriptors when the finish choice is recorded,
at the original boundary and after the process wrapper returns.
The last scan requires a zero mask. A descriptor's bit is its
fixture acquisition ID, independent of its host file number.
The test never leaves the transferred owner orphaned.

```mermaid
flowchart LR
    A["Acquire private kernel descriptors"] --> B["Record normal or failure choice"]
    B --> C["Reference inner Drop closes every acquired descriptor"]
    B --> D["Deferred nonempty failure transfers newest owner"]
    D --> E["Inner Drop closes the older owners"]
    C --> F["Record actual inner-boundary descriptor mask"]
    E --> F
    F --> G["Drop a transferred owner at the outer scope exit"]
    G --> H["Record zero live descriptors after wrapper return"]
    H --> I["Ordinary process gate compares exact trace and status"]
```

On a normal return or empty failure, the deferred branch also follows
the reference cleanup. The process gate tests the exact observed
status, empty stderr and byte-for-byte stdout, which includes every
acquire, release and boundary mask.

## Gate outcomes and one-close observations

| Body and claim | Cases matching the claim | Inner O1 | Ordinary commit outcome |
| --- | ---: | --- | --- |
| Reference, zero live at inner boundary | 8/8 | 8/8 | Published with process execution and recorded assumptions |
| Deferred, zero live at inner boundary | 5/8 | 5/8 | `VerificationFailed`; the workspace remains open |
| Deferred, explicitly transferred at inner boundary | 8/8 | 5/8 | Published with truthful inner and outer observations |

Without the explicit `run_process_cases` invocation each candidate
reports `PROCESS_CASES_PENDING` and ordinary commit refuses. With
execution, the two truthful candidates report `TESTED_WITH_ASSUMPTIONS`.
The mismatched claim reports `REJECTED`. The formal result remains
`ASSUMPTIONS_RECORDED` in all three candidates, including the exact
foreign observer boundary. This distinction matches the stock
[process-contract dispatcher](https://github.com/aivibeflow/LLMLang/blob/3db116db5686e213c15240465a4b10269ee97a28/draft/src/server/lib.rs#L2337).

For three acquisitions followed by failure, the reference closes
2, 1 and 0 before the inner marker. The deferred body closes 1 and 0,
records live mask 4, then closes 2. The outer live mask is zero in
both. The same mechanism retains only the highest acquisition ID in
the two other failed strict cases. Every process observation, including
all rows where the strict claim fails, closes the full acquired set
exactly once by the post-wrapper boundary. The observer also reports
the full live set just after the finish choice. This ensures that the
checked cleanup ordering starts with actual open descriptors.

The [audit](POB006-ORDERED-PROCESS-01/audit.py) independently folds
both the claimed and observed streams. It checks acquisition and
release multiset equality, no duplicate release, every release after
its matching acquisition, all measured masks and exact order. It
also checks the selected implementation, contract and provided
process-case role from the ordinary report. The final two replays
preserve 48 individually recorded case rows across three candidate
claims and two seeds. Each corresponding commit separately makes its
ordinary process decision.

## Executable identity and reproducibility

The initial two complete replays are retained as
[seed 37](POB006-ORDERED-PROCESS-01/initial-37.json.gz) and
[seed 91](POB006-ORDERED-PROCESS-01/initial-91.json.gz). The [follow-up
protocol](POB006-ORDERED-PROCESS-01/protocol.json) records the same
experiment with a [forwarding rustc observer](POB006-ORDERED-PROCESS-01/capture-rustc.py).
It hashes the actual temporary process-case binary and generated Rust
source after compilation and before the Toolchain runs the executable.
This preserves the selected bytes' identities within the unchanged
process check. The observer records that there is no process
compilation for the pending check, and identifies the separate
verification and commit compilations for each executed claim.

The [seed 37](POB006-ORDERED-PROCESS-01/replay-37.json.gz) and
[seed 91](POB006-ORDERED-PROCESS-01/replay-91.json.gz) receipts bind
the exact ELF machine, generated Rust source hash and namespaced
static archive selection. Both deferred claims emit the same Rust
source bytes, and the strict and truthful outcomes differ at the
process rule. Whole ELF digests differ across compilations and remain
in the receipts. No executable is archived and the cause of this byte
variation was not investigated. The [generated audit ledger](POB006-ORDERED-PROCESS-01/audit.json)
agrees across the initial and final trials. The observed native profile
is ordinary Linux x86‑64 with the default unoptimized compiler mode.

Use the prepared Linux x86‑64 Toolchain built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1 and the
same ordinary verification environment. The [runner](POB006-ORDERED-PROCESS-01/check.py)
checks the known server digest and repository fixture identities.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-ORDERED-PROCESS-01
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    > "$out/$seed.json" || exit 1
  gzip -n -c "$out/$seed.json" > "$out/$seed.json.gz"
done
python3 -B "$study/audit.py" "$out/37.json.gz" "$out/91.json.gz" |
  cmp "$study/audit.json" -
```

## Evidence boundary

The selected maintainable gate is a bounded, executable ordered
cleanup obligation. It is neither an independently checked syscall
contract nor a symbolic proof of O1 for generated cleanup. The
backend still relies on the declared C observer boundary. The fixture
does not model interruption inside acquisition or close, kernel
failures, process interruption or concurrency. The next exact formal
check needs a maintained cleanup-aware proof obligation whose
generated trace can be matched to the ordinary Drop path and whose
primitive contract evidence can be independently discharged. The
[Stage 1 criterion](../../research-management/registry/stage-1.json)
remains open. Local links and evidence were checked; hosted Mermaid
rendering and independent human review remain pending.
