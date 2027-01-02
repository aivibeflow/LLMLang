# RT-30 bidirectional translation of a bounded ownership lifecycle

**Study ID:** `RT30-OWNED-LIFECYCLE-ROUNDTRIP-01`

**Registry criterion:** [`bidirectional-translation/c2`](../../research-management/registry/stage-6.json)

**Status:** Completed for one closed C, LLMLang and Rust lifecycle profile on native Linux x86-64.

**Baseline:** `e30753e6d1423cb9598368103632b0d37a4ac687`

**Evidence type:** Executable

**Decision status:** No production importer, exporter, ownership rules or mandatory dependency selected.

## Problem and hypotheses

Earlier [directional replay](RT-30-DIRECTIONAL-REPLAY-2026-11-25.md) checks restricted wrapping arithmetic. The [serialized shared ownership runtime](RT-30-SHARED-OWNERSHIP-RUNTIME-2026-11-25.md) exposes a one-slot lease provider but its language adapters merely forward requests. This study translates a transaction that controls acquisition, transfer, a read under a selected actor, and cleanup after either successful transfer or transfer failure. It asks whether a narrow same-contract translation can preserve both resource state and observable request order through real C, LLMLang and Rust builds. Matching a scalar return while leaving a slot occupied is a falsifier.

## Completion criteria

The [preregistered criteria](OWNED-LIFECYCLE-ROUNDTRIP-01/criteria.json) specify two directional loops, the closed source profile, finite inputs, observer, negative tests and timing boundaries.

| Criterion | Observed result | Scope |
| --- | --- | --- |
| Source provenance and bounded translation | Two exact input files yielded distinct read-mode terms. Each was authored in LLMLang, and the committed canonical source was reimported before opposite-language emission. Reimport of each generated target preserved the term and permitted re-emission in the original language. | One fixed-width entry and one fixed provider call, through the published Toolchain snapshot and exact tables. |
| Failure and cleanup in both directions | Eight artifacts matched all 4,096 independent case observations per replay, including provider requests, raw result words and live state after each call. | 512 cases per artifact, two serialized terms and one shared native provider. |
| Refuse altered source and stale provenance | Five lexical or source-shape controls and one same-term stale-source control per direction refused. Executed same-return mutations left the slot live and were detected by the trace oracle. | Explicit closed syntax restrictions and test-specified omission. |
| Repeated measurement | Two replays reproduced all eight artifact digests and semantic trace receipts. Busy dispatch and full lifecycle times were recorded separately. | One pinned host CPU, ten samples per artifact and timing mode. |

## Prior art and alternatives

The earlier [source provenance study](RT-30-PROVENANCE-ROUTES-2026-11-25.md) found that an equal semantic key still permits incorrect source provenance. The current importer retains the exact source digest, entry identifier, byte span and admitted mode. The translation uses a closed whole-token pattern. A general frontend would instead resolve imports and types and prove correspondence for more control flow and resource types. A plain FFI wrapper retains the selected provider ABI but cannot demonstrate lowering the transaction's branches and cleanup. This candidate translates the caller control flow and uses an unchanged ownership provider as an explicit premise.

## Formal model and assumptions

The provider state is a generation and an optional live pair of owner and byte value. Request observations contain operation, actor, peer, generation handle, payload, provider result and post-call state. The source word has a status in its high byte. The transaction packs its primary failure, cleanup failure and accepted payload into distinct fields. A busy or invalid acquisition changes no live ownership. A failed transfer triggers release by the current owner. A successful transfer triggers read under the new owner or the former owner selected by the admitted mode, and release by the new owner even if the read is denied.

A C or Rust file is accepted only if all non-comment tokens match this exact transaction, its fixed ABI declaration and one of the two mode literals. The allowed entry name pattern and source digest are recorded. The importer admits two former-owner modes, 1 and 2, with mode 0 always reading as the recipient. A source perturbation that preserves the term still needs its own provenance receipt. C and Rust compilation checks native acceptance separately from token recognition. The actual LLMLang production API publishes and builds the candidate body, which the study reads back from the package's `functions.json` and recognizes before emitting the foreign target.

```mermaid
flowchart LR
  c["Exact C or Rust source"] --> ir["Whole-token import and checked lifecycle term"]
  ir --> m["MCP publish and build LLMLang"]
  m --> stored["Read exact stored canonical source"]
  stored --> out["Recognize and emit opposite language"]
  out --> back["Reimport and emit original language"]
  c --> n["Original, LLMLang, export and returned executables"]
  m --> n
  out --> n
  back --> n
  n --> provider["Same pinned native ownership provider and trace observer"]
  provider --> oracle["Compare complete observed traces to independent state model"]
```

The two loops start in different languages and each includes four native executions. The same provider implements the persistence of ownership throughout each individual transaction. It is reset between independent cases.

## Experiments and method

**Fixture:** [C original](OWNED-LIFECYCLE-ROUNDTRIP-01/original.c), [Rust original](OWNED-LIFECYCLE-ROUNDTRIP-01/original.rs), [recognizer and emitter](OWNED-LIFECYCLE-ROUNDTRIP-01/translate.py), and the maintained [native provider source](SHARED-OWNERSHIP-RUNTIME-01/runtime.c). The exact provider and header bytes are verified before compiling. Its entry is renamed at compile time so a native trace observer can record arguments, results and actual state around the same underlying provider call. The ordinary LLMLang C import uses a small cached bridge to that provider. The C and Rust versions use the provider's ordinary dynamic linkage.

**Tool versions:** Linux 6.18.64 x86-64, GCC 14.2.0, Rust 1.85.1 with LLVM 19.1.7, Python 3.12.14, and the exact LLMLang server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Native C and Rust builds use O2. Ordinary LLMLang API calls use O3 and return an unchecked native artifact. Both timing runs constrain processor affinity to logical CPU 4.

**Expected output:** Zero exit with 4,096 matching cases per replay, the named refusal controls, two observed same-result mutations, and 80 timing rows per replay. The provider-call plan and expected raw statuses are computed by a separate Python integer and state model.

The Cartesian cohort spans valid and invalid owner, peer and payload, four mode inputs, and either a free or busy initial slot. Each artifact handles the same 512 input cases for its direction. The result includes final state even when no call was expected. The provider trace reports state after every call. Timing turns off trace recording, keeps the provider binding, warms up the entry, and uses native `CLOCK_MONOTONIC_RAW` in the driver. A busy-path sample has 40,000 calls with one failing acquisition per transaction. A full lifecycle sample uses 4,096 successful create/transfer/read/release sequences. The driver checks the result checksum and final provider state in each case. It rotates artifact order across five rounds in each of two complete replays.

## Results and evidence classification

Every native artifact matched 512 complete observations. Each tested direction has 256 cases with no provider call, 184 with one call, 18 with three calls, and 54 with four calls. The raw traces and sample rows are available in [first run](OWNED-LIFECYCLE-ROUNDTRIP-01/evidence.json) and [second run](OWNED-LIFECYCLE-ROUNDTRIP-01/replay.json). The [comparison](OWNED-LIFECYCLE-ROUNDTRIP-01/replay-comparison.json) verifies exact source/foreign provenance, stored LLMLang implementation and signature hashes, function/export/binding tables, and complete native observation digests. The enclosing LLMLang snapshots differed between scratch roots. Exact hashes of all eight measured C, Rust and LLMLang ELF files nevertheless matched.

The table gives median native wall nanoseconds per transaction. The [raw timing comparison](OWNED-LIFECYCLE-ROUNDTRIP-01/replay-comparison.json) retains minima and maxima for ten observations in each cell. The complete lifecycle column covers four provider calls and caller-side lifecycle handling. The busy column covers dispatch and one provider refusal.

| Input direction and stage | Busy dispatch, ns | Complete lifecycle, ns | ELF bytes |
| --- | ---: | ---: | ---: |
| C · Original | 6.02 | 27.40 | 15,136 |
| C · LLMLang | 8.89 | 32.12 | 3,550,672 |
| C · Rust export | 6.03 | 25.67 | 15,680 |
| C · Returned C | 6.76 | 27.56 | 15,136 |
| Rust · Original | 6.04 | 25.25 | 15,688 |
| Rust · LLMLang | 8.25 | 31.45 | 3,550,672 |
| Rust · C export | 6.37 | 27.39 | 15,136 |
| Rust · Returned Rust | 6.21 | 25.41 | 15,680 |

![Observed native busy-path and complete-lifecycle wall time ranges and medians, with ten observations per row.](OWNED-LIFECYCLE-ROUNDTRIP-01/timing.svg)

Each timing panel uses its own linear scale. The middle route includes the production C-import bridge and ordinary LLMLang runtime packaging. These metrics describe the exact bundled profiles and cannot isolate a language-wide runtime cost.

### Negative and unsupported cases

Malformed or expanded inventories, unsupported read-mode literals, omitted or misbound cleanup and preprocessor or extra attribute controls were rejected. Independently, submitting the old provenance with a shifted source occurrence failed even when meaning and source function name agreed.

A transfer-denial mutation returns the same primary status 1 and encodes successful cleanup in the returned scalar as if it happened. Both native mutated artifacts omit the release and retain owner 0, generation 1 and byte 127. The normal artifact releases that slot. Observing the full provider trace and final state distinguishes this failure despite equal scalar output. Busy acquisition and wrong-owner reads are normal negative workload cases and remain observable in both directions.

## Limitations and decision boundary

This is a bounded candidate frontend and exporter around one exact function shape. It establishes a narrow portable ownership/lifecycle caller contract over the same serialized provider. The provider runtime itself does not move between languages. Whole-program import, cross-language pointer layouts and ownership adaptation, compiler proof, exceptions, concurrent providers, malformed runtime returns and real foreign allocator failures remain open. The measured per-call figures are local observations with host scheduling variation. No general cost, compiler-default or production readiness claim follows.

## Draft impact and traceability

This satisfies the [PLAN §6.1](../../../PLAN.md#required-bidirectional-translation-study-rt-30) lifecycle round-trip investigation for the admitted C/LLMLang/Rust profile. It adds executable evidence for `bidirectional-translation/c2` and proposes no normative draft changes.

## Reproduction and quality-gate review

The exact server digest and maintained provider inputs are checked by the runner. Select an allowed logical CPU with `CPU` and put the pinned GCC, libc and Rust compiler support files in the execution environment. Preserve separate replays and use the comparison script to recompute spread and regenerate the chart. Timing and outer snapshot IDs may differ in a fresh run.

```sh
fixture=research/compiler-and-translation/RT-30/OWNED-LIFECYCLE-ROUNDTRIP-01
for ledger in evidence replay; do
  taskset -c "$CPU" python3 -B "$fixture/run.py" --server "$LLMLANG_SERVER" \
    --rustc "$RUSTC_1851" --cc /usr/bin/gcc --readelf /usr/bin/readelf \
    > "/tmp/rt30-$ledger.json"
done
python3 -B "$fixture/compare.py" /tmp/rt30-evidence.json /tmp/rt30-replay.json
python3 -B "$fixture/compare.py" --chart > /tmp/rt30-timing.svg
```

The comparison checks the fresh receipts. The final command recreates the supplied chart from the archived comparison. Q1–Q5 were self-reviewed for provenance, method, result scope, negative cases and decision boundary. Semantic checks use the independent provider and transaction model, with a separate state observation in the linked provider. Separate researcher review remains pending.

The body templates now use `canonicalBody` JSON records. Decoding the
records reproduces the original template bytes and their recorded
digests. The archived receipts preserve the original file names and
runner identities. A fresh replay records the current packaging and
runner identities separately.
