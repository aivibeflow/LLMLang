# RT-38 — Ready-priority projection on PC99 x86-64

**Status:** Checked projection and bounded hosted experiment. X64-M2 c2 and c3 remain open.
**Baseline:** LLMLang `5bafb4212cc153cc0f60515436aa6ee1af673a87`. Pinned Toolchain binary and upstream revisions are in the evidence receipts.
**Evidence type:** Executable and machine-checked mathematical projection.
**Fixture:** [Candidate, preregistered controls and results](SEL4-X64-READY-PRIORITY-01/).
**Tool versions:** LLMLang 2.5.8.1.1 pinned server, Rust 1.85.1, Lean 4.36.0, GNU Binutils 2.44, Python 3.12.14 (exact versions and tool identities in the receipts).
**Expected output:** Both hosted artifacts agree with the oracle on 33,009 inputs for the candidate. The three distinct controls disagree as shown below. Lean prints the scoped theorem axioms and the upstream check verifies two pinned ELF observations.

## Problem and hypotheses

[The linked Yield replay](RT-38-SEL4-X64-YIELD-DISPATCH.md) follows the existing upstream control path with one runnable thread. It leaves open how to compare the choice among different runnable priorities with the upstream abstract scheduler. This experiment narrows that problem to the next observable value in the pipeline, the highest ready priority in an already selected domain, or the empty-domain observation. A typed LLMLang function should reproduce that value when supplied a coherent two-level bitmap view. Swapping the reversed banks, choosing the lowest nonempty group, or accepting an incoherent summary should each distinguish a different part of the claim.

[Criteria and falsifiers](SEL4-X64-READY-PRIORITY-01/criteria.json) were fixed at 2026-12-20 00:29 UTC before the formal and hosted runs. Their initial SHA-256 prefix is `7ee7d91ea47c`. After authoring refusals on a loop and bit masks, the final expression shape uses immutable arithmetic admitted by the pinned Toolchain. The corpus, controls, and acceptance criteria stayed fixed.

## Prior art

- [The pinned upstream baseline](RT-38-SEL4-X64-UPSTREAM-BASELINE.md) identifies the source and proof sessions. [The pinned PC99 build](RT-38-SEL4-X64-BUILD-SCOPE.md) supplies the two ELF identities and resolved scope.
- At l4v `12c300e75bb0ca0c82f76496fafacd7e614c0aba`, [`Schedule_A.thy` lines 71–81](https://github.com/seL4/l4v/blob/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/abstract/Schedule_A.thy#L71-L81) chooses idle when every queue in the current domain is empty. Otherwise it passes the head of the queue at the largest ready priority to `guarded_switch_to`. [The design model](https://github.com/seL4/l4v/blob/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/haskell/src/SEL4/Kernel/Thread.lhs#L382-L424) finds the highest set bit of the group summary, reads a reverse-indexed word, finds its highest set bit and combines the indices. The model asserts `ksReadyQueues_asrt` and `ready_qs_runnable` before choosing the head.
- At seL4 `62e345c240a15671484530b4e6e069ce266c28d7`, [`thread.h` lines 19–75](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/include/kernel/thread.h#L19-L75) defines the word-radix shift and L2 index reversal. [`thread.c` lines 435–457](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/src/kernel/thread.c#L435-L457) shows queue-head fetch and the two switch paths.

## Formal model and assumptions

The view supplies four `U64` physical words `hi, mid_hi, mid_lo, lo` from one domain and a `U64` summary. For priority (p\in[0,255]), group (g=\lfloor p/64\rfloor) has bit (p\bmod64) in physical word (3-g). The queue projection assumes that this bit is set exactly when the abstract ready queue for (p) is nonempty. A coherent summary has (g)'s bit set exactly when that group word is nonzero, with all higher summary bits zero. Under those premises, `-1` projects the idle branch and (0\ldots255) projects the priority of the queue used by the other branch. The candidate returns `-2` for incoherence as a research interface refusal distinct from the upstream kernel's invariant-based execution.

```mermaid
flowchart TD
  A["Abstract queues in an already selected domain"] --> B["Maximum priority with a nonempty queue, or idle"]
  A -. "assumed queue-to-bit relation" .-> V["Coherent group summary and four reversed words"]
  V --> L["Lean numeric projection"]
  L --> B
  V --> S["Exact LLMLang scalar package"]
  S --> H["Hosted O0 and O3 C ABI artifacts"]
  H --> T["Finite replay against independent ascending scan"]
  U["Two pinned upstream PC99 ELFs"] --> D["Static chooseThread instruction excerpts"]
```

The diagram separates the checked numeric relation, bounded observations on the ordinary compiler path and static inspection of upstream kernel code. The experiment creates no edge from the hosted artifact to a deployed kernel.

| Foreign premise or modeling dependency | Exact upstream provider boundary | Evidence and gap |
| --- | --- | --- |
| Select and read one current domain | `Schedule_A.choose_thread` uses `gets cur_domain`; design `chooseThread` reads `ksCurDomain` | Supplied by experiment isolation. Both kernels have 16 configured domains. No domain-selection or cross-domain refinement. |
| Map abstract queue nonemptiness to physical occupancy | `ksReadyQueues_asrt` at design `chooseThread`; `ksReadyQueuesL1Bitmap` and `ksReadyQueuesL2Bitmap` declarations in C `statedata.h` | Assumed exact bit/queue equivalence. No replay of the l4v assertion predicate or proof of enqueue/dequeue preservation in LLMLang. |
| Maintain a coherent view for the duration of selection and a nonzero selected word | C `getHighestPrio` asserts its L1 and selected L2 words nonzero; design indexes L2 after first maximum | Candidate rechecks coherence of supplied values; kernel snapshots, interrupts and races are outside the experiment. |
| Preserve identity and runnable state of the chosen queue head | Design `chooseThread` asserts `ready_qs_runnable` and then the selected head's runnable state; C `chooseThread` fetches `.head`; ASpec calls `guarded_switch_to` | No queue contents, TCB, queue ordering, runnable predicate or context-switch effects are checked. |
| Relate upstream abstract maximum to this numeric projection | ASpec `max_non_empty_queue` and idle guard; design `wordLog2`, `invertL1Index`, `getHighestPrio`, `l1IndexToPrio` | Natural-number reconstruction checked in Lean, with upstream interpretation justified by pinned source review. No cross-logic Isabelle proof or import. |

The [Lean model](SEL4-X64-READY-PRIORITY-01/Selector.lean) proves that a descending search returns a true bit, within bounds, and admits no greater true bit. It relates both bit search and thresholds (2^b \le w) to `log2` for positive words, proves absence for zero and checks the recomposed priority against the flattened readiness predicate over all bounded words. It also proves the quotient-parity identity used in the candidate. Axiom audit shows `propext`, `Quot.sound` and, for the `log2` bit and composed theorem, `Classical.choice`. The proof takes the Lean kernel and imported arithmetic definitions and lemmas as its checking base. It reasons about the stated function rather than a verified interpreter for the published canonical source.

## Experiments and method

The [source template](SEL4-X64-READY-PRIORITY-01/selector.json) uses a descending chain of 64 power-of-two comparisons to find a highest bit. This fits the exact scalar subset after the server refused the initial [mutable loop](SEL4-X64-READY-PRIORITY-01/initial-rejected-selector.json) and then the [bit masks](SEL4-X64-READY-PRIORITY-01/mask-rejected-selector.json). Summary validity uses unsigned division and quotient parity. This arithmetic avoids introducing a provider or bit-count intrinsic. It yields a larger source body than an intrinsic or loop. Replacing it with an intrinsic would require a separately admitted and checked primitive, and widening the subset for loops would involve invariant and termination obligations. Neither alternative is a prerequisite for measuring the current boundary.

The [hosted replay](SEL4-X64-READY-PRIORITY-01/run.py) authors and commits the helper and four exact entry functions through MCP. It binds calls to the exact helper and contract hashes, imports the same resolved package snapshot and checks canonical bodies, bindings, export adapters, the generated Rust bytes passed to rustc and actual ELF dynamic symbols. The normal Linux x86-64 SysV C-shared builds set optimization off and on, yielding rustc O0 and O3. Python invokes the library through the five-`uint64_t`, `int64_t)-result ABI. The independent reference constructs a flat 256-bit image and enumerates ready priorities in ascending order. It uses neither the candidate comparisons nor its summary parity implementation. This is a deterministic enumeration over the declared classes rather than a random sample. The two retained ELF identities and disassembly output are from the existing upstream images, read separately with objdump. No kernel is executed in this experiment.

### Reproduction

From the repository root, use the pinned server, Rust and Lean executables from the receipts and an environment that already supports the existing Toolchain server and its legacy verifier. The kernel directory contains `upstream-default.elf` and `fastpath-disabled.elf` from the linked [PC99 build replay](RT-38-SEL4-X64-BUILD-SCOPE.md). The second command downloads only the six small pinned source files unless `--upstream-dir` is supplied.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-READY-PRIORITY-01
python3 "$study/run.py" --server "$LLMLANG_SERVER" --rustc "$RUSTC_BIN" \
  --lean "$LEAN_BIN" --generated-output /tmp/rt38-ready-generated.rs > /tmp/rt38-ready-evidence.json
python3 "$study/compare.py" /tmp/rt38-ready-evidence.json
python3 "$study/pins.py" --images "$PC99_IMAGES"
python3 "$study/chart.py"
```

The second clean replay matched every recorded non-ELF field, including the exact graph, generated Rust identity, compiler arguments, and observation digests. The generated Rust files also matched byte for byte. The O3 ELF identity matched. The O0 ELF digest differed at the same 3,564,784-byte length. The byte-level cause of that divergence was not measured. The [reproducibility receipt](SEL4-X64-READY-PRIORITY-01/reproducibility.json) records both identities.

## Results and evidence classification

The candidate and controls show the following disagreement counts at each optimization level. Each coherent priority-pair case is unordered. The dense cases range over all 16 occupancy masks. The six malformed summary mutations for each mask toggle bits 0–4 and 63. All counts were equal across O0 and O3.

| Input class | Inputs per export | Candidate | Wrong bank | Lowest group | No summary guard |
| --- | ---: | ---: | ---: | ---: | ---: |
| Empty | 1 | 0 | 0 | 0 | 0 |
| Every singleton | 256 | 0 | 256 | 0 | 0 |
| Every pair | 32,640 | 0 | 32,512 | 24,576 | 0 |
| Dense occupancy patterns | 16 | 0 | 15 | 11 | 0 |
| Incoherent summary | 96 | 0 | 0 | 0 | 96 |

The wrong bank gives `-1` for singleton priority zero, and lowest group gives zero rather than 64 when both zero and 64 are ready. With the guard removed, an empty view carrying only summary bit 63 gives `-1` instead of the specified `-2`. The [counts and traces](SEL4-X64-READY-PRIORITY-01/evidence.json) include per-class first witnesses, ordered observation digests, the bound graph, emitted artifact identities and exact tool arguments. The [reproducible comparison chart](SEL4-X64-READY-PRIORITY-01/disagreements.svg) shows that the bank/order controls distinguish coherent selection, while missing admission distinguishes every incoherent case.

The bit maximum, threshold maximum and recomposition are **machine-checked projection results**. The hosted results are **bounded observations** on the exact C ABI artifacts. The Toolchain reports `unchecked` for those builds. The [upstream receipt](SEL4-X64-READY-PRIORITY-01/upstream.json) shows a separate **static inspection**. In each `chooseThread`, a tested summary drives an empty branch, two `bsr` instructions occur on the nonempty path, and the instruction sequence includes the reverse L2 group address term and priority scaling by (2^6). The `lea -0x3c` adjustment combines with `63 - group` from the preceding leading-zero reconstruction, yielding (3 - group) within a four-word domain row. The later domain scaling by (2^8) and head load are consistent with 256 priorities per domain. The ELF scopes and exact PC99 identities remain those in the independent build receipt.

## Limitations

The bounded comparison cannot prove source-to-native preservation for every bitmap. The Lean correspondence above operates on a separately formalized mathematical view, with pinned-source interpretation and manually reviewed correspondence to the scalar template. The experiment performs no checked derivation of its Lean statement from the resolved SPG, no obligation-completeness review of Toolchain verification, no local Isabelle replay, and no proof of the actual concrete-to-abstract queue relation. The static instructions do not establish machine effects, loaded bytes in this run or native scheduler behavior. Queue mutation, head choice when multiple threads share a priority, round-robin order, domain changes, fairness, IPC, context switching and the rest of the kernel remain outside the measured slice.

## Decision boundary

Retain this result as a scheduling sub-obligation under X64-M2 c2 and record its foreign premises for c3. Both criteria remain open. Extending the result to guarded thread selection requires the exact readiness and queue-head invariants, their preservation by admitted LLMLang scheduler transitions, and a checked correspondence from those transitions to the upstream observable choice. [The broader X64-M2 milestone](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria) also requires all other named components, reachable operations, errors and invariants.

## Draft impact and traceability

This study updates no production semantics, accepted verification decisions, or required CI gates. It supplies one source-level projection and precise remaining provider boundaries for proposed [ADR-084 KX-02/KX-03](../../../draft/adr/084-sel4-x64-end-to-end-verification.md). Accepted [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) continue to require LLMLang-owned semantics and a checked path from source and verification obligations to exact evidence. The Lean run is optional research evidence for this projection. No Mermaid renderer was run.
