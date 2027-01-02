# RT-13 32-bit atomic handoff on native Linux and shared-memory Wasm

- **Registry study ID** `backend-effect-portability`
- **Research item** RT-13 / PLAN §6.2 / `c2` / `RT13-SHARED-SLOT-ATOMIC-01`
- **Status** Completed for the paired hosted fixtures. The broader target matrix remains open.
- **Outcome** Matching slot effects and tested refusals within scope
- **Decision status** Existing [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md) stay applicable.
- **Baseline** `b0ae39a1fa128ba60835521341728a0e5a5d2086`
- **Evidence type** Executable, artifact inspection and independent finite state reference
- **Updated** 2026-12-20
- **Normative boundary** Exploratory target evidence

## Problem and hypotheses

The [target matrix](TARGET-SUPPORT-MATRIX-01/matrix.json) records scalar imports for JS-hosted Wasm. The [descriptor replay](RT-13-JS-HOST-DESCRIPTOR.md) adds explicit file leases. The [byte/word atomic lowering study](RT-13-ATOMIC-BYTE-WORD-LOWERING-2026-11-24.md) supplies distinct bare-metal RV64 execution and AArch64 instruction observations. The unresolved question here is whether an identical atomic resource protocol preserves the same effects on native Linux and JS-hosted WebAssembly with actual workers sharing memory.

The [preregistered protocol](SHARED-SLOT-ATOMIC-01/protocol.json) uses one slot and two actors. Successful publication should allow exactly one consumer with the matching token to read the payload and return the slot. Before publication, a payload written by the producer should remain unavailable to the consuming operation. A full slot or incorrect token should preserve the existing slot. The same compiled Wasm module should reject an imported memory with a mismatched shared-memory type before any operation runs.

## Completion criteria and evidence

| Criterion and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| artifact · Build native and core Wasm from the same source. | Require x86-64 ELF and a Wasm import of bounded shared memory, with linked 32-bit atomic operations. | Both optimization variants have the expected target form. Node imports `env.memory` only. | [Receipt](SHARED-SLOT-ATOMIC-01/evidence.json). ELF header, native disassembly, Wasm decoder, exact linked IR inputs and separate LLVM disassembly. | Production LLMLang lowering and other target tuples. |
| histories · Run the same named operations in order. | Exact status, payload and slot checkpoint agree with the queue reference. Guard refusals preserve the observable state. | All 32 history executions per seed matched, including wrong token, busy slot, duplicate take, skipped publication and invalid inputs. | [Ordered numeric traces and named oracle](SHARED-SLOT-ATOMIC-01/evidence.json). Direct host readback uses the shared storage at idle checkpoints. | Multiple producers or consumers and broader ordering litmus tests. |
| concurrent · Release both actors from a common start gate. | The consumer takes the uniquely published data within the configured poll bound and frees the slot. | All 64 concurrent trials per seed produced the expected handoff and free slot. | [Concurrent traces](SHARED-SLOT-ATOMIC-01/evidence.json). Native peers use a pthread barrier and Node peers use an atomic start gate. | Actual overlap and fairness were unmeasured. Different engines and physical machines remain open. |
| type guard · Import unshared memory into the same Wasm module. | Module instantiation must refuse before the first slot operation. | Both Wasm artifacts returned `LinkError` for mismatched sharing. | [Runtime negatives and binary limits](SHARED-SLOT-ATOMIC-01/evidence.json). The module has no start section. | Unsupported widths and other host import policies are separate. |

## Prior art and alternatives

The [atomic lowering obligations](RESEARCH-SCENARIO-116-ATOMIC-BACKEND-LOWERING-OBLIGATIONS.md) call for separate source-order, instruction and runtime coverage. A JavaScript-only atomic queue could validate the harness but would provide no evidence that Wasm instructions implement the slot protocol. This experiment compiles the same C body twice and lets the hosts supply threads and shared storage. It adds one exact execution profile adjacent to earlier Wasm evidence. It does not change the two-hart RV64 or object-only AArch64 qualification levels.

## Formal model and assumptions

The slot has a naturally aligned 32-bit atomic token and a 32-bit atomic payload. The fixture accepts tokens from 1 to 65,535 and payloads from 0 to 65,535. The producer first checks that the token is zero, stages a relaxed payload store and releases a nonzero token. The consumer acquires the token and rejects an empty slot, an invalid range or a different token. A matching token is claimed with a strong compare-and-exchange using acquire-release on success and acquire on failure. The temporary claim keeps the slot occupied while the consumer reads the payload. The consumer releases zero to allow reuse. The protocol assumes one producer and one consumer. The harness resets or reads both words only at idle checkpoints. The payload remains in storage after a completed handoff, and an empty token prevents delivery of that old value.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Published: Stage payload and release matching token
    Idle --> Idle: Omit publish or reject invalid request
    Published --> Published: Reject wrong token or busy writer
    Published --> Claimed: Acquire token and compare-and-exchange
    Claimed --> Idle: Deliver payload and release zero
```

The diagram shows who owns the slot during a normal handoff. The omitted-publication control can change the underlying bytes while leaving the slot idle. The Python reference uses a one-element queue and a separate stored value to predict both consequences. It has no C pointers, atomic operations or host waits. Release and acquire meanings follow [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md). Wasm uses the shared-memory atomic instructions available on this target. The fixture accepts that the target can implement stronger orders than these source operations require.

## Experiments and method

- **Fixture:** [Protocol](SHARED-SLOT-ATOMIC-01/protocol.json), [common C operation](SHARED-SLOT-ATOMIC-01/slot.c), [native harness](SHARED-SLOT-ATOMIC-01/native.c), [JavaScript harness](SHARED-SLOT-ATOMIC-01/host.mjs) and [runner](SHARED-SLOT-ATOMIC-01/run.py).
- **Tool versions:** GCC 14.2.0, Clang 23.1.1, Wasm LLD and LLVM objdump 19.1.7, GNU objdump 2.44, Node 24.22.3 with V8 13.6.233.17-node.63, and CPython 3.12.14 on x86-64 Linux 6.18.64. The receipt pins tool executable and input hashes.
- **Expected output:** Exit zero with 24 scenarios and 68 ordered status or storage observations per build cell, and with unshared-memory refusal for each of the two Wasm cells.

GCC links the native program against pthreads. Clang emits exact LLVM IR at O0/O2, then compiles that same IR to the Wasm object with `+atomics` and `+bulk-memory`. LLD links a module importing a two-page shared memory with a two-page maximum and no WASI or start function. The main instance and both Node workers have disjoint 16 KiB stack regions within the shared memory. The fixture locates the start gate and u32 slot outside those regions. Each peer receives the same compiled module and memory. At idle checkpoints, the Node harness reads both words directly with typed-array atomics, independently of the operation exports. The native harness likewise reads the underlying words after joins.

The named histories sequence each actor request to reproduce exact effects and rejections. Those cases include harness synchronization between operations. The concurrent cases release both actors from the same gate, with no producer-to-consumer host message or wait between publication and take. The consumer can poll up to 16,777,216 times. The receipt records the completed handoff and storage checkpoint, with no count of unsuccessful intermediate polls. Matching outcomes after that common start gate give bounded operational evidence, independent from the finite model and binary inspection.

```sh
study=research/compiler-and-translation/RT-13/SHARED-SLOT-ATOMIC-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" \
    "$GCC14" "$CLANG23" "$WASM_LD19" "$NODE24" "$GNU_OBJDUMP" "$LLVM_OBJDUMP19" "$out" \
    > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

Use the executable identities in the receipt. Pass the `wasm-ld` alias or executable so LLD selects its Wasm driver.

## Results and evidence classification

| Claim ID | Observation | Classification and scope |
| --- | --- | --- |
| C1 | All four cells agreed on 32 named history executions and 64 concurrent handoffs, giving 272 ordered output/checkpoint comparisons per seed. | Executed effects, checked against the independent capacity-one reference. |
| C2 | Stage-only control leaves token zero and payload 42. Its subsequent take reports empty. Duplicate take also reports empty. Wrong-token take leaves the pending token and bytes intact. | Observed negative and positive controls under ordinary operations. |
| C3 | The Wasm IR uses acquire loads, a release publication and release clear, and a strong acquire-release compare-and-exchange with acquire failure order. Linked Wasm emits 32-bit atomic loads, stores and compare-and-exchange at the expected offsets. Linked x86-64 uses `lock cmpxchg` on a 32-bit operand. | IR and linked artifact observations. |
| C4 | Both Wasm variants instantiate with the correct shared memory and refuse the unshared memory with `LinkError`. | Executed type guard and separate independent decoding of the Wasm memory import. |

The native artifacts occupy 16,816 bytes at O0 and 16,736 bytes at O2. The Wasm modules occupy 1,078 and 726 bytes. These values describe only the exact files. Runtime and engine sizes are excluded.

### Negative results, rejected options and UNKNOWN

The staged-bytes control establishes that successful storage alone does not authorize consumption. It uses the same atomic payload representation and avoids a data race. It does not compare an acquire load with a deliberately weakened load. The control for the unshared memory exercises a different failure boundary, at instantiation. The fixture preserves no measurement of relaxed-source outcomes or actual scheduling overlap.

## Limitations and threats to validity

The four artifacts run on a single x86-64 Linux host. Native pthreads and the Node workers exercise real concurrent runtimes. Scheduler interleaving, memory-model completeness, long-term progress, fairness, LLMLang frontend lowering and other JS engines remain outside the observations. An outcome that fails to appear may still be permitted by the source memory model. The snapshots observe both words only after actors finish. The experiment does not rely on an atomic two-word snapshot during a handoff.

The `wasm32-js-host` matrix row gains the shared-memory worker execution above, and native x86-64 System V has a new matching reference. `x86_64-linux-raw` and `aarch64-linux-raw` still lack this raw-ABI atomic protocol. `cortex-m3-freestanding` needs a separate target-legal synchronization and resource case. The existing `rv64-atomic-a` and `rv64-atomic-zabha` fixtures have a different workload, while `rv64-atomic-no-a` still lacks its exact runtime helper. `aarch64-atomic-baseline` and `aarch64-atomic-lse` retain their object-only observations in the original matrix. The Microsoft ABI lane of `x86_64-hosted-abi` and the `x86_64-windows-native` row remain untested by this experiment.

## Decision boundary and recommendation

Treat shared memory as an explicit prerequisite of this Wasm worker profile. The reported source operations and target artifacts support this one slot protocol in the tested environment. A wrong payload, a guard acceptance, a mismatched memory import that succeeds, or an artifact with different atomic operations would reopen the scoped result. Other matrix lanes, the production compiler and source memory-model conformance remain separate tests.

## Draft impact and traceability

This experiment adds evidence to [PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation) within [backend-effect-portability/c2](../../research-management/registry/stage-6.json). There is no proposed change to the accepted ownership or target capability rules. The matrix criterion remains open.

## Reproduction and quality-gate review

Both seeds yield byte-identical structured receipts. Q1 passes for exact profile and preregistered inputs. Q2 passes for executable, linked and independently decoded artifact identities. Q3 passes for the separate queue reference and direct idle storage reads. Q4 passes for the state guards and the mismatched memory import. Q5 passes for retaining the unmeasured target and language scope. The trace and state diagram show deterministic outcomes directly, without a statistical chart. Hosted Mermaid rendering and independent human review remain pending.
