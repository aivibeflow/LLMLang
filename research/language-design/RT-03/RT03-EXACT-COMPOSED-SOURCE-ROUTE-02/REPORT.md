# RT-03 — One composed parsed cleanup path, and the maintained analyzer boundary

**Registry:** `source-paths-and-cleanup/c3` remains open.  
**Baseline:** `b8b6605b72a50525e6290eab9159370586fbb232`.  
**Prospective experiment:** `e1ed7abe98bea972eef615ba7c905b788bab45be` (protocol, sources, expected traces and route-control oracle before any execution).

The [native ownership study](../RT-03-PARSED-OWNERSHIP-CLEANUP.md) and the [ordinary process study](../RT-03-PARSED-CLEANUP-PROCESS-BUDGET.md) already cover cancellation, transferred ownership, an authored work counter, and native unwind or monitored divergence. The [source-loop projection](../RT-03-PARSED-CLEANUP-TERMINATION.md) produces a small-bound unknown and a conditional higher-bound lasso on extracted loop bodies, not a maintained analysis of the whole composition. The [earlier verifier-budget probe](../RT-03-PARSED-CLEANUP-ANALYSIS-BUDGET.md) only exhausts the solver on an unrelated scalar subject. This experiment does not replay those claims as new evidence.

We run a single new full reference workload through stock CPython, the parser/executor already used by the [existing RT-03 source CFG study](../RT-03-SOURCE-CLEANUP-CFG-2026-11-25.md). Its strict execution route follows cooperative task cancellation, by-value-style transfer/return of an explicitly tracked **abstract** owner, a two- or three-unit authored work counter, cross-call exception unwinding and subsequent divergent cleanup **on the same observed path**. Explicit fixtures express the ownership protocol; Python does not provide LLMLang affine typing or a native LLMLang unwind ABI. We submit the exact same parsed source to the unchanged pinned research CFG lowerer and separately test the precise malformed, budget and feature gates.

```mermaid
flowchart LR
    C["Real async cancellation and frame cleanup"] --> W["Return owner, do bounded authored work, close owner"]
    W --> U["Raise across two calls, clean inner owner and outer witness"]
    U --> T["Caller catches unwind; final resource begins cleanup"]
    T --> F["Finite mode: natural exit"]
    T --> X["Divergent mode: host deadline, exact prefix retained"]
    S["Same exact parsed source"] --> R["Pinned maintained research lowerer"]
    R --> B["Unsupported before an analyzable composed CFG"]
```

## Observed execution and exact source identity

The [r2](workload-r2.py) and [r3](workload-r3.py) snapshots differ only in the literal `FUEL`. Both parse and compile as one ordinary CPython workload. A synchronized `asyncio` task actually parks, is cancelled and releases its owned abstract token before the caller observes `CancelledError`. The runtime then moves a second token through two callers, returns it back, counts the available work, and finally separately raises a deterministic ordinary exception over two calls. Both inner resource and outer witness trace their cleanup before the caller catches the unwind. All these events precede the final tail's cleanup, including in the modes below that hit the host deadline.

| Source / mode | Authored work result | Actual ordered events | End observation |
| --- | --- | ---: | --- |
| r2 finite | Two steps, one incomplete | 44 | Natural exit 0, `entry:complete` |
| r3 finite | Three steps, complete | 45 | Natural exit 0, `entry:complete` |
| r2 divergent | Two steps, one incomplete | 42 | `D:release:begin:caller`, then `TIMEOUT_UNRESOLVED` |
| r3 divergent | Three steps, complete | 43 | `D:release:begin:caller`, then `TIMEOUT_UNRESOLVED` |

The two-second host watchdog kills only the test child after observing a prefix without completion; the reported SIGKILL is not the program's natural terminal outcome. Neither a positive nor negative termination verdict is inferred from that cutoff. The independent [event oracle](oracle.py) gives the exact trace for each pair from distinct ownership transitions and expected work counters, not from parsing observed stdout. Previous source-revision claims and wrong mode claims are refused. A wrong expected finite trace is a mismatch; equality or inequality of a partial trace does not discharge the timed-out termination question. All expectations, resource bounds, malformed control and source hashes are in the [preregistration](protocol.json).

## Exact maintained route and unsupported boundary

| Probe on unchanged [RT-03 CFG frontend](../SOURCE-CLEANUP-CFG-01/flow.py) | Observed response |
| --- | --- |
| Ordinary supported synchronous `entry(x, y)` with a single finally-close | Lowered eight nodes and its maintained execute path returned the staged handle after release. |
| Either full composed source; separate two-function and async/await controls | `Expected one plain function`. |
| Standalone ownership-return call | `Expected stage with 1 positional arguments`. |
| Loop in a finally block | `Finally requires a cleanup call`. |
| Bounded authored while loop | `Unsupported statement at line 2`. |
| Malformed missing colon | AST syntax error, not an unsupported valid form. |
| `termination_budget=1` / `=16` on the positive synchronous fragment | Both reject the keyword; neither is an analyzer resource verdict. |

At the pinned baseline the existing production request DTO advertises exactly `workspace_id`, `expected_revision`, and `run_process_cases`, with unknown fields denied. The ordinary process deadline is five seconds and the Boogie host deadline is thirty; neither is a composed-source analyzer visit/work budget. This is a **static exact-source check** of the current route, not a new live MCP verifier invocation. The expected archived server artifact hash from the earlier process study did not match the two available binaries, and neither was silently substituted. The scope comparison does not assert that all possible internal analyzers are absent.

These findings identify a precise blocker: the maintained checked frontend rejects the composed parsed source before building a CFG and rejects both budget inputs even for its eligible fragment. The executable evidence is a CPython reference with explicit test ownership, not a newly maintained LLMLang source-to-obligation analysis. Therefore **do not mark c3 met**. The smallest outstanding evidence is a maintained analyzer that accepts an exact LLMLang counterpart of the composed workload with the same primitive models, reports source-bound unknown under a real low analyzer budget, and recovers only justified finite/unresolved classifications at a larger budget; archived host deadlines, synthetic receipts and another detached scalar job cannot fill that gap.

## Reproduce

[Exact machine evidence](evidence.json) SHA-256 `46dbd8c0ada26ce0bc8659d436281f4f2eff697abb14f09da7af5cd223d9be7d`. The runner reads only the listed Git objects from the exact baseline, uses CPython 3.12.16 pinned by executable hash, and recreates four observed processes in each seed. All categorical traces, claims and refusal messages are byte-identical on independent reruns. No runtime or model benchmark is implied.

~~~sh
probe=research/language-design/RT-03/RT03-EXACT-COMPOSED-SOURCE-ROUTE-02
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$probe/check.py" "$LLMLANG_CHECKOUT" | cmp "$probe/evidence.json" - || exit 1
done
~~~
