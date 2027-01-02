# RT-13 shared-slot atomic handoff on AArch64 Linux

- **Registry study ID** `backend-effect-portability`
- **Research item** RT-13 / PLAN §6.2 / `c2` / `RT13-AARCH64-SHARED-SLOT-01`
- **Status** Completed for both AArch64 Linux user-emulated compiler profiles. The wider target matrix remains open.
- **Outcome** Matching effects with an observed emulator CPU-feature rejection
- **Decision status** Existing [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md)
- **Baseline** `615f369de38f4919b191ffd00b6828c0b21e1a6b`
- **Evidence type** Executable QEMU Linux user mode, linked-artifact inspection and independent finite state comparison
- **Updated** 2026-12-20
- **Normative boundary** Exploratory target-profile evidence

## Problem and hypotheses

The [shared-slot study](RT-13-SHARED-SLOT-ATOMIC.md) compared an identical 32-bit release/acquire protocol on native x86-64 and Node-hosted shared-memory Wasm. The [AArch64 entries in the target matrix](TARGET-SUPPORT-MATRIX-01/matrix.json) derive from earlier byte/word atomic object inspection. The current question is whether linked AArch64 Linux programs implement the same slot histories both with and without LSE, the AArch64 Large System Extensions. The [preregistered protocol](AARCH64-SHARED-SLOT-01/protocol.json) fixes both CPU profiles, the unchanged fixture and the acceptance tests.

Both AArch64 variants should preserve the native and Wasm traces. The baseline build should use a load-exclusive and store-exclusive pair and execute on the Cortex-A53 model. The LSE build should use `CASAL`, an acquire-release compare-and-swap, and execute on the QEMU `max` model. Running that exact binary on the baseline CPU should fault during the handoff.

## Completion criteria and evidence

| Criterion and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| artifact · Link the same C operation and pthread harness with exact AArch64 startup, interpreter and glibc. | ELF machine, actual guest library and linked atomic operations must match the declared profile and width. | Both baseline builds emit `LDAXR`/`STLXR`, both LSE builds emit `CASAL` and all four contain `LDAR`/`STLR`. Guest loader traces resolve the selected libc. | [Receipt](AARCH64-SHARED-SLOT-01/evidence.json). ELF header, interpreter record, dynamic dependency scan, loader trace and linked disassembly. | Production LLMLang lowering and physical AArch64 remain open. |
| effects · Execute all original named and common-start cases. | Ordered status, payload and slot checkpoints must agree with both earlier backends and the independent queue. | All 32 named history executions and 64 two-actor trials per seed match. | [Receipt](AARCH64-SHARED-SLOT-01/evidence.json). Exact earlier fixture hashes, unchanged direct storage snapshots and queue comparison. | Additional actors, arbitrary interleavings, weak outcomes and broad progress claims are outside the test. |
| feature guard · Run an ordinary take on the Cortex-A53 model with both artifacts. | The baseline must take and release the payload. LSE must receive a guest illegal-instruction signal at the linked `CASAL`. | Baseline returns the expected result at both optimization levels. The exact LSE builds fault at the inspected instruction addresses. | [Receipt](AARCH64-SHARED-SLOT-01/evidence.json). QEMU guest signal trace reports the fault address separately from the linked disassembly. | Other CPU models and deployment-time feature policy remain open. |

## Prior art and alternatives

The [earlier atomic lowering comparison](RT-13-ATOMIC-BYTE-WORD-LOWERING-2026-11-24.md) inspects a different AArch64 workload and executes a separate two-hart RV64 workload. The [descriptor replay](RT-13-REAL-DESCRIPTOR-LINUX-USER.md) already establishes the available hosted AArch64 build and loader route. This study combines that hosted route with the exact shared-slot corpus. It disables outlined atomics so that the selected instruction family is visible in the linked operation. An outlined implementation could use a runtime helper that chooses instructions based on a detected feature. It would require a separate helper and capability observation before reusing this result.

## Formal model and assumptions

One producer publishes a token and one consumer takes the matching payload. Their 32-bit slot protocol and caps are unchanged. As in the earlier study, the independent reference models a capacity-one queue and stored bytes separately. A staged but unpublished payload can change stored bytes without becoming deliverable. The producer owns staging when the slot is empty, and a consumer holds the claim until it releases the slot. The normal pthread barrier releases both peers in the bounded concurrent trials. Actual overlap and the complete hardware memory model are outside the observations.

```mermaid
flowchart LR
    A["Pinned shared slot and pthread harness"] --> B["AArch64 baseline · inline exclusives"]
    A --> C["AArch64 LSE · inline CASAL"]
    B --> D["Cortex-A53 model · ordinary handoff"]
    C --> E["QEMU max model · ordinary handoff"]
    C --> F["Cortex-A53 model · SIGILL at linked CASAL"]
    D --> G["Check queue model and existing native/Wasm trace"]
    E --> G
```

The two positive CPU/compiler pairs run every identical case. The negative lane changes the emulated CPU of the exact successful LSE artifact and exercises the same ordinary take.

## Experiments and method

- **Fixture:** [Unchanged slot and pthread harness](SHARED-SLOT-ATOMIC-01/), [preregistered protocol](AARCH64-SHARED-SLOT-01/protocol.json) and [replay runner](AARCH64-SHARED-SLOT-01/run.py).
- **Tool versions:** Debian Clang, LLD and LLVM objdump 19.1.7, GNU readelf 2.44, QEMU AArch64 Linux user 10.0.13, guest glibc 2.41 and Python 3.12.14. The host is x86-64 Linux 6.18.64. Compiler and selected runtime file hashes are archived.
- **Expected output:** Zero runner exit. Each of four cells matches 24 inherited cases and its CPU guard. The appropriate two LSE guard processes receive `SIGILL` and the runner checks the signal address before accepting that refusal.

The runner compiles O0 and O2 with `-mno-outline-atomics`. It uses `armv8-a` with `cortex-a53` and `armv8.1-a+lse` with `max`. It links the exact startup files, loader and libc from the recorded AArch64 sysroot, then checks that QEMU's guest loader selected the expected libc under each CPU. The host compiler library, guest header inputs, startup artifacts and complete ELF hashes are in the receipt. Under the feature guard the inherited positive case is `put 7 42 1` followed by `take 7`. The LSE guard uses QEMU `-strace` to obtain `si_addr`. The runner checks exact correspondence with linked `CASAL` and disables core files.

```sh
study=research/compiler-and-translation/RT-13/AARCH64-SHARED-SLOT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --clang "$CLANG19" \
    --clang-libraries "$CLANG_LIBS" --lld "$LLD19" --readelf "$READELF" \
    --llvm-objdump "$LLVM_OBJDUMP19" --qemu "$QEMU_AARCH64" \
    --sysroot "$AARCH64_GLIBC_ROOT" --scratch "$out" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

`AARCH64_GLIBC_ROOT` is the AArch64 sysroot itself, with `include` and `lib` subdirectories. The tool and sysroot identities match the [receipt](AARCH64-SHARED-SLOT-01/evidence.json).

## Results and evidence classification

| Build and emulated CPU | Linked take operation | Named histories / start-gate trials | Cortex-A53 feature guard | ELF bytes |
| --- | --- | ---: | --- | ---: |
| Baseline O0 · Cortex-A53 | `LDAXR`/`STLXR` | 8 / 16 | Completed | 9,408 |
| Baseline O2 · Cortex-A53 | `LDAXR`/`STLXR` | 8 / 16 | Completed | 8,496 |
| LSE O0 · max | `CASAL` | 8 / 16 | `SIGILL` at `0x210c28` | 9,392 |
| LSE O2 · max | `CASAL` | 8 / 16 | `SIGILL` at `0x210aa4` | 8,496 |

The complete ordered ledger contains 272 status or storage comparisons per seed, including the staged-without-publication, wrong-token, occupied-slot and duplicate-take controls. The output records are observations about the linked emulator/runtime path. The guest `si_addr` agrees with the linked LSE instruction address at each optimization level. ELF sizes and fault addresses describe the exact outputs in the receipt.

### Negative results, rejected options and UNKNOWN

Both incompatible-CPU negative runs stop at the actual consume-side `CASAL`. Running on a different host CPU, dynamic LSE dispatch, width admission and alternate runtime policies are unmeasured. An initial attempt to collect a fault address from QEMU's exception log produced no guest address in this user-mode setup. The final run obtains the signal through the guest syscall trace and independently matches its reported address against linked code.

## Limitations and threats to validity

QEMU Linux user mode translates AArch64 instructions and uses the existing host Linux kernel for guest calls. This evidence extends the exact hosted AArch64 slot profiles. The historic AArch64 object-only entries remain evidence for their own earlier input. The raw-ABI, other AArch64 operating systems and physical memory-order behaviors remain open. RV64, embedded and Windows retain their earlier scope. The shared source is C, with LLMLang frontend and target admission outside this replay. The observed common-start trials establish neither scheduler coverage nor completeness for permitted weak outcomes.

## Decision boundary and recommendation

Keep the baseline and LSE deployment identities distinct. For the tested compiler and QEMU profiles, both preserve the exact shared-slot observations when the corresponding CPU supports the linked operation. A mismatched trace, a different linked atomic sequence or an emulator guard fault outside the expected instruction would reopen the scoped claim.

## Draft impact and traceability

The experiment extends [PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation) and supplies new hosted execution to the [registry](../../research-management/registry/stage-6.json). No accepted language rules change. The broader criterion remains open for the other matrix rows.

## Reproduction and quality-gate review

Seeds 37 and 91 produced byte-identical receipts and ELF hashes. Q1 passes for preregistration and exact baseline input pins. Q2 passes for linked artifacts and actual reproduction. Q3 passes for separate finite reference, exact prior observations and ELF/guest diagnostics. Q4 passes for ordinary rejection controls and CPU-feature refusal. Q5 passes for keeping physical, frontend and remaining target evidence distinct. The deterministic result table and execution diagram convey the result without a chart. Hosted Mermaid rendering and independent human review remain pending.
