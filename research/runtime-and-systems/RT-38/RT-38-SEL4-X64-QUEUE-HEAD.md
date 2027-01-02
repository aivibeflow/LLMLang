# RT-38 — Queue-head decision after ready-priority selection

**Status:** Scoped source-verifier result, independently checked list projection and bounded hosted replay. X64-M2 c2 and c3 remain open.

**Baseline:** LLMLang `173e7ecd67c28ca9717d7d94750e199bdf6d7bc9` and the existing pinned PC99 non-MCS, VT-x-disabled profile.

**Evidence type:** Executable, legacy verifier verdict and Lean projection proof.

**Fixture:** [Exact typed source, contract and artifacts](SEL4-X64-QUEUE-HEAD-01/).

**Tool versions:** LLMLang 2.5.8.1.1 pinned server, Boogie 3.5.5, Z3 4.13.3, Rust 1.85.1, Lean 4.36.0, GNU Binutils 2.44 and Python 3.12.14. [Exact tool identities and verifier receipt](SEL4-X64-QUEUE-HEAD-01/evidence.json).

**Expected output:** Two legacy verification obligations accepted, both source controls rejected, four Lean theorems checked, and 5,344 oracle-matched native observations on one exact hosted C ABI artifact.

## Problem and hypotheses

[Ready-priority selection](RT-38-SEL4-X64-READY-PRIORITY.md) establishes a projection from a coherent bitmap to a priority or idle indication. It cannot distinguish two eligible entries at the same priority because the bitmap has one bit for their entire queue. This study starts at the independently supplied priority and checks the identity lifted from the **first** entry of its queue. Two different eligible IDs should follow their order, and both Running and Restart should permit the selection. An empty-domain indication should project to a distinct idle request. The [criteria](SEL4-X64-QUEUE-HEAD-01/criteria.json) were fixed at 2026-12-20 00:42:33 UTC before the Lean, source-verifier or native replay. Their exact SHA-256 begins `ebc55ebf2b29`.

## Prior art

In pinned [abstract `choose_thread`](https://github.com/seL4/l4v/blob/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/abstract/Schedule_A.thy#L71-L81), the nonempty branch calls `guarded_switch_to (hd (max_non_empty_queue queues))`. The [abstract guard](https://github.com/seL4/l4v/blob/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/abstract/Schedule_A.thy#L23-L47) reads the chosen thread's state and asserts `runnable` before entering a switch that checks TCB existence. The [design `chooseThread`](https://github.com/seL4/l4v/blob/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/haskell/src/SEL4/Kernel/Thread.lhs#L409-L424) reads `tcbQueueHead`, asserts its runnable state, and uses that thread. Its [`isRunnable`](https://github.com/seL4/l4v/blob/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/haskell/src/SEL4/Kernel/Thread.lhs#L106-L114) accepts Running and Restart.

The pinned [C `chooseThread`](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/src/kernel/thread.c#L435-L460) loads the chosen ready queue's `.head`, asserts a head and schedulability, and dispatches to the thread switch or idle switch. Its [non-MCS macro](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/include/kernel/thread.h#L151-L161) defines `isSchedulable` as `isRunnable`. The [C runnable switch](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/include/kernel/thread.h#L39-L53) includes RunningVM under `CONFIG_VTX`, which is disabled in both [existing exact build configurations](RT-38-SEL4-X64-BUILD-SCOPE.md). The current study uses their source configuration and pinned sources. It rebuilds and executes only an ordinary hosted LLMLang scalar library.

## Formal model and assumptions

The probe receives signed 64-bit scalars `priority`, `head`, `second` and `state`. Positive IDs are opaque identifiers without an address representation. Codes 1 and 2 denote Running and Restart for this probe. A prior result of `-1` for priority represents an already established empty domain. ABI result 0 denotes the idle request, a positive result denotes the selected head ID, and `-1` denotes refusal of a supplied scope outside accepted inputs. A valid nonempty selection requires priority 0 through 255, a positive head ID and an eligible state. The second ID models a later entry for the ordering discriminator and cannot affect a valid result.

```mermaid
flowchart LR
  A["Pinned upstream abstract queue"] --> H["Head of selected queue"]
  P["Highest-ready priority or empty-domain premise"] --> H
  H --> G["Runnable head or separate idle request"]
  H -. "assumed head identity and state mapping" .-> I["Supplied scalar projection"]
  I --> L["Lean list model"]
  I --> S["Exact total_scalar body and postcondition"]
  S --> V["Existing source verifier"]
  S --> N["Hosted O3 artifact and finite list-oracle replay"]
```

The observation is the request at the boundary before a switch. The diagram shows the assumed upstream-to-scalar mapping and the two independent treatments of that scalar view. It omits architecture and dequeue effects because they are outside the observation.

| Premise | Pinned provider boundary | Remaining obligation |
| --- | --- | --- |
| The selected domain is current and priority is the greatest ready priority, or the entire domain is empty | ASpec `choose_thread`; design `ksReadyQueues_asrt`, `getHighestPrio` | Use the earlier numerical projection only when the real queue/bitmap relation and exact dependency subject are discharged. This ABI does not supply a domain or bitmap. |
| The selected queue is nonempty and the supplied ID denotes its true head | ASpec `hd`; design `getQueue` and `tcbQueueHead`; C `.head` and `assert(thread)` | Supply an actual snapshot of the queue and a checked list/head relation. This scalar proof does not read any queue or pointer. |
| The selected head has a TCB and the supplied phase represents its actual state, with runnable preserved until switch | ASpec `get_thread_state`, `runnable` and `get_tcb`; design `ready_qs_runnable` and `isRunnable`; C `isSchedulable` | Check exact representation, existence, authority and stability from real providers. The proof checks positive-ID and phase-code tests only. |
| Idle identity and switch side effects are realized by the kernel | ASpec `switch_to_thread` and `switch_to_idle_thread`; C `Arch_switchToThread`, dequeue, context/FPU work and current-thread update | No idle TCB identity, linked instruction validation or equivalent state transition is claimed. |

[The Lean model](SEL4-X64-QUEUE-HEAD-01/QueueHead.lean) proves head selection for every list with a positive head identity and a bounded input priority, allowing arbitrary tail. It separately proves idle and empty-head projections, and proves different selected IDs when two different eligible IDs trade places. The normalized mathematical function mirrors the numeric arms. Applying the exact canonical source to that Lean definition remains a reviewed correspondence, rather than a checked LLMLang interpreter derivation. The proof checker is Lean 4.36.0 with the imported arithmetic definitions and the per-theorem standard axiom report.

## Experiments and method

[The fixture](SEL4-X64-QUEUE-HEAD-01/fixture.json) defines one exact typed body and one exhaustive postcondition over its integer inputs. The normal `total_scalar` authoring path sends that body and contract to the Toolchain. The postcondition independently requires the supplied head ID on eligible inputs, an idle tag on the empty-domain indication and refusal on all remaining encodings. Choosing the second entry and removing the Running case are separate source mutations under the same contract. They test disjoint decisions. The existing author/verify/commit path preserves the resolved SPG and verifier receipt.

The native replay imports the same snapshot and uses an O3 `linux-x86_64` C-shared build. It checks the generated Rust compiler input and exact export adapter, then invokes the four-`int64_t` ABI function. An independent Python oracle treats the projected queue as a list and consults its first entry and named state. For the 15 boundary priorities it exhausts the declared six values for each ID and eight states. An additional 1,024 cases use all 256 valid priorities with two opposite ID orders and each eligible state. Positives are concrete and the refusal examples exercise only an isolated mathematical/hosted interface. They never mutate, enter or execute any kernel.

A wrapper that passes caller-provided `eligible` booleans would shorten the scalar proof while leaving the Running-versus-Restart policy untested. A queue implementation with pointers, links, ownership and mutations would close a different and larger obligation. It needs exact invariants and foreign contracts before claiming stronger correspondence. The present scalar probe identifies the head-specific commitment without selecting a kernel queue implementation.

### Reproduction

From the repository root, use the tool versions and prepared server environment named in the receipt. The second command reads four small files by pinned source URL, or from `--upstream-dir` with each source's basename.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-QUEUE-HEAD-01
python3 "$study/run.py" --server "$LLMLANG_SERVER" --rustc "$RUSTC_BIN" \
  --lean "$LEAN_BIN" --generated-output /tmp/rt38-head-generated.rs > /tmp/rt38-head-evidence.json
python3 "$study/upstream.py" > /tmp/rt38-head-upstream.json
cmp "$study/upstream.json" /tmp/rt38-head-upstream.json
python3 "$study/chart.py"
```

## Results and evidence classification

The exact existing Toolchain verifier returned `VERIFIED` for body conformance and public contract refinement, with two verified Boogie obligations, no reported primitive boundaries and zero Boogie errors. Both controls were refused at publication with a `body-postcondition` failure confirmed on source. In the second-entry witness the required result was positive head ID 1 and the mutated return was the supplied second value. In the missing-Running witness the required result was 1 and the mutation returned `-1`. The replay checked the required values using its independent oracle. This is a **legacy source-verifier result**, with no independently checked generated theorem certificate. The **Lean theorems** check the separate mathematical observation and distinguish a swap of two eligible IDs independently of the server's failure witness.

| Input class | Inputs | Head | Idle | Refusal | Differences |
| --- | ---: | ---: | ---: | ---: | ---: |
| Boundary encodings | 4,320 | 480 | 288 | 3,552 | 0 |
| Every priority with both list orders and eligible states | 1,024 | 1,024 | 0 | 0 | 0 |

The [underlying observations](SEL4-X64-QUEUE-HEAD-01/evidence.json) retain the implementation and contract identities, generated Rust, ELF and observation digests, exact compiler arguments and diagnostics. [The chart](SEL4-X64-QUEUE-HEAD-01/observations.svg) compares the response classes across both enumerations. The build's own separate returned status is `unchecked`. The observed execution is **bounded native evidence** about the exact hosted ELF, with no claim that the source receipt proves compiled instructions or that the ELF is a kernel component.

## Limitations

Real queue contents and stability, runnable-state semantics, selected-domain/priority providers, pointer-to-TCB correspondence and idle identity were supplied or modeled. Calls to architecture switch, dequeue, update of `cur_thread`, queue invariants, interrupts, physical behavior and all other kernel operations remain outside this slice. The source verdict trusts the existing Toolchain, Boogie and Z3 route. The Lean model does not replay Isabelle or derive its goals from the existing source verifier. The native run depends on the compiler, host ABI and Python FFI and does not establish full scalar-backend or assembly correctness. Mermaid rendering was not checked.

## Decision boundary

Keep X64-M2 c2 and c3 open. This checks a different obligation after numerical priority choice. The next compositional obligation requires an actual LLMLang list/queue representation and a proof that its head and TCB state match the upstream abstract selected queue before scheduling. The bounded list view cannot resolve the full [X64-M2 gate](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria).

## Draft impact and traceability

The study provides evidence for the source-refinement and assumptions requirements of proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md). It edits no production implementation or required verification gate. The existing legacy verifier remains a dependency of this particular replay, consistent with [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). A legacy verified status retains its scope under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
