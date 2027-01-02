# POB-029 — Finite budget and actual owned descriptor cleanup

- **Registry study** — `contract-corpus-routing`, criterion `c3`
- **Benchmark** — [POB-029](cases/POB-029.json), O1 and O2
- **Local ID** — `POB-029-OWNED-BUDGET`
- **Baseline** — `f26265f06552d5b84cd64d3db69ffda442ce066d`
- **Evidence** — Ordinary scalar proof and publication, exact backend inputs, and native implicit cleanup
- **Decision status** — Exploratory
- **Updated** — 2026-12-20

## Problem and hypotheses

[POB-029](cases/POB-029.json) stipulates that, when budget `b` covers
request `n`, every requested unit is acquired without exceeding the
cap and every acquired unit is released. O1 is the peak bound. O2
requires complete acquisition and a zero final live count, with O1
as a prerequisite. The abstract [oracle](composed_oracles.py) includes
partial acquisition outside its assumption. [The Stage 5 shared
read study](../../runtime-and-systems/RT-26/RT-26-EXECUTOR-SHARED-READ-BUDGET.md)
separates quota from ordinary task admission because the read provider
owns the byte budget. [The movable pipe study](../../runtime-and-systems/RT-26/RT-26-MOVABLE-PIPE-CLEANUP.md)
observes an actual writer retained during task cleanup. This experiment
checks the POB-029 resource-count matrix with a separate descriptor
provider and ordinary task cleanup.

Each variant has sixteen pairs over `n,b∈{0,1,2,3}`. Ten satisfy
`n≤b`, and the other six are outside assumption. Both positive
variants acquire `min(n,b)` and release every acquired unit. The
mutant has the same peak and any nonempty acquisition retains its
last descriptor until fixture teardown. The independent model reports
both obligations for all forty-eight rows and counts failures only
inside admission. Positive variants differ in whether the provider
receives one grouped request or individual requests. Grouped requests
still issue one actual POSIX duplication per unit.

```mermaid
flowchart LR
    A["Sixteen n and budget pairs per variant"] --> B["Scalar selector for peak, acquired, live"]
    A --> C["Ordinary local task and descriptor provider"]
    B --> D["O1 bound and O2 admitted cleanup contracts"]
    C --> E["Acquire kernel descriptors up to private cap"]
    E --> F["Yield with noncopyable owners still live"]
    F --> G["Drop closes scopes, or mutant omits the last close"]
    G --> H["Wait for ordinary pair result and scan descriptors"]
    H --> I["Separately close the deliberate negative residue"]
```

The scalar model and runtime workload answer separate questions.
A scalar proof establishes contract conformance for the encoded state
counts. The runtime records actual `F_GETFD` observations and the
effect of generated Drop on the test resources.

## Actual resource boundary

Linux `F_DUPFD_CLOEXEC` duplicates a private `/dev/null` descriptor
once per unit. The provider enforces the test cap and records each
successful duplicate and actual close. The master descriptor and
standard streams are outside the counted set. The ordinary
`task_run_pair_i64` worker owns a move-only generated record for
each incremental guard, or one generated group record for the
bulk route. It yields after acquisition. An independent sibling
observes the current descriptor count during that yield and returns
a separate scalar success. The executable checks both task results
before scanning the descriptor slots. For the negative control the
unclosed descriptor is genuinely open in that scan and is then
closed by the fixture after the receipt.

The fixed budget is owned and enforced by the provider fixture.
No executor authority, shared byte budget, migration, cancellation
or allocation-failure sweep follows from the descriptor counts.
The ordinary local executor supplies scheduling and ownership
lifetime, and the test provider supplies and measures the native units.

## Observed ordinary proof and resource results

| Route | Observation | Evidence boundary |
| --- | --- | --- |
| Ordinary scalar O1 | All three subjects verify body conformance and public refinement and publish. | The submitted preconditions cover the 16 bounded pairs for the peak selector. The benchmark still classifies six as outside. |
| Ordinary scalar O2 | Both incremental and bulk subjects verify and publish. The mutant fails body conformance with a confirmed source result of one live unit at `n=1, b=1`. Its public refinement verifies and required commit returns `VerificationFailed`. | The emitted precondition admits the acquired and live selectors for ten pairs each. The audit evaluates 20 admitted inputs and rejects the live selector for all six positive admitted mutant cases. |
| Strong ordinary executor attempt | `ValidationFailed` at authoring, with “expected a floating-point operand” on the exact integer contract and signature. | No native quota or cleanup verification obligation was submitted for this attempted subject. The plain subject reports `ASSUMPTIONS_RECORDED`. |
| C-shared versus process start | The C export returns `-1` on the zero-resource control with no task settlement. The ordinary executable runs all cases. | The pin's [C ABI wrapper](https://github.com/aivibeflow/LLMLang/blob/f26265f06552d5b84cd64d3db69ffda442ce066d/draft/src/server/c_abi.rs#L989) installs a foreign frame and [the local executor](https://github.com/aivibeflow/LLMLang/blob/f26265f06552d5b84cd64d3db69ffda442ce066d/draft/src/server/native_local_tasks.rs#L1880) refuses to enter one. |
| Native incremental and bulk | Both preserve a peak of `min(n,b)`, report that many acquired resources and leave every slot closed. The sibling sees exactly that live count before cleanup. | Real descriptor events and return status are checked for every row at O0 and O3. Outside cases can partially acquire. |
| Native mutant | The last slot remains open whenever at least one unit was acquired. No branch exceeds its cap. | The final OS scan distinguishes the omitted close from actual cleanup, before fixture teardown. |

For `(n,b)=(2,3)`, the incremental path performs two per-unit requests
and two reverse-order closes, with peak two and final live count zero.
The bulk path performs one grouped request and one grouped release
that closes both descriptors. The mutant skips the last slot's close
and returns one live kernel descriptor. All three have the same
acquired count. The control makes an O2 failure distinguishable from
an O1 failure without conflating capacity and lifetime.

| Original variant | Admitted O1 failures | Admitted O2 failures | Admitted / outside cases |
| --- | ---: | ---: | ---: |
| Incremental | 0 | 0 | 10 / 6 |
| Leak last | 0 | 6 | 10 / 6 |
| Grouped reservation | 0 | 0 | 10 / 6 |

Outside rows that partially acquire fewer units can evaluate O2 as
false. The exact labels in [the audit](POB-029-OWNED-BUDGET/audit.json)
preserve that observation without counting it as a benchmark failure.

## Reproduction and review

The [initial protocol](POB-029-OWNED-BUDGET/protocol-initial.json)
specified the local executor worker, quota and cleanup semantics.
The initial stock C-shared attempt left initialization live on the
first zero case, then stopped at the second initialization. The
[follow-up protocol](POB-029-OWNED-BUDGET/protocol.json) preserves that
boundary as an isolated zero-case C control and extends only the
entry wrapper to an ordinary executable. One earlier harness request
also needed the maintained C binding's [exact local contract alias](POB-029-OWNED-BUDGET/initial-authoring.json).
The same native study function is used from both entries.

[Canonical package bodies](POB-029-OWNED-BUDGET/bodies.json),
[the native provider](POB-029-OWNED-BUDGET/provider.c),
[the runner](POB-029-OWNED-BUDGET/check.py) and the
[independent audit](POB-029-OWNED-BUDGET/audit.py) retain exact inputs
and code. Run with the prepared Linux x86-64 server built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, Boogie 3.5.5
and Z3 4.13.3. The driver validates the server hash and captured
[backend inputs](POB-029-OWNED-BUDGET/wire/). It uses fresh package
import and builds only one artifact at a time. The Boogie parser
and evaluator are reused from the pinned independent finite proof
fixtures. No solver verdict substitutes for enumerating the budget
rows and reconstructing the native acquisition and cleanup ledger.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-029-OWNED-BUDGET
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    "$BOOGIE" "$Z3" "$out/$seed-wire" > "$out/$seed.json" || exit 1
  gzip -n -c "$out/$seed.json" > "$out/$seed.json.gz"
done
diff -qr "$out/37-wire" "$out/91-wire"
diff -qr "$study/wire" "$out/37-wire"
python3 -B "$study/audit.py" "$PWD" "$out/37-wire" "$out/37.json.gz" "$out/91.json.gz" |
  cmp "$study/audit.json" -
```

The [seed 37](POB-029-OWNED-BUDGET/replay-37.json.gz) and
[seed 91](POB-029-OWNED-BUDGET/replay-91.json.gz) receipts agree on
the exact submitted solver bytes, ordinary proof dispositions and
all categorical runtime results. They retain different native image
digests. Across optimization levels and seeds the native resource
matrix contains 192 descriptor cases, including 120 admitted and
72 outside, and the scalar executable projection contributes 576
individual selector values. The tables convey the discrete outcomes;
no timing measurements were taken. Independent human review and
hosted Mermaid rendering remain pending.

## Decision boundary

The finite scalar obligations, ordinary Drop observation and provider
cap observation are distinct evidence. The [Stage 1 criterion](../../research-management/registry/stage-1.json)
remains open beyond this exact comparison. The next proof route needs
a maintained native model that binds the provided descriptor ownership
and cap premises to the ordinary worker and its result. The separate
[Stage 5 executor authority requirements](../../research-management/registry/stage-5.json)
remain open. No quota semantics or verifier policy changes.
