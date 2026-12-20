# RT-26 — Timed completion, cancellation and a live pipe across movable cleanup

- **Registry study** — `runtime-budget-settlement`, criteria `c2` and `c3`
- **Local ID** — `RT26-MOVABLE-PIPE-CLEANUP-01`
- **Baseline** — `bca03c57a5e3ea9eee960cc7916637c314990f41`
- **Evidence** — Ordinary native scoped tasks, actual Linux pipe state and host clock observations
- **Outcome** — Observed one-shot settlement, and refuted the expectation that the first cancellation request must refuse during paused lexical cleanup
- **Decision status** — No decision requested

## Problem and test

The [five-byte case](RT-26-EXECUTOR-SHARED-READ-BUDGET.md) observes
executor cancellation with a research provider accounting for credit.
The [cancelled offload replay](RT-26-CANCELLED-OFFLOAD-DELIVERY.md) keeps
one receipt pending while a separate blocking worker holds a delegated
operation. This experiment instead uses ordinary dynamically submitted
movable children in one scoped executor. It checks whether a timed
observer can distinguish result readiness from ownership of a real
native resource and whether a second child can settle while the first
child's cleanup is in progress.

A hosted package starts a child, which moves from the origin worker to
the destination worker and acquires an ordinary noncopyable owner for
the sole write end of a private pipe. The child waits behind a gate
through timed scheduler sleeps. In the normal path, the observer opens that
gate. The child writes the two bytes `OK` and starts implicit lexical
cleanup on the destination before returning 2. In the early-cancellation
path, the observer instead requests cancellation while that gate remains
closed, and the child reaches cleanup without writing. The cleanup
function takes a second gate before actually closing the writer.

An observer tries an 8 ms completion wait twice, once before initiating
the chosen branch and once while cleanup is paused. Another child is
separately submitted and returns 23 during paused cleanup. A timed
observation or taking a still-pending result is separate from cancellation.
The cancel calls themselves happen in explicitly marked observations.

```mermaid
sequenceDiagram
    participant P as Scope and observing threads
    participant A as Resource-owning child
    participant B as Independent child
    participant K as Private pipe
    A->>A: Move to destination and hold writer
    P->>P: Timed completion wait expires while writer is live
    alt Normal return path
        P->>A: Open the work gate
        A->>K: Buffer two bytes
    else Early cancellation path
        P->>A: Request cancellation while work gate stays closed
    end
    A->>A: Enter gated cleanup with writer still open
    P->>B: Submit independently on origin worker
    B-->>P: Settle result 23 once
    P->>P: Timed wait expires while cleanup is held
    P->>A: Try cancellation, then release cleanup gate
    A->>K: Close writer
    A-->>P: Settle normal or cancelled result once
    P->>K: Read buffered bytes and EOF
```

The pipe is nonblocking. `FIONREAD` measures bytes currently queued
and `poll` reports peer hangup on the read end. Neither observation
consumes data. A final actual read verifies the bytes and EOF. The
fixture records every relevant control point with a Linux thread ID
and two clock samples. Stable case and actor labels exist only in the
fixture. Its reports do not expose the executor's internal slot or
generation identifier.

## Results

| Observed condition | First request during normal lexical cleanup | Early request before release of the work gate |
| --- | --- | --- |
| Before either branch | 8 ms wait returns false, pending result, writer open, zero queued bytes | Same |
| Gated cleanup | Writer open and two queued bytes, sibling result 23 available, main result pending after another 8 ms wait | Writer open and zero queued bytes, same sibling completion and main result pending |
| Cancellation while gated | First request acknowledged, immediate duplicate refused | Earlier request acknowledged before cleanup, another request while gated refused |
| After gate release | One close, two bytes and then EOF, normal result 2 taken once | One close, immediate EOF, cancelled result taken once |
| After terminal settlement | Repeated take and cancellation refused | Same |

All eight native cases, comprising two branch cases, two optimization
levels and two replay seeds, observed the same scoped dispositions. The
sibling always ran on the owning child's origin worker. The target
acquired and cleaned up its writer on the distinct destination worker.
Both wait brackets retained one host observer thread per bracket. The
archived traces had five native thread IDs in every case, including the
final reader and two sequence-specific observing threads.

The original [preregistration](MOVABLE-PIPE-CLEANUP-01/protocol.json)
expected the first cancellation request after the cleanup gate started
to refuse. The direct asynchronous C import initially failed authoring
with a synchronous caller requirement. An ordinary synchronous
forwarder allowed the package to build and execute. The initial
late-refusal assertion left the gate closed and reached the fixture
watchdog, with exit 89. That failed pilot does not isolate the reason
for the blocked process. The follow-up recorded the return of the
cancellation call before releasing the gate and repeated both cases.
The observations refute the original late-refusal expectation and
demonstrate that an acknowledgment does not establish suppression of the
normal outcome.

In the [pinned dispatch implementation](https://github.com/aivibeflow/LLMLang/blob/bca03c57a5e3ea9eee960cc7916637c314990f41/draft/src/server/native_local_tasks.rs#L5033),
the scheduler examines the current interval's cancellation flag before
polling and retains the result a poll produces. A normal lexical drop
can run during that poll. On the cancellation path, the next admitted
poll of a cancelled stackless task selects the cancelled outcome and
drops the active computation. The request API refuses a slot with an
existing request or terminal execution. These source boundaries explain
the observed branches without treating the C cleanup marker as an
observation of the internal scheduler state named `Cleaning`.

## Timing and trace interpretation

The [independent audit](MOVABLE-PIPE-CLEANUP-01/audit.py) recomputes deltas
from paired monotonic and thread CPU timestamps. Sixteen 8 ms waits cover
two waits per process across eight processes. Elapsed monotonic time
ranges from 8,078,357 to 8,144,974 ns. Sampled observer-thread CPU ranges
from 16,403 to 28,935 ns. The bracket includes observer call overhead and
measures neither total executor CPU nor complete process duration.
Elapsed time and CPU have separate axes, both labeled in microseconds.

![Sixteen monotonic and thread CPU wait intervals, on separate axes](MOVABLE-PIPE-CLEANUP-01/waits.svg)

Two buffered pipe bytes may be observable while the owned child's result
is still withheld. After the reader consumes those bytes, the next read
reports EOF. The logical task result here is separately acquired from
the runtime's one-shot result slot. Its scalar value happens to match
the byte count of the normal fixture. The cancellation branch consumes
a terminal cancellation receipt once and has zero ordinary result and
zero pipe bytes. The fixture independently measures these conditions and
does not convert either metric into a runtime charge.

## Reproduction

The [fixture bodies](MOVABLE-PIPE-CLEANUP-01/bodies.json) and
[C provider](MOVABLE-PIPE-CLEANUP-01/provider.c) implement the exact
workload. A prepared x86-64 Linux Toolchain server built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with SHA-256
`407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`
runs the regular MCP authoring, verification, publication and native
artifact operations. The driver checks unchanged server and library
inputs at the baseline and uses a fresh import catalog for both builds.
The C observer archive is built at `-O2`, linked into the O0 and O3
LLMLang executables and produces one JSON trace for each isolated
process. The verification report has `ASSUMPTIONS_RECORDED` for the
declared C import, and the two native build responses have `unchecked`
status. These are bounded ordinary executions.

```sh
study=research/runtime-and-systems/RT-26/MOVABLE-PIPE-CLEANUP-01
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --checkout "$PWD" --server "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/37.json" "$out/91.json" \
  --chart "$out/waits.svg" > "$out/summary.json"
```

The [seed 37](MOVABLE-PIPE-CLEANUP-01/raw-37.json) and
[seed 91](MOVABLE-PIPE-CLEANUP-01/raw-91.json) traces preserve exact
commands and inputs through the driver, tool versions, source identities,
runtime thread IDs and native digests. The published app and builtin
snapshots and native digests vary between seeds. The compared generated
bodies, implementation identifiers, observer archive and all categorical
observations agree. The [summary](MOVABLE-PIPE-CLEANUP-01/summary.json)
and chart are exactly reproducible from the archived raw inputs.
A separate operator replay and rendered Mermaid review remain pending.

## Criterion disposition

This study adds an ordinary scoped runtime settlement prerequisite for
[Stage 5](../../research-management/registry/stage-5.json). It shows
actual native resource liveness across waiting, cancellation and
completion, including competing child execution. Criterion c2 still
requires the exact five-byte shared-budget authority with a real
competing three-byte admission and retained credit before exact
two-byte settlement. Criterion c3 still requires maintained task and
invocation identity, provider authority, full worker intervals and
separate memory and transport coverage. The next exact experiment
needs a maintained executor resource grant attached to these same
child handles and a provider completion receipt that survives
cancellation. No runtime budget policy or architecture decision is
changed.
