# RT-26 — Atomic and lock-free hierarchical quota reservation

**Research item:** RT-26 · [Runtime architecture plan](../../../PLAN.md#52-execution-semantics-and-runtime-architecture)

**Status:** Bounded experiment and conditional argument

**Baseline:** `4eecc2979853cb449dd296367af32594b800a14a`

**Evidence type:** Executable experiment and hand-checked transition argument

**Updated:** 2026-11-30

**Normative boundary:** Experimental runtime mechanism. No draft changes are proposed.

## Problem and hypotheses

[Cooperative budget reservation](RT-26-COOPERATIVE-BUDGET-RESERVATION.md) gave a six-unit overshoot witness against a five-unit limit when sibling tasks checked and charged separately. Serializing the whole path fixed that model. The native follow-up asks whether an atomic representation can preserve the same admission boundary without requiring a mutex owner to run, and what it costs when workers share the same root.

- **H1.** A successful compare-and-swap (CAS) over an entire ledger can reserve or refund all nodes on a path at once. The mutex and packed forms should agree with scripted admissions, serial reference outcomes and final charge oracles.
- **H2.** Making each individual node atomic and rolling back a failed path can yield a refusal that is impossible with all-or-nothing admission.
- **H3.** Packed CAS can raise useful grant throughput under contention relative to the mutex baseline. The comparison measures both grants and attempts because a denial can make the loop cheaper.

## Model, prior art and alternatives

One process hosts a fixed tree with two leaves. Charge means **spent + held** in one cumulative budget dimension. A grant adds the requested amount at its leaf and each ancestor. A cooperative operation may start after admission succeeds. A unique owner settles exactly once and refunds `reserved − actual`, where `actual` is in `[0, reserved]`. A zero refund needs no ledger write. This ownership is a fixture premise. The prototype carries neither a request record nor a cancellation epoch. Cancellation acknowledgment alone does not establish the actual amount. [Cancellation and terminal settlement](RT-26-CANCELLATION-ACCOUNTING.md)

```mermaid
flowchart TD
    R["Root limit 5, bits 0–15"] --> G["Group limit 4, bits 16–31"]
    G --> N["Nested leaf limit 4, bits 32–47"]
    R --> D["Direct leaf limit 4, bits 48–63"]
    N -. "Nested path updates leaf, group, root" .-> W["One 64-bit ledger word"]
    D -. "Direct path updates leaf and root" .-> W
```

The diagram fixes the only topology and encoding tested. Each lane stores a charge, while limits are immutable. A candidate transition unpacks and checks each affected lane, then rebuilds the word without cross-lane arithmetic or carry. Lanes allow values from 0 to 65,535. The fixture checks the much smaller configured limits.

| Alternative | Transition and trade-off |
| --- | --- |
| Global mutex | Use the same packing and transition function inside one critical section. A paused owner can delay other callers. This is the reference implementation. |
| Packed CAS | Read one word, validate the path, then replace the old word with the new word if it still matches. A failed strong CAS provides the current word for revalidation. This requires a target with a lock-free 64-bit atomic and concentrates updates on one word. |
| Per-node CAS and rollback | Reserve the root first, then descend and undo provisional reservations if a descendant refuses. Intermediate state is visible to siblings. This comparison treats insufficient capacity as a final refusal, which enables the counterexample below. |
| Delegated credits | Reserve child credit at the parent first, then account locally within the grant. This could reduce parent contention at the cost of stranded slack and a different reclamation protocol. Only the existing serialized model was evaluated. [Unused-only reclamation](RT-26-DELEGATED-QUOTA-RECLAMATION-2026-11-25.md) |
| Multiword CAS with helping | A published operation descriptor lets other callers finish an in-progress update. This is relevant if independent ancestor limits cannot fit in one word. Descriptor allocation, reclamation, linearization and progress remain separate work. [Harris, Fraser & Pratt, 2002](https://www.cl.cam.ac.uk/research/srg/netos/papers/2002-casn.pdf) |

The C11 probe uses sequentially consistent atomic loads and read-modify-write operations. The [C11 committee draft N1570](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n1570.pdf) defines these operations in §§5.1.2.4 and 7.17. [RT-10's two-location evidence](../RT-10/RT-10-ATOMIC-STORE-BUFFERING-2026-11-25.md) illustrates why independent atomics do not form a composite transaction, even if the operations themselves admit a total order.

A successful CAS is the linearization point for an update, meaning the entire transition takes effect there in the abstract history. For a refusal the point is the read of the word that failed the capacity test, either in the initial load or from the failed CAS. Starting from zero, a committed update changes exactly one leaf's path by the same delta, preserving root = nested + direct and group = nested. Each publication checks the bounds before changing the word. A valid owner's unused refund fits because those units remain included in every affected lane until settlement. The argument depends on all mutations using this transition, immutable topology and limits, and exactly-once settlement by the caller.

On a target where the word primitives are lock-free, a strong CAS failure signals an intervening word change since the expected state was obtained. Indefinite CAS failures require continuing successful updates by other callers. This is a **system-wide** progress argument for the ledger transition, with possible starvation of an individual worker. Recurrence of a word value is benign for this transition because the entire decision is a function of that value and immutable limits. Introducing reusable request or task identities would require a separate stale-reference analysis. The benchmark's pthread barriers and setup are outside the ledger algorithm.

## Experiments and method

**Fixture:** [Native C11 probe](ATOMIC-RESERVATION-01/probe.c) · [Runner](ATOMIC-RESERVATION-01/run.py) · [Observations and source SHA-256 hashes](ATOMIC-RESERVATION-01/observations.json) · [Plot generator](ATOMIC-RESERVATION-01/plot.py)

1. **Checks.** For each baseline, check fixed admission and refund results for a four-unit reservation settled at one spent unit, followed by a four-unit grant cancelled before use. Run a separate permanent-spend workload with 1,000 attempts per worker at each worker count. Sum each worker's accepted units by leaf independently of the ledger and compare against all four final charges. Also run both serial orders of the per-node counterexample against each baseline.
2. **Timing.** Each worker makes 1,000,000 attempts. Attempts alternate between the two paths and request 1, 2 or 3 units in a deterministic cycle offset by worker ID. On a grant, the same worker immediately refunds the whole reservation. There is no work between the calls. With 1, 2, 4 and 8 workers, the two implementations have 11 timed subprocesses per cell plus one warm-up per cell. The runner shuffles the cells within each repetition with Python seed 26. Worker scheduling is uncontrolled.
3. **Denominators.** The wall-clock interval runs from immediately before the start barrier to the last worker finishing its loop. Thread creation and joins are outside this interval. Throughput divides either all attempts or completed grant/refund pairs by elapsed seconds. Denials divide declined requests by attempts. CAS failures count retry-loop failures on both reservation and refund, divided by attempts. The mutex does not have a corresponding CAS metric.

### Per-node counterexample

Two units have already been spent on the nested path. Request A asks for three more there. Request B asks for one on the direct path. A cannot fit under the group limit of four. B fits if A's failed request leaves no committed charge.

```mermaid
sequenceDiagram
    participant A as A / nested +3
    participant R as Root / limit 5
    participant B as B / direct +1
    participant G as Group / limit 4
    Note over R,G: Both start charged at 2
    A->>R: CAS 2 to 5 (provisional)
    B->>R: Capacity check for +1
    R-->>B: Refused at 5
    A->>G: Capacity check for +3
    G-->>A: Refused at 2
    A->>R: Undo +3 (5 to 2)
```

The C probe steps this schedule explicitly, stopping B at its failed root check and A at its failed group check. The ledger recovers its original charge, but B saw a refusal even though the mutex and packed implementations grant it in both serial orders. This is a witness against treating provisional ancestor exhaustion as final. It does not evaluate a protocol that waits, helps or returns a distinct contention outcome.

## Results and evidence classification

| Claim | Evidence class | Result and bounds |
| --- | --- | --- |
| ATOMIC-01 | Experimental result | Both implementations matched the scripted partial settlement and both serial orders. All eight permanent-spend runs ended at five root units; final path totals matched the worker-sum oracle. All 88 timed runs completed with zero residual charge. |
| ATOMIC-02 | Experimental result | The stepped per-node run denied both requests, then rolled the root back to two. Four serial-reference runs in total (two orders inside each of two probe invocations) denied only A. This is one falsifying schedule for this algorithm. |
| ATOMIC-03 | Experimental result | Timing summary below. One virtualized Linux x86-64 host, with an observed lock-free 64-bit atomic and a cgroup CPU allowance of two CPU-equivalents. |

The 88 timed processes made 330 million attempts in total. Each cell below shows the median across 11 processes. Rates are in millions per second.

| Workers | Mutex attempts/s | Packed attempts/s | Mutex grants/s | Packed grants/s | Packed/mutex grants | Denials, mutex / packed (%) | Packed CAS failures per 1,000 attempts |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 50.19 | 102.01 | 50.19 | 102.01 | 2.03× | 0.00 / 0.00 | 0.0 |
| 2 | 17.93 | 37.21 | 16.13 | 32.84 | 2.04× | 9.70 / 9.82 | 426.3 |
| 4 | 21.26 | 36.81 | 14.43 | 21.59 | 1.50× | 30.91 / 37.27 | 441.4 |
| 8 | 22.54 | 49.21 | 10.57 | 16.95 | 1.60× | 53.21 / 65.93 | 267.6 |

![Two throughput plots comparing mutex and packed CAS across 1, 2, 4 and 8 workers](ATOMIC-RESERVATION-01/throughput.svg)

**Figure 1.** Median attempt rates (left) and completed grant/refund rates (right), with min–max ranges across 11 observations per cell. Markers distinguish the two implementations. At two workers, packed grant throughput ranged from 28.92 to 64.16 million/s and mutex throughput ranged from 12.92 to 21.13 million/s. Some cells' ranges overlap, including one worker. These ranges describe the observed sample spread.

![Denial percentages and failed CAS operations per 1,000 attempts at each worker count](ATOMIC-RESERVATION-01/contention.svg)

**Figure 2.** Denial fraction (left) and CAS failures on reservation and refund per 1,000 attempts (right), with the same summary and ranges. At eight workers, the packed ledger processed more attempts than it did at two, but completed roughly half as many grant/refund cycles per second. Both implementations refused over half of all attempts at eight workers. Scheduling and immediate retry can affect which workers win a grant. A throughput comparison alone leaves that effect unresolved.

## Limitations, conclusions and draft impact

Packed CAS preserved the tested cooperative charge contract with higher median grant throughput at all four tested worker counts. The result supports carrying packed CAS forward as a candidate for small, fixed, single-metric ledgers and retaining the mutex as a comparison baseline. Single-word representation limits the number of independent counters and their ranges. Every update contends on the same cache line, including updates to different leaves. Per-node rollback with authoritative refusals fails the all-or-nothing contract even when the final counters are correct.

One KVM Linux x86-64 guest exposed three logical CPUs, with an unpinned workload and a cgroup allowance of two CPU-equivalents per 100 ms. The cgroup recorded 106 additional throttled periods during the batch. Four and eight workers therefore measure oversubscription under that quota. The batch does not isolate scheduler throttling, thread migration or the cause of timing outliers. The timing is synthetic and does not measure production payloads, per-worker fairness, tail latency, scheduler or kernel enforcement, or real-time deadlines. The test oracle checks final charges and fixed histories. It does not check complete concurrent histories for linearizability or prove source-to-backend correspondence. The transition argument gives a conditional invariant and progress guarantee.

LLMLang still needs a protocol that binds a reservation to its operation and task lifetime, preserves exactly-once terminal settlement under retries and cancellation, and handles topology or limit changes. Larger trees and multi-metric reservations need a separate comparison of delegation or composite updates that preserve the required observable semantics. See [native admission and resource synthesis](RT-26-NATIVE-READ-ADMISSION-AND-RESOURCE-SYNTHESIS-2026-11-25.md) for the boundary with native I/O and OS controls. This experiment proposes no syntax, draft text or accepted runtime requirement.

## Reproduction and quality review

**Tool versions:** Linux 6.18.57, glibc 2.41, AMD EPYC 9V74, GCC 14.2.0 (Debian 14.2.0-19), CPython 3.12.14 and Matplotlib 3.10.8 with the default DejaVu Sans font. The runner records the base Git revision, hashes of the exact source files, compilation flags, the host CPU allowance, the seed, warm-ups and each measured process. The added fixture sources are identified by hashes because they were run as working-tree additions to the baseline.

```sh
fixture=research/runtime-and-systems/RT-26/ATOMIC-RESERVATION-01
LC_ALL=C python3 -B "$fixture/run.py" --output /tmp/rt26-atomic-fresh.json
LC_ALL=C MPLCONFIGDIR=/tmp/rt26-matplotlib python3 -B "$fixture/plot.py" \
    --input "$fixture/observations.json" --output-dir /tmp/rt26-atomic-charts
cmp "$fixture/throughput.svg" /tmp/rt26-atomic-charts/throughput.svg
cmp "$fixture/contention.svg" /tmp/rt26-atomic-charts/contention.svg
```

**Expected output:** The native runner exits zero when all assertions pass. On a comparable target with 64-bit lock-free atomics, expect 88 samples, the same scripted outcomes, five final root units for each permanent-spend run and zero final charge for each cycle run. Timing, denial ratios, retry counts and the distribution of permanent spending between leaves may vary. If the capability check reports false, the runner retains the mutex lane and records packed CAS as unavailable via the capability field. Regenerating charts from archived data should match with the recorded plotting environment. To chart a new run, pass its JSON as `--input`.

A fresh native batch reproduced the fixed outcomes and accounting checks. The existing cooperative reservation suite passed its four tests. A separate GCC build with `-O2 -fsanitize=undefined -fno-sanitize-recover=all` passed the scripted checks and eight-worker spend and cycle samples. Both SVGs regenerated byte for byte and rendered locally. Mermaid 11.12.2 parsed both diagrams. GitHub rendering was not checked.

Q1 (traceability), Q2 (inspectable method), Q3 (evidence classes), Q4 (negative result) and Q5 (decision boundary) were self-checked against the [proposed quality protocol](../../research-management/QUALITY-REVIEW-PROTOCOL.md). Independent review is pending.
