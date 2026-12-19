# RT-01 — Which T33 cancellation observations survive a runtime projection?

The [T33 typed experiment](RT-01-T33-NATIVE-TRANSITIONS.md) checks the complete finite transition graph against an independent oracle. Its shipped runtime comparison finds a difference during cleanup. This follow-up tests the ordinary hosted local executor across enough histories to distinguish hiding the cleanup acknowledgment, hiding the later flag, and hiding both. It asks whether these choices reproduce the finite assignment's observed cancellation and result boundary.

## Observations and projection

The [T33 contract](../../../agent-test-tasks/examples/T33-scheduler-cancellation.md) records cancellation while a task body is active and ignores additional requests once cleanup starts. A body can choose a normal return in a race with an active cancellation request. The hosted local runtime uses Rust futures. A cancellation requested by the first poll can take effect at a pending checkpoint. A poll already returning a value preserves that chosen result. Cleanup here is the future's synchronous destructor.

The harness chooses zero through three requests at each of four phase boundaries: before execution, inside the first body poll, inside cleanup, and after settlement. The two initial poll styles return immediately or signal and return pending once. The product has 512 histories. The harness records actual request acknowledgments, body polls, destructor count, cancellation flags, terminal readiness during cleanup and the final result. The second task remains a normal companion. An independent oracle maps the phase choices to acknowledgment, progress and result observations.

~~~mermaid
flowchart LR
    C["Phase and request-count choices"] --> R["Exact hosted local runtime"]
    C --> O["Independent phase model"]
    R --> N["Raw acknowledgments, cancellation flags and result"]
    N --> P["Compare four observation policies"]
    O --> P
    P --> A["Identify which differences remain visible"]
~~~

## Results

All 512 histories per optimization match the independent lifecycle oracle. Per build, 432 histories settle as cancelled and 80 return the fixed result 7. Every destructor runs once, completion remains pending while it runs, and terminal requests are refused. The O0 and O3 transcripts are byte-identical. The 24 distinguishing histories have no earlier accepted request and include at least one cleanup request. In each, the first cleanup request is accepted by the hosted runtime and sets the flag. The flag stays true after settlement while the result remains 7.

| Observations admitted to the T33-facing view | Differing histories per optimization |
| --- | ---: |
| Preserve the cleanup acknowledgment and flags | 24 |
| Hide the cleanup acknowledgment | 24 |
| Project the cleanup and terminal flag from the pre-cleanup flag | 24 |
| Apply both restrictions | 0 |

The last projection keeps the recorded readiness and final result. It needs the last pre-cleanup flag as explicit state because the raw flag is sticky. Changing the cancellation API's return value alone leaves the observation difference intact. The projection applies only to a consumer that agrees to the reduced observations. Existing clients of the raw hosted runtime can distinguish those histories.

The results cover sequentially arranged phase requests on the hosted local executor, an immediate return, and a single pending checkpoint with a wake. Worker migration, queued and overlapping rights, cleanup parking, hardware timing and fairness remain open. A full T33-to-runtime proof still needs a source-bound occurrence analysis, a linearization argument for overlapping operations, and a joint progress model.

The [threaded-waker follow-up](RT-01-T33-THREADED-WAKE.md) checks the hosted runtime with external signals from multiple threads, two distinct body-poll intervals and an explicit obsolete-signal discriminator.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use the exact runtime source at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, CPython 3.12.14 and Linux x86-64. The [Rust harness](T33-RUNTIME-CANCELLATION-PROJECTION-01/probe.rs), [model and replayer](T33-RUNTIME-CANCELLATION-PROJECTION-01/run.py) and [evidence](T33-RUNTIME-CANCELLATION-PROJECTION-01/evidence.json) retain all 512 raw histories, comparison counts, first witnesses, and source and compiler digests. Python hash seeds 37 and 91 agree. These are categorical observations. The diagram was compared with the fixture. Hosted rendering was not tested.

~~~sh
fixture=research/language-design/RT-01/T33-RUNTIME-CANCELLATION-PROJECTION-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$(command -v rustc)" > projection.json
cmp "$fixture/evidence.json" projection.json
~~~
