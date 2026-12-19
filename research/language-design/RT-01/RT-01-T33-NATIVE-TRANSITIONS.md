# RT-01 — T33 typed native transitions and runtime observations

The [T33 assignment](../../../agent-test-tasks/examples/T33-scheduler-cancellation.md) asks for a scheduler whose exact public transitions preserve worker rights, wait generations, cleanup and terminal publication. The [reference study](RT-01-FORMAL-PILOT-QUALIFICATION.md#t33-reference-scheduler-and-wait-handoff) compares all TLC edges with a separate Python enumerator. This follow-up compiles an independently authored LLMLang transition function, binds the compared body to its exact SPG row, and compares it with that enumerator over the full reachable state graph. A separate maintained scheduling suite checks selected analogous operations on the shipped concurrent runtime.

## State and request boundary

A state contains two 17-bit task lanes and a FIFO code. Each lane records phase, location, owner, claim counter, cancellation flag, wait generation, pending wake, used waits, completed cleanup and frozen outcome. The ABI packs the next state above three result bits. The codes cover invalid (0), transition applied (1), empty (2), ignored (3), pending (4), completed (5) and cancelled (6). The completed outcome represents the assignment's fixed result 7. An invalid, empty, ignored or polling response leaves the state unchanged. Wait generations 1 and 2 refer to the single body and cleanup waits. Rights are the task, worker and exact claim count.

```mermaid
flowchart LR
    I["Reachable queue and complete task states"] --> A["152 operation requests per state"]
    A --> P["Independent Python reference matched to TLC"]
    A --> S["Exact typed SPG body compiled at O0 and O3"]
    P --> E["Compare status and entire successor for each request"]
    S --> E
    U["Shipped concurrent runtime and source tests"] --> K["Separate observations of analogous handoff and cleanup"]
```

The source uses packed I64 arguments so the C ABI can expose complete comparisons without a struct ABI premise. The inputs are valid complete reachable states, with an intentionally broad request matrix within the encoded fields. It includes both task targets, both workers, all four counters (including invalid rights), matching and nonmatching wake generations, false readiness, inadmissible exits and poll states. An encoding check distinguishes all 10,152 states. The reference oracle supplies statuses separately from its state-changing edge generator. The Toolchain reports `NO_OBLIGATIONS` for the empty contract. Toolchain admission and native execution therefore provide exact subject and finite correspondence evidence.

## Results

All 1,543,104 requests at each optimization agree on the complete status and successor, including the 24,836 state-changing transitions from the externally checked T33 graph. Per optimization, 4,320 idle-worker claims find an empty queue, 17,236 polls report pending and 2,832 polls observe one of the terminal outcomes. Invalid right, ignored stale wake and repeated settlement requests retain the input state.

| Deliberate change | Distinguishing native requests per optimization |
| --- | ---: |
| Ignore the matching wake before park | 2,368 |
| Publish during unfinished cleanup | 3,552 |

The negative probes target early signals and invalid settlement requests. Both optimizations agree on the first mutant witnesses and all their checked statuses. This experiment calls the transition function directly with a supplied state. It does not run a worker dispatcher or imply fairness of a native scheduler. The reference TLC run checks progress under dispatch, worker and ready-delivery fairness. Its earlier omitted-clause mutant has a smaller reachable graph, hence its missing-edge count uses a different denominator.

## Shipped runtime comparison and remaining obligations

The [maintained scheduling suite](../../../draft/build/server/tests/mcp_e2e.py) passes 13 scenario records, including scoped movable join and unwind builds at O0 and O3. The native local and pinned test executables report 59 and 104 successful test cases respectively per build, each repeated across two optimization modes. The source checks before/after park wakes, duplicate and stale signals, a single observable result after cleanup, pre-cancelled bodies, and real worker handoff. The native invariant test `request_during_cleanup_keeps_the_return_value` also exposes an interface difference. The shipped runtime can accept and expose the first cancellation request during cleanup while preserving the already chosen outcome. The finite T33 operation deliberately ignores cancellation during cleanup and leaves the recorded flag unchanged. A shared state projection must define which cancellation acknowledgment and flag observations it preserves. The [runtime projection follow-up](RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) checks the exact 24 differing histories and isolates the two observations required to distinguish the interfaces.

Choose an explicit state and response projection when qualifying scheduler implementations. The scalar transition experiment fully compares the stated finite input domain and catches lost wake and early publication. The parallel runtime tests exercise separate implementation paths under their own APIs. A deterministic translation from typed SPG contracts into TLA+, a linearization argument for overlapping runtime calls, and a hidden-step and fairness correspondence remain open. Arbitrary packed values and non-Linux targets are outside the evidence.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use CPython 3.12.14, Linux x86-64 (recorded kernel 6.18.64) and the locked Toolchain binary from repository revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3-1. The [transition runner](T33-NATIVE-TRANSITIONS-01/run.py) and [transition evidence](T33-NATIVE-TRANSITIONS-01/evidence.json) bind exact sources and binaries, state and response counts, a packed trace digest and mutant witnesses. The [runtime extractor](T33-NATIVE-TRANSITIONS-01/runtime_suite.py) and [runtime evidence](T33-NATIVE-TRANSITIONS-01/runtime-evidence.json) preserve the categorical built-in checks. The two hash-seed runs agree on the typed inputs, all request outcomes and mutant witnesses. Both generated ELF digests differed between fresh temporary workspaces. The [artifact ledger](T33-NATIVE-TRANSITIONS-01/replay-artifacts.json) retains both sets. No byte-reproducibility conclusion follows from the behavior match. The Mermaid flow was checked against the paths. Hosted rendering remains unverified.

```sh
fixture=research/language-design/RT-01/T33-NATIVE-TRANSITIONS-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > t33-transitions.json
python3 -B -c 'import json,sys; a,b=[json.load(open(p)) for p in sys.argv[1:]]; a.pop("artifacts"); b.pop("artifacts"); assert a == b' \
  "$fixture/evidence.json" t33-transitions.json
PYTHONHASHSEED=37 python3 -B draft/build/server/tests/mcp_e2e.py "$LLMLANG_SERVER" \
  --suite scheduling > scheduling.log 2>&1
python3 -B "$fixture/runtime_suite.py" scheduling.log > t33-runtime.json
cmp "$fixture/runtime-evidence.json" t33-runtime.json
```
