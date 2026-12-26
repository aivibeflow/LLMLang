# RT-13 shared-slot atomic handoff on RV64GC Linux

- **Registry study ID** `backend-effect-portability`
- **Research item** RT-13 / PLAN §6.2 / `c2` / `RT13-RV64GC-SHARED-SLOT-01`
- **Status** Completed for the hosted RV64GC profile at O0 and O2. The wider target matrix remains open.
- **Outcome** Matching ordered handoffs and an observed compile-time refusal without A
- **Decision status** Existing [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md)
- **Baseline** Preregistered against `f14274e8008a49d90badfa8f8c5fd460982e2bb9`. The first commit containing the pinned AArch64 comparison inputs is `4e70cf996ef4598521c62f59b98af55f22967a6c`, used for execution.
- **Evidence type** Linked QEMU Linux-user execution, IR and executable instruction inspection, finite reference
- **Updated** 2026-12-20
- **Normative boundary** Exploratory target evidence

## Problem and hypotheses

The [shared-slot comparison](RT-13-SHARED-SLOT-ATOMIC.md) established matching C handoff traces on native x86-64 and shared-memory Wasm. The [AArch64 continuation](RT-13-AARCH64-SHARED-SLOT.md) extended those same traces to Linux pthreads under QEMU using two instruction mappings. The [target matrix](TARGET-SUPPORT-MATRIX-01/matrix.json) lists separate bare-metal RV64 atomic profiles and an unresolved no-A runtime. The missing comparison here was the same hosted slot on an actual linked RV64GC guest executable.

The [preregistered protocol](RV64GC-SHARED-SLOT-01/protocol.json) expects both RV64GC builds to preserve every previous result. The compare-and-exchange path should use aligned U32 load-reserved/store-conditional with acquire/release and explicit fences for the corresponding ordered flag loads and stores. Compiling the same slot with A removed should fail its explicit lock-free requirement before executable linkage.

## Completion criteria and evidence

| Criterion and observable test | Falsifying outcome | Observed result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| artifact · Build unchanged sources using `rv64gc`, `lp64d` and pinned guest glibc. | Mismatched loader or ISA, wrong orders in the exact LLVM IR input, wrong linked instruction width or hidden atomic helper. | The guest loader selects exact glibc. The archived IR feeds code emission and preserves the declared orders. Both linked functions use explicit fences, and take uses `LR.W.AQ` and `SC.W.RL`. | [Receipt](RV64GC-SHARED-SLOT-01/evidence.json). Independent ELF header and attribute checks, actual loader resolution, IR predicate and linked LLVM disassembly. | Other RV64 runtime and ABI combinations, and production LLMLang lowering. |
| effects · Run all original ordered and common-start cases. | Any differing result, storage snapshot, error or bounded poll timeout. | All 16 named-history executions and 32 concurrent trials per seed agree with the independent queue and previous native, Wasm and both AArch64 profiles. | [Receipt](RV64GC-SHARED-SLOT-01/evidence.json). Direct idle storage observation in unchanged pthread harness. | Actual overlap, comprehensive weak-memory outcomes and target hardware. |
| no-A · Compile unchanged slot source for `rv64imfdc`. | An emitted object, accepted lock-free assertion or unexpected reason for refusal. | Both controls exit 1 at the explicit `__atomic_always_lock_free(4, 0)` assertion and emit no object. | [Receipt](RV64GC-SHARED-SLOT-01/evidence.json). Exact nonzero exit, compiler diagnostic and path check. | Dedicated no-A helper and hosted or bare-metal runtime remain unresolved. |

## Prior art and alternatives

The [earlier atomic lowering comparison](RT-13-ATOMIC-BYTE-WORD-LOWERING-2026-11-24.md) runs a separate RV64 workload with two harts and distinguishes byte atomics with and without Zabha. The [file descriptor Linux-user study](RT-13-REAL-DESCRIPTOR-LINUX-USER.md) has already used the cached RV64 GNU libc and QEMU Linux-user route. This study reuses that runtime and compares the unchanged 32-bit pthread protocol. A no-A runtime could instead provide a selected and checked helper. The explicit lock-free requirement prevents assuming that such a helper qualifies this particular fixture.

## Formal model and assumptions

The producer stages a payload with a relaxed store, then releases one nonzero token. Only a consumer asking for that token can acquire the slot through a strong compare-and-exchange. It reads the payload while the claim is held, then releases the slot by clearing the token. The unchanged finite reference uses one optional queued message and a separate stored value. The stored value can remain after consumption or differ from zero even when a deliberately omitted publication leaves the queue empty. Both workers use one slot and the harness reads storage directly only after the relevant joins. All operations use the same aligned 32-bit representation as the prior C replay.

```mermaid
flowchart LR
    A["Pinned slot source and pthread harness"] --> B["RV64GC LLVM IR with explicit orders"]
    B --> C["Linked LP64D ELF · fences and LR.W/SC.W"]
    C --> D["QEMU Linux user · RV64 with Zabha and Zacas disabled"]
    D --> E["Compare actual traces with queue and prior backends"]
    A --> F["No-A compiler control · lock-free assertion rejects"]
```

The upper path records three separate layers, namely the exact compiler input to code emission, linked instruction form and hosted execution. The lower path is a compile-time control. It produces no guest executable.

## Experiments and method

**Fixture:** [Prior shared-slot corpus](SHARED-SLOT-ATOMIC-01/), [AArch64 receipt](AARCH64-SHARED-SLOT-01/evidence.json), [protocol](RV64GC-SHARED-SLOT-01/protocol.json) and [runner](RV64GC-SHARED-SLOT-01/run.py). Each inherited input is hash-checked. The older baseline predates the AArch64 publication, whose exact archive paths and digests were checked before building.

**Tool versions:** Debian Clang, LLD and LLVM objdump 19.1.7, GNU readelf 2.44, QEMU RISC-V Linux user 10.0.13, guest glibc 2.41 and CPython 3.12.14 on x86-64 Linux 6.18.64.

**Expected output:** Exit zero with 24 cases and 68 ordered observations for each of two optimization cells. Each cell must also record the no-A compiler refusal.

The runner compiles the pinned `slot.c` to LLVM IR, checks the atomic statements, hashes the exact input and compiles that IR to the RV64 object. It compiles the unchanged native harness with pthread support, then links the exact LP64D startup objects, loader and libc. The guest loader trace resolves the expected library with `rv64,zabha=false,zacas=false` in QEMU. The runner records the linked ISA attribute and uses LLVM objdump to inspect the slot functions. The combined execution compares the usual rejection controls and the positive common-start handoffs. The no-A guard uses the same source and ABI but passes `rv64imfdc` to the compiler. The result comes from the compiler, with no fixture substitution or second runtime.

```sh
study=research/compiler-and-translation/RT-13/RV64GC-SHARED-SLOT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --clang "$CLANG19" \
    --clang-libraries "$CLANG_LIBS" --lld "$LLD19" --readelf "$READELF" \
    --llvm-objdump "$LLVM_OBJDUMP19" --qemu "$QEMU_RISCV64" \
    --sysroot "$RV64_GLIBC_ROOT" --scratch "$out" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

`RV64_GLIBC_ROOT` contains the RISC-V target `include` and `lib` directories. The [receipt](RV64GC-SHARED-SLOT-01/evidence.json) records the exact tool, header, startup and loader identities.

## Results and evidence classification

| RV64GC build | Named histories | Common-start trials | Ordered comparisons | ELF bytes | No-A control |
| --- | ---: | ---: | ---: | ---: | --- |
| O0 | 8 | 16 | 68 | 12,216 | Lock-free assertion fails |
| O2 | 8 | 16 | 68 | 12,552 | Lock-free assertion fails |

Both IR inputs contain acquire loads, release publication and clearing stores, and strong `cmpxchg` with `acq_rel acquire`. The linked take contains `fence r, rw`, `lr.w.aq`, `sc.w.rl` and `fence rw, w` at both levels. The linked ISA attribute contains A and its split Zaamo/Zalrsc extensions. There is no Zabha or Zacas attribute in either ELF. Those are compiler and artifact observations. The 136 ordered comparisons per seed come from actual hosted guest execution and include the state returned by the direct payload and token reads.

### Negative results, rejected options and UNKNOWN

The positive RV64GC executions preserve the empty, wrong-token, busy, invalid and staged-but-unpublished observations. The no-A control fails before producing an object, so no no-A runtime or helper execution is measured. Physical RISC-V memory ordering, true simultaneous progress and stale outcomes on weaker schedules remain open. The tested compiler profile makes the exact target prerequisites visible but no specific deployment admission outcome was measured in LLMLang.

## Limitations and threats to validity

QEMU translates RISC-V guests on one x86-64 host. The test uses Linux pthreads and one glibc release. The two RISC-V bare-metal atomic profiles and the unresolved no-A row retain their own identities. Other widths, the LLMLang frontend and target capability binding, native Windows and embedded workloads remain open. A finite positive schedule may miss outcomes allowed by the memory model. The experiment checks bridge identities, exact instructions and observable handoff outcomes rather than proving an implementation generalization.

## Decision boundary and recommendation

This supports reproducing the same 32-bit hosted slot under the selected RV64GC ABI and runtime. Treat A as a requirement of this compiled lock-free fixture. A change to the LR/SC or fence mapping, an inconsistent handoff under the pinned emulator profile or an accepted no-A compile should reopen the scoped result. A maintained no-A runtime experiment would require a separate fixture with explicit helper identity, progress and admission contract.

## Draft impact and traceability

This study adds hosted RISC-V execution to [PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation) and its [registry criterion](../../research-management/registry/stage-6.json). It proposes no change to the accepted memory model or capability rules. `backend-effect-portability/c2` stays open for other required profiles.

## Reproduction and quality-gate review

Seeds 37 and 91 produce byte-identical structured receipts. Q1 passes for preregistered scope and exact inputs. Q2 passes for reproducible IR/ELF, loader and effect observations. Q3 passes for the independent reference, linked artifact reader and matching prior measurements. Q4 passes for rejection effects and the no-A compiler control. Q5 passes for retaining unverified physical, language and platform scope. The deterministic table and diagram convey these results without a chart. Hosted Mermaid rendering and an independent human review remain pending.
