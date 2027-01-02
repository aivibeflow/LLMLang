# RT-11 — Invalidation of a C consumer of an emitted Toolchain header

- **Registry study:** `compiler-invalidation`, criterion c2.
- **Experiment:** GENERATED-HEADER-INVALIDATION-01.
- **Status:** Executed for one generated Linux x86-64 C interface and one downstream translation unit.
- **Baseline:** `cb892961ffb18600f0ce3cfc7f08d733d96b3e1b`.
- **Evidence:** Ordinary verified package authoring, normal native builds, actual GNU Make dependency decisions and fresh C rebuild comparison.
- **Decision status:** No production compiler policy selected.

## Problem and hypotheses

A verified contract edit may change the generated compiler input without
changing the exported C interface. A subsequent ABI edit may instead
require a new downstream C compilation even if the LLMLang canonical
function body and the C consumer source remain identical. This experiment
compares both changes and a timestamp-only control using a real generated
header and an observed dependency rule.

The [preregistered scope](GENERATED-HEADER-INVALIDATION-01/protocol.json)
requires ordinary Toolchain builds, actual compiler invocation counts and
byte equality with a clean C build. A changed generated declaration
that did not invalidate would falsify the experiment's correctness
hypothesis. An older C object is never linked or called with a mismatched
ABI.

## Prior art and alternatives

The [ordinary contract edit experiment](RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md)
observes a different generated Rust input and an identical delivered ELF
and header after a contract edit. The
[verified candidate reuse experiment](RT-11-VERIFIED-CONSUMED-ACTION-REUSE.md)
separates ordinary verification from compiler skips made by a research
adapter. The [header lookup study](RT-11-HEADER-LOOKUP-FALLBACK-2026-11-25.md)
checks selected and absent files in ordered header search. Here one
explicit generated header path stays selected in every arm, so its bytes
and timestamp are the varied downstream inputs.

An unconditional fresh C build is a comparison point. The alternative
uses ordinary GNU Make and the dependency file produced by GCC. The
fixture copies the exact Toolchain header to the fixed path `selected.h`
only when its bytes change, apart from the declared rewrite control.
That staging is a local fixture choice. The ordinary Toolchain runs its
existing build path, independent of the downstream Make decision.

## Formal model and assumptions

All three packages export the same C symbol and use the identical
[canonical body](GENERATED-HEADER-INVALIDATION-01/bodies.json).
The first signature takes and returns I32 with input range [0, 10].
The second widens the provided and public domain to [0, 20] while
keeping the signature. The third preserves that predicate and changes
the parameter and result widths to I64. Every providing implementation
and its public contract pass normal verification before publication.

The unchanged [C translation unit](GENERATED-HEADER-INVALIDATION-01/probe.c)
observes the result type width from the generated declaration and calls
the exact matched provider at 0, 3 and 10. An independent reference
expects width four or eight followed by those three values. The
[Make rule](GENERATED-HEADER-INVALIDATION-01/Makefile) invokes GCC with
`-MMD -MP` and includes the resulting depfile. The depfile lists
`probe.c` and `selected.h` for the object target. The runner separately
links and executes each matched object and current library.

```mermaid
flowchart LR
    C["Ordinary verified package and exact snapshot"] --> B["Normal Toolchain build invokes rustc"]
    B --> A["Exact library and generated header"]
    A --> H["Materialize selected header"]
    H --> M["Ordinary Make reads compiler depfile"]
    M --> O["Retain or compile the C object"]
    O --> V["Link matching library and check C ABI"]
    F["Independent fresh C directory"] --> O
    F --> K["Compare exact warm and fresh C objects"]
    O --> K
```

## Results

| Request | Generated header compared with original | Ordinary rustc calls | Warm C compilation calls | Fresh C compilation calls |
| --- | --- | ---: | ---: | ---: |
| Original I32 | Baseline | 1 | 1 | 1 |
| Repeat original with incumbent outputs | Same bytes | 1 | 0 | 1 |
| Widen contract on I32 | Same bytes | 1 | 0 | 1 |
| Change emitted ABI to I64 | Different bytes | 1 | 1 | 1 |
| Exact I64 snapshot reimport in clean catalog | Same as warm I64 | 1 | Unmeasured | 1 |

The contract-only edit changes the contract hash and generated Rust
digest. The full ELF and 164-byte emitted header nevertheless match
the original byte for byte. The downstream C object has the same 1,840
bytes in the matching warm and fresh cases. The wider ABI changes the
digest of both delivered files and the downstream object even though
the file sizes are unchanged. Warm and independently fresh C object
digests agree within every row. Each matched native result is
`[4, 0, 3, 10]` for I32 and `[8, 0, 3, 10]` for I64.

The repeat original ordinary Toolchain request replaces both
incumbent inodes and reproduces both exact files after one further
rustc invocation. Across each replay there are five actual rustc
calls, two base warm C compilation actions and five fresh C compilation
actions. These counts exclude the separate linking probes and report
work performed in compiler actions, without latency measurements.
The actual ordinary build receipt is `unchecked`, separate from the
verified package authoring state.

### Negative control

Rewriting the same exact I64 header bytes creates a newer observed
file timestamp than the incumbent object. The actual Make/GCC path
compiles once more. Its output is byte-identical to the original I64
object, and the independently linked probe agrees. The extra action
is avoidable for this fixture under the same-byte preserving staging
choice. It is an observed consequence of the declared timestamp
rule, independent of whether ordinary LLMLang compiler work can be reused.

## Reproduction and limits

The [runner](GENERATED-HEADER-INVALIDATION-01/check.py) pins the
ordinary Toolchain image from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`,
the prior rustc observer and matching package sources. Measurements
use Linux x86-64, Rust 1.85.1, GCC 14.2.0, GNU Make 4.4.1 and
CPython 3.12.14. The
[recorded generated headers](GENERATED-HEADER-INVALIDATION-01/headers/)
preserve the exact compiler-consumed bytes. The independent
[comparison](GENERATED-HEADER-INVALIDATION-01/compare.py) recomputes
the scoped [summary](GENERATED-HEADER-INVALIDATION-01/evidence.json)
from both raw ledgers. The
[37](GENERATED-HEADER-INVALIDATION-01/replay-37.json) and
[91](GENERATED-HEADER-INVALIDATION-01/replay-91.json) ledgers differ
only in fresh authoring snapshot identities.

```sh
study=research/toolchain-and-collaboration/RT-11/GENERATED-HEADER-INVALIDATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC" --headers "$out/headers-$seed" \
    > "$out/$seed.json" || exit 1
  diff -r "$study/headers" "$out/headers-$seed" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" "$study/headers" | cmp "$study/evidence.json" -
```

The table exposes the exact categorical costs without a timing chart.
Hosted diagram rendering and separate human review remain pending.
The observed C policy covers one header and ordinary files. General
negative lookup, races and transitive SDK discovery stay outside scope.

## Decision boundary and traceability

The downstream action can distinguish a generated ABI change from an
exact header that happens to be emitted by a new verified source
contract. This comparison supports validating the specific emitted input
at the consumer's boundary. The C consumer directly reads the header;
its action never consumes the LLMLang contract or verified graph. The
ordinary Toolchain executes rustc on all observed requests, including
where its delivered bytes match the previous build. Criterion c2
remains open for actual production compiler action reuse against
the consumed contract and its complete action dependencies.
[PLAN §3.2](../../../PLAN.md#32-incremental-analysis-and-invalidation) · [Stage 3 registry](../../research-management/registry/stage-3.json)
