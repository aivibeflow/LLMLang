# RT-11 — Native rebuild after a consumed dependency contract edit

- **Study ID:** RT11-CONSUMED-CONTRACT-NATIVE-ACTION-01.
- **Status:** Scoped production build and action-boundary replay. Partial native compiler reuse and authenticated remote admission remain open.
- **Baseline:** Plan revision `f65b79c82e9399439205ff004d5fdf6b956442cc`, locked LLMLang server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Linux x86-64, Rust O3 native archive.

## Question

[PLAN §§3.2–3.3](../../../PLAN.md#32-incremental-analysis-and-invalidation) asks whether incremental compilation retains the behavior of a fresh build after a consumed dependency changes, and what identifies a shareable action. This experiment edits a required callee contract that the consumer actually uses. It keeps provider code and the consumer's public result guarantee fixed. The [preregistered criteria](CONSUMED-CONTRACT-NATIVE-ACTION-01/criteria.json) distinguish source identity, compiled behavior, reuse and remote authority.

## Prior art and sources

The [production invalidation replay](RT-11-TOOLCHAIN-INVALIDATION.md) compares cold and primed verification of pinned and snapshot-selected calls. That cohort is primarily a proof-cache experiment. The [native rebuild study](RT-11-NATIVE-REBUILD-REPLAY.md) compares local body or shared public-contract edits and records a compiler process even after warmed proof checks. The [native package reuse experiment](RT-11-NATIVE-PACKAGE-REUSE.md) checks exact whole-package hits and conservative misses for a shipped example. The [registry action study](RT-11-REGISTRY-ACTION-BOUNDARIES.md) distinguishes ordered manifest decoding from proof-key reuse, while the [local signed admission study](RT-11-SIGNED-REBUILD-ADMISSION-2026-11-25.md) tests authorization for an independent C object. The present experiment adds a consumed cross-package requirement and the resulting ordinary native action.

## Hypotheses and alternatives

A dependency change can leave provider code and the observed result unchanged while changing the selected source, applicable proof premises and compiler input. A key that names only the unchanged provider would alias those actions. At the other extreme, keying only by full package snapshot can miss opportunities after an independently justified projection or a metadata-only edit. The experiment distinguishes an actual skipped compiler invocation from an equivalent full rebuild and keeps a hypothetical authority label separate from the build action.

## Model and assumptions

Provider versions 1, 2 and 3 implement the same nullary signed I64 function returning 41 and retain the exact same provided result, implementation and public interface. Version 1 supplies the required callee interval `[40, 41]`. Version 2 supplies `[41, 42]`. The consumer is bound to the exact provider implementation and one exact required declaration; its own result guarantee is always `[40, 42]`. The normal ChangeSet advances the consumer to version 2, repins the dependency, updates its call and removes the prior implementation. Version 3 supplies the deliberately too-weak premise `[40, 43]`. It permits a modular result outside the caller guarantee even though the underlying implementation returns 41.

The cold and primed builders import the exact same edited consumer snapshot, with the same selected provider. The primed builder also imports and builds the original snapshot first. Three pairs alternate route order. After the edited build the primed branch repeats the same exact request. The pass-through Rust wrapper counts actual compiler invocations, and retains the digest of the generated Rust source and the exact compiler flags except for marked temporary file paths. The independent native observation calls each exported Rust function and requires a success value of 41. The empty argument tuple gives one complete input vector per build for this declared nullary fixture.

```mermaid
flowchart LR
  P["Provider returns 41 under the same exact implementation"] --> E["Repin consumed premise and dependency"]
  E --> S["Publish exact edited snapshot"]
  S --> C["Cold builder"]
  S --> W["Builder already compiled the baseline"]
  C --> R["Record rustc action and compare native observation"]
  W --> R
  R --> K["Compare candidate build identity and separate authority claim"]
  E --> F["Refuse stale pin or unsupported caller guarantee"]
```

The matched routes reach the same snapshot through fresh catalog imports. Earlier proof runs are recorded separately from compiler invocations. The native timing boundary starts immediately before the MCP build request and ends at its response. It excludes authoring, publication, warm-up for the edited request, and the native observation process. OS page-cache state remains uncontrolled. The observed Rust archive is the exact delivered artifact. An executable-section projection helps localize divergences without replacing archive identity.

## Results

### Selected source and compiler action

| Comparison | Observed result |
| --- | --- |
| Provider across three versions | Exact implementation, provided contract and interface stay fixed; all three required contract identities differ. |
| Baseline versus edited consumer | Required call and caller implementation identities change. The independently read exact call edges and Boogie query digests distinguish the two. Both checked packages publish under the same public interface. |
| Edited cold versus baseline-primed build | Both invoke rustc exactly once for each of three matched requests. Generated source and compiler arguments agree up to temporary paths. |
| Repeated edited build after priming | All three identical requests still invoke rustc, even with the earlier exact artifact built in that catalog. |
| Executed outputs | All twelve successful builds return 41 through their exact Rust exports. No actual skipped compiler action is observed. |
| Refusal controls | The stale dependency compare-and-set returns `Conflict` without changing the workspace. The weaker required premise gives `UNKNOWN`; commit returns `VerificationFailed` and creates no package. |

The successful build response records `unchecked`, separately from the preceding source-verification and publication outcome. The fresh and primed executable-section projections and behavioral observations agree. All six edited archives and ELF code objects have distinct whole-file identities within each seed run. In each of the twelve artifacts per run, its actual generated Rust source path occurs twice in the code object and once in the metadata member. This establishes a path-bearing output on the observed builds. The [earlier Rust path experiment](../../formal-verification/RT-33/RT-33-EXACT-RUST-METADATA-PATH.md) independently varies paths on a different archive and illustrates why full identity cannot be inferred from the instruction bytes or equal runtime observations.

### Elapsed builds and action authority

![Fresh and baseline-primed build request duration for each edited pair in milliseconds](CONSUMED-CONTRACT-NATIVE-ACTION-01/timings.svg)

Each line connects the two requests on one pair. Circles represent fresh catalogs and squares represent baseline-primed catalogs. For the depicted run, the median edited request is 346.28 ms fresh (307.86–369.92 ms) and 378.81 ms primed (355.02–388.32 ms), with three requests in each group. Both routes performed the full compiler action. The raw samples preserve all pair orders, denominators, absolute durations in nanoseconds and artifact digests. Three matched pairs on the shared host cannot establish a throughput advantage or a speedup attributable to skipped compilation.

The observed action includes the selected consumer snapshot, the consumed dependency snapshot, the call's required contract identity, target/profile and optimization, ordered registry meaning, the compiler input and exact executable. Both a named-field and an ordered-field candidate encoding distinguish a changed consumed contract, dependency selection, registry-coordinate order and tool identity. Changing a candidate authorization generation preserves the compilation key and changes the receipt applicability scope. That separation identifies a policy input that cannot be inferred from compiled bytes. The provider-only projection aliases the real contract edit. A proposed remote action offer on the ordinary build request returns `InvalidArguments` and starts no compiler invocation, which identifies a normal API boundary without testing an authenticated remote admission path.

## Limitations and decision boundary

The same edited scope reproduces its observed behavior under both build histories, without testing a compiler that actually avoids part of the rebuild. Repeated identical requests performing compiler work establish an opportunity to test reuse. They do not by themselves prove an avoidable miss under a whole-artifact reproducibility policy. Required-contract changes make the conservative action encoding miss; no general safe narrower projection or exact byte restoration is established.

The candidate identity comparison tests finite field discriminators. No production authenticated remote action transport, independent builder authority or persistent remote view was exercised. The earlier signed admission scope and this build scope cannot be composed merely because both use a digest. This leaves the remote admission criterion open. A distinct normal reuse primitive and a reproducible or independently checked exact output policy are prerequisites to close the native partial-computation criterion.

## Draft impact and traceability

The consumed dependency evidence advances `compiler-invalidation.c2` and the observed action and API inputs advance `build-action-authority.c2` in the [Stage 3 registry](../../research-management/registry/stage-3.json). The results retain the distinction between a current check, action and artifact under [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md), [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md) and [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). The experiment makes no cache, publication or architecture decision.

## Reproduction

Use CPython 3.12.14, the pinned LLMLang server, Rust 1.85.1, Boogie 3.5.5, .NET 8.0.419, Z3 4.13.3 and GNU binutils 2.44 on x86-64 Linux. The [runner](CONSUMED-CONTRACT-NATIVE-ACTION-01/check.py), [rustc trace](CONSUMED-CONTRACT-NATIVE-ACTION-01/rustc_trace.py) and [receipt](CONSUMED-CONTRACT-NATIVE-ACTION-01/evidence.json) record the exact source/task pin, fixture digest and categorical comparison. The [first sample run](CONSUMED-CONTRACT-NATIVE-ACTION-01/samples-37.json) and [second sample run](CONSUMED-CONTRACT-NATIVE-ACTION-01/samples-91.json) preserve exact issued action subjects, raw identity differences and elapsed durations. A new run may change raw archive, package-history and timing observations. The chart is produced from seed 37. Mermaid flow and SVG source were checked locally. Hosted rendering was not exercised.

```sh
study=research/toolchain-and-collaboration/RT-11/CONSUMED-CONTRACT-NATIVE-ACTION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" "$RUSTC" "$(command -v ar)" \
    --samples "$out/samples-$seed.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/chart.py" "$study/samples-37.json" "$out/timings.svg"
cmp "$study/timings.svg" "$out/timings.svg"
```
