# RT-25 parallel LLMLang packet allocation across five providers

**Study ID:** `RT25-LLMLANG-PARALLEL-PACKETS-01`

**Registry criterion:** [`cross-platform-replays/c4`](../../research-management/registry/stage-0.json)

**Status:** Completed for the five available pinned allocator providers in the native Linux x86-64 configuration.

**Baseline:** `2093c13d05c6b7728b8cc2cbdf0071aefbb1274f`

**Evidence type:** Executable

**Decision status:** No change to language, provider admission, verification policy or runtime defaults.

## Problem and hypotheses

The earlier [concurrent allocator study](RT-25-ALLOCATOR-CONCURRENT-AND-ADDRESS-LIMIT-2026-11-25.md) ran a Rust packet transfer fixture across five Linux memory allocators. Its [host-link replay](RT-25-ALLOCATOR-HOST-LINK-REPLAY.md) preserved the earlier ordered workload results and independently exercised process linking. This experiment asks whether an actual LLMLang source package preserves cross-thread packet ownership, completed computations, and cleanup through ordinary Toolchain publication and native building.

The cohort models an ingestion caller allocating and filling variable-size packet buffers before transferring them to two independent processing workers. Each worker transforms bytes in place, computes a weighted checksum and releases its buffer. The caller joins both and receives only results. This pattern covers producer-owned allocation, affine handoff, in-place mutation and remote release. It represents one bounded batch of a parallel data-processing workload. Application request queues, network ingress, reuse budgets and shared buffers remain separate workload shapes.

## Completion criteria

The [preregistered cases and falsifiers](LLMLANG-PARALLEL-PACKETS-01/criteria.json) fix the target, provider families, supported optimization intents and independent checks.

| Criterion | Observation | Boundary |
| --- | --- | --- |
| C1 · Ordinary Toolchain and selected providers | Authored, committed, imported and built the `packets` package and its hosted-thread dependency through MCP. The requested providers matched all five public allocation symbols in each process. | Exact installed ELF files matched the previously archived provider digests. |
| C2 · Inspect work and ownership | All 30 parallel processes per run matched both packet checksums and released both exact addresses on distinct worker OS thread IDs. | Two byte buffers per process and three trials for each provider and optimization pair. |
| C3 · Discriminate ownership failures | Ten serial controls preserved the computed result and switched both releases to the caller. Ten refusal controls failed the second allocation and released the first buffer on the caller. | Refusal is injected by the observer for this layout and tests the LLMLang recovery path. |
| C4 · Reproduce and bound the result | A second build root reproduced 50 semantic case receipts. | Process execution is native Linux x86-64 in one Cloud environment. |

## Prior art and alternatives

The maintained [byte allocator integration](../../../draft/build/server/tests/byte_allocation_target.py) links an ordinary LLMLang archive into a Rust observer and checks deallocation. The [hosted-thread integration](../../../draft/build/server/tests/host_threads_target.py) uses the ordinary LLMLang hosted thread wrappers and separately compiles a native driver. This replay combines those routes with LLMLang-owned payloads. Injecting only synthetic C thread work would omit the LLMLang ownership transfer. Choosing an allocator inside the language or building a per-component heap would change the tested allocation ABI. The [Darwin study](RT-25-DARWIN-CONCURRENT-REPLAY-2026-12-18.md) provides separate Rust packet evidence for its native default allocator.

## Formal model and assumptions

For packet index `i`, the caller writes `(7i + seed) mod 251`. The worker adds its salt modulo 251 and accumulates each byte weighted by `1 + (i mod 7)`. The Python oracle derives the complete expected checksums directly with independent integer arithmetic. The packet lengths are 15,187 and 17,021 bytes, seeds 13 and 29, and salts 41 and 67. The two checksums each fit below `100,000,000` and the combined scalar uses this radix with a distinct position for each packet.

In the parallel case, both allocation events precede both releases. Each release must match the precise allocation address and size, come from an OS thread other than the caller, and use a different worker ID from the other packet. Either order is valid for the releases. The serial case has the same payload rules and both frees on the caller. The refusal case fails the second selected allocation layout and requires exactly one successful allocation and one matching release of the first layout on the caller. The source branches on the fallible allocation before either worker launch.

```mermaid
flowchart LR
  create["MCP author, commit, import and build"] --> archive["LLMLang native archive at O0 or O3"]
  archive --> caller["Caller allocates and fills both ByteAllocations"]
  caller --> w1["Worker 1 owns packet A"]
  caller --> w2["Worker 2 owns packet B"]
  w1 --> join["Caller joins and receives checksums"]
  w2 --> join
  caller --> observer["Driver observes allocation and provider"]
  w1 --> observer
  w2 --> observer
  observer --> independent["Python compares work, address pairing and thread roles"]
  join --> independent
```

The Rust driver observes allocations for the two packet layouts and delegates their successful allocation and release to `System`. It brackets only the call into the LLMLang archive. It records addresses and OS thread IDs inside each fresh process. The Python runner compares exact addresses and thread identities before it normalizes those values in the ledger. Provider filenames are obtained from the actual symbol addresses through `dlsym` and `dladdr`, with exact file checks against the pinned loader input. Per-thread allocation overhead and allocator-internal reserved memory are outside the recorded layouts.

## Experiments and method

**Fixture:** [Preparation](LLMLANG-PARALLEL-PACKETS-01/prepare.body.json), [worker transformation](LLMLANG-PARALLEL-PACKETS-01/consume.body.json), [spawn-and-join body](LLMLANG-PARALLEL-PACKETS-01/run.body.json), and [driver observer](LLMLANG-PARALLEL-PACKETS-01/driver.rs.in). The [raw case ledger](LLMLANG-PARALLEL-PACKETS-01/evidence.json) contains source, SPG table, compiler, runtime library and artifact identities, plus observed event order. The [replication ledger](LLMLANG-PARALLEL-PACKETS-01/replay.json) keeps the second run.

**Tool versions:** LLMLang language profile `2.5.8.1.1`, server build source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1 with LLVM 19.1.7, Python 3.12.14 and host Linux 6.18.64. The environment allowed five logical CPUs. Provider release identities are glibc 2.41, jemalloc 5.3.0, mimalloc 2.0.9, gperftools TCMalloc Minimal 2.16 and Google TCMalloc at revision `afcf25e3c76f099ca410b994c3621312d438ed10`.

**Expected output:** Zero exit with 50 fresh process observations per invocation. The independent expected checksums are 7,591,638 and 8,513,761. The two successful modes return 759,163,808,513,761. The selected second-layout refusal returns −2.

The normal native `build_package` API produces an ordinary Rust archive at default O0 and explicit O3. Both builds return `unchecked`. The standalone runner compiles its observer once per archive at O2. The glibc baseline uses native process binding. Each other candidate is selected by an exact ELF file through `LD_PRELOAD`. The server never receives these allocator settings. Each child confirms that `malloc`, `calloc`, `realloc`, `free` and `posix_memalign` resolve to the intended file before the workload starts. The trace checks release after the delegated deallocator returns. Process timeouts are bounded. No performance series was collected.

## Results and evidence classification

| Provider | Parallel processes | Matched cross-thread releases | Serial controls | Refusal controls |
| --- | ---: | ---: | ---: | ---: |
| glibc | 6 | 12 | 2 | 2 |
| jemalloc | 6 | 12 | 2 | 2 |
| mimalloc | 6 | 12 | 2 | 2 |
| gperftools TCMalloc Minimal | 6 | 12 | 2 | 2 |
| Modern Google TCMalloc | 6 | 12 | 2 | 2 |
| Total per replay | 30 | 60 | 10 | 10 |

These executable observations exercise 32,208 packet bytes per successful process and 966,240 requested packet bytes per parallel series. All 250 symbol resolutions per replay matched the requested files. The result counts show matched cases and live-to-release dispositions. A categorical table preserves the exact totals without implying a performance distribution.

The [replay comparison](LLMLANG-PARALLEL-PACKETS-01/replay-comparison.json) requires all input identities, exact packet snapshot, source and binding tables, provider bindings, scalar outcomes and per-packet caller/worker roles to agree. It canonicalizes only the ordering of the two independent releases in the parallel case. The raw receipts preserve the observed scheduler order and archive/driver hashes. Four parallel cases changed the order of independent releases. The packet snapshot and its selected table hashes match across both runs. The hosted builtin snapshots and their package and verification-run JSON changed while their checked source, contract and binding tables matched. Both archive and driver hashes changed at both levels. These measurements distinguish semantic replay from whole-artifact reproducibility.

### Negative results

A matching checksum does not identify release ownership. The serial control deliberately retains the result and violates the parallel worker-release rule. The targeted failure in the second allocation returns −2, and the observer verifies the first allocation's release on the caller. The latter is a test-controlled refusal before the second call would delegate to its selected provider. Actual host address-space exhaustion, provider-specific refusal thresholds, and recovery under physical pressure require a separate process profile.

## Limitations and target availability

The five providers match the prepared native Linux x86-64 libraries in the historical receipts. The experiment does not generalize to separately linked, static or per-component allocators. It does not confirm measured CPU overlap, production service memory demand, present TCMalloc per-CPU mode, physical hardware results, or an LLMLang replay on macOS or another architecture. Earlier Darwin execution remains an exact Rust fixture claim.

## Decision boundary and draft impact

This result supplies an ordinary compiled parallel LLMLang workload for the available pinned allocator cohort requested by `cross-platform-replays/c4`. Native target expansion and allocator policy remain separate research. No change to [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus), packaging defaults or repository verification gates follows from this fixture.

## Reproduction and quality-gate review

The runner checks the server digest and exact provider identities against the previous receipt. Use distinct scratch roots to reproduce the two runs. Native hashes and release ordering may vary across builds or schedules. The comparison checks exact semantic observations within the recorded profile.

```sh
fixture=research/runtime-and-systems/RT-25/LLMLANG-PARALLEL-PACKETS-01
for replay in 1 2; do
  python3 -B "$fixture/run.py" --server "$LLMLANG_SERVER" --rustc "$RUSTC_1851" \
    --glibc "$GLIBC" --jemalloc "$JEMALLOC" --mimalloc "$MIMALLOC" \
    --gperftools "$GPERFTOOLS_TCMALLOC" --google "$GOOGLE_TCMALLOC" \
    > "/tmp/rt25-parallel-packets-$replay.json"
done
python3 -B "$fixture/compare.py" /tmp/rt25-parallel-packets-1.json \
  /tmp/rt25-parallel-packets-2.json
```

Q1 traceability, Q2 method, Q3 claim scope, Q4 controls and Q5 decision boundary were self-reviewed. The independent arithmetic and event checker exercise each measured case. Separate researcher review remains pending.

The body templates now use `canonicalBody` JSON records. Decoding the
records reproduces the original template bytes and their recorded
digests. The archived receipts preserve the original file names and
runner identities. A fresh replay records the current packaging and
runner identities separately.
