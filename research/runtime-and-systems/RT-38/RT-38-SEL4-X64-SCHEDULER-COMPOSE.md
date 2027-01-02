# RT-38 — Compose ready priority and queue-head selection

**Status:** Conditional mathematical composition and bounded hosted correspondence. X64-M2 c2 and c3 remain open.

**Baseline:** LLMLang `5d9a94b1bc54b5f8cd81224f10817a56d6011035` with the exact queue-head research package and the previously published ready-priority package.

**Evidence type:** Executable and machine-checked conditional projection.

**Fixture:** [Caller, preregistration and exact receipts](SEL4-X64-SCHEDULER-COMPOSE-01/).

**Tool versions:** LLMLang 2.5.8.1.1 pinned server, Rust 1.85.1, Lean 4.36.0, GNU Binutils 2.44 and Python 3.12.14. The retained queue-head source is checked through the existing legacy Boogie 3.5.5 and Z3 4.13.3 Toolchain route.

**Expected output:** Both prior implementation and contract identities are preserved. The candidate agrees with an independent list oracle on 65,806 cases. The swapped-payload control disagrees on all 65,280 ordered distinct-priority pairs. Lean checks the conditional composition theorem.

## Problem and hypotheses

The [ready-priority study](RT-38-SEL4-X64-READY-PRIORITY.md) checks which priority is selected. The [queue-head study](RT-38-SEL4-X64-QUEUE-HEAD.md) checks the identity chosen when given a particular queue's head. These two results leave a linking question. The identity and phase of the record passed to the head selector must belong to the priority returned by the bitmap selector, even if the two records arrive in the opposite order from their priorities. A caller that preserves the priority label but passes the other record can satisfy the separate function interfaces while producing a different ID. [The criteria and control](SEL4-X64-SCHEDULER-COMPOSE-01/criteria.json) were fixed at 2026-12-20 00:49:07 UTC. Their SHA-256 starts `b537a711b9b8`.

## Prior art

Upstream [`Schedule_A.choose_thread`](https://github.com/seL4/l4v/blob/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/abstract/Schedule_A.thy#L71-L81) takes the head of the maximum nonempty queue in the current domain. The [design route](https://github.com/seL4/l4v/blob/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/haskell/src/SEL4/Kernel/Thread.lhs#L409-L424) reads that queue using the returned priority before obtaining a runnable head. The [C route](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/src/kernel/thread.c#L435-L460) does the same with the indexed `.head`. The upstream pins and exact source lines were already confirmed in the two component studies. This run reuses their exact normal source bodies and Lean modules. It creates neither a new upstream kernel image nor a queue implementation.

## Formal model and assumptions

One selected domain has at most two nonempty queues. The caller receives two alternative representations of that snapshot. The first is the five-word ready-priority representation. The other consists of two records with a priority label and projected head ID, second ID and head phase. A record may be absent. The valid representations agree on the distinct priorities of all nonempty queues. Every present record denotes that queue's real head and state. When neither queue is nonempty the projection returns the reserved idle tag 0. A present eligible head has a positive ID with state code 1 (Running) or 2 (Restart). The observed switch request is that ID. The caller's `-1` is an explicit local refusal for missing, duplicate or mismatched records, incoherent summaries, ineligible heads or a callee error. That code carries no upstream recovery semantics.

```mermaid
flowchart LR
  A["One abstract domain with at most two ready lists"] --> O["Independent max list and head oracle"]
  A -. "assumed bitmap projection" .-> P["Exact prior priority selector"]
  A -. "assumed head and phase association" .-> R["Two priority-labelled records"]
  P --> C["Ordinary caller matches Result and priority label"]
  R --> C
  C --> H["Exact prior queue-head function"]
  H --> B["Hosted C ABI output"]
  O --> E["Compare bounded observations"]
  B --> E
```

The diagram shows where the two component observations meet. Choosing an exact numeric priority and choosing the correct head of **a** queue leave the association between them to the caller. The prior dependencies preserve their existing interfaces and verified/observed scope. No in-kernel provider supplies either projection in this experiment.

| Premise | Provider role | Coverage |
| --- | --- | --- |
| Domain identity and selected snapshot | Real scheduler obtains current domain and a stable view | One shared domain is an experimental premise. No multi-domain selection or interference. |
| Coherent L1/L2 and queue membership | Actual enqueue/dequeue and invariants associate a bit with a nonempty queue | Input built from the experiment's lists. Lean assumes this relation over the four physical words. |
| Priority-to-record association | Real queue provider supplies a unique true queue record for the chosen priority | Caller checks priority labels and refuses missing/duplicate highest candidates. It cannot authenticate the underlying list, queue order, IDs or phase supplied in those records. |
| Head, TCB and runnable relation | Actual provider must preserve list head identity, TCB existence, authority and state | Only numeric identity and phase conventions are checked. No pointer or TCB model is executed. |
| Effects of choosing idle or a head | Upstream current-thread state, switch/dequeue and architecture actions | The result is a request projection. Exact idle identity, context/FPU and switch effects remain outside scope. |

The [Lean composition](SEL4-X64-SCHEDULER-COMPOSE-01/Compose.lean) imports the exact unchanged prior `Selector` and `QueueHead` modules. It shows the mathematical bitmap view selects the maximum of two distinct priorities under the queue-membership relation, then proves the corresponding scalar dispatch selects the head of that particular abstract list. It extends to absent bitmap words through a separate idle theorem. The earlier head theorem is independent of the second-ID argument, so the mathematical caller can erase it while the real ABI passes it unchanged. Lean checks the arithmetic and list model with `propext`, `Quot.sound` and, for the pair proof, `Classical.choice`. The shape of the ordinary caller is manually compared with the model. There is no mechanized derivation of that caller's Lean semantics from canonical LLMLang or native code.

## Experiments and method

The [ordinary caller](SEL4-X64-SCHEDULER-COMPOSE-01/caller.json) combines the prior fallible scalar priority function and the total scalar queue-head function using normal package bindings. The scalar-only `call(hash, contract, …)` path rejects calls to a total scalar function and explicitly requests a native package binding. The unchecked native attempt that treated the fallible priority return as an integer reached rustc and failed on the generated `Result<i64, LlmlangError>` versus `i64` boundary. The accepted normal `safe` caller uses an explicit `match`. Its `Ok` branch runs the priority-based record selection and its `Err` branch refuses. The experiment does not inject an internal callee error. The prior selector's synthetic incoherence value is a distinct input-side refusal.

The [runner](SEL4-X64-SCHEDULER-COMPOSE-01/run.py) recreates the source bodies, resolves their previous implementation, signature and contract identities, commits and imports the resulting snapshot, and checks the generated Rust call sites and actual C exports. Each caller contains one call site to the exact priority function and three call sites to the exact head function for the idle, first and second paths. The C export takes five unsigned and eight signed 64-bit arguments and returns a signed 64-bit value. Compilation is the standard x86-64 Linux hosted O3 C-shared build. The swap control changes both payload tuples under unchanged priority labels and preserves the same guards and callees.

The reference takes the maximum over a Python list of nonempty queues, then independently takes that list's first element and checks its named phase. The bitmap fed to the library is generated separately from those same abstract lists. The replay includes all single nonempty priorities in either record slot, every unordered pair of distinct priorities in both record orders, and all combinations of Running and Restart for a pair straddling the 63–64 boundary. Five synthetic inputs exercise the local refusal cases. The experiment executes only the scalar library and does not introduce or modify an upstream kernel state. Implementing and proving a general indexed queue provider could remove the two-record limit but would add mutable storage and invariants beyond this study.

### Reproduction

Use both retained research packages and the recorded server, Rust and Lean versions. From the repository root, use the same environment needed for the existing Toolchain's legacy verifier. The runner builds the Lean dependencies in a temporary directory and checks the new theorem against those exact bytes.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-SCHEDULER-COMPOSE-01
python3 "$study/run.py" --server "$LLMLANG_SERVER" --rustc "$RUSTC_BIN" \
  --lean "$LEAN_BIN" --generated-output /tmp/rt38-compose-rust.rs > /tmp/rt38-compose-evidence.json
python3 "$study/chart.py"
```

Compare the graph identities, exact emitted Rust, compiler arguments, artifact receipt, call-site counts and ordered trace digest with [the recorded evidence](SEL4-X64-SCHEDULER-COMPOSE-01/evidence.json).

## Results and evidence classification

| Input class | Inputs per export | Caller differences | Swapped-payload differences |
| --- | ---: | ---: | ---: |
| Idle | 1 | 0 | 0 |
| Single priority in both slots | 512 | 0 | 512 |
| Every distinct priority pair in both record orders | 65,280 | 0 | 65,280 |
| Eligible phase combinations and both record orders | 8 | 0 | 8 |
| Local refusal cases | 5 | 0 | 1 |

For a pair at priorities 0 and 1, the reference selects head ID 1001. The swapped payload returns ID 1000 while the selected priority still equals 1. The native receipt retains this witness, the first counterexample in each distinguishing class and the trace digest over exact input, oracle and both outputs. [The plotted disagreement counts](SEL4-X64-SCHEDULER-COMPOSE-01/observations.svg) show which input classes distinguish the caller and crossed wiring.

The model-level results are **independently checked conditional theorems**, and the library observations are **bounded native results**. The Toolchain build reports its separate status as `unchecked`. The current experiment establishes the exact presence and use of the callee implementation and contract identities. It supplies no independent certificate for the caller and no checker claim about the hosted compiler or linked kernel instructions.

## Limitations

This study composes two normalized functions under an assumed coherent snapshot with at most two queues. Queue creation, mutation and all behavior inside a TCB or kernel switch remain unobserved. The finite replay varies priorities and record order exhaustively in the declared pair family, with fixed representative IDs and selected phase cases. The Lean theorem handles arbitrary eligible identities and tails under its premises, with source-to-model applicability still a reviewed mapping. The tested package is hosted Linux x86-64. It makes no claim about a freestanding or loaded PC99 LLMLang artifact. Mermaid rendering was not checked.

## Decision boundary

Keep X64-M2 c2 and c3 open. The result adds a checked two-list composition over the already established numeric and head projections plus an exact ordinary caller observation. Progress to the actual scheduler requires proving the queue/ready map and TCB identity and state relation supplied by a real LLMLang provider, followed by switch-state correspondence and coverage of the rest of [the X64-M2 gate](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria).

## Draft impact and traceability

The new research package records the tested scheduler transition boundary for proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md). It changes no implementation, accepted language behavior, mandatory framework or verification gate. The retained legacy-verifier route and separate optional Lean model preserve the division specified by [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
