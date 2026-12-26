# Recommendation reversals at native evidence boundaries

- **Registry study** `synthesis-recommendations`, criterion c2.
- **Experiment** NATIVE-BOUNDARY-REVERSALS-01.
- **Baseline** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3`.
- **Evidence** Exact native observations and independent finite reanalysis.
- **Decision status** Scoped synthesis under existing ADRs.

The [architecture recommendations](ARCHITECTURE-RECOMMENDATIONS.md) distinguish semantics, native artifacts and publication. The [earlier ordered-resource comparison](SCOPED-RECOMMENDATION-REVERSALS.md) isolated scheduling scope and cost on interpreted profiles. This tranche asks which native routes remain eligible if a consumer requires ordered effects, exact artifact bytes or current checked publication. The [registered scope](NATIVE-BOUNDARY-REVERSALS-01/protocol.json) and [direct raw sources](NATIVE-BOUNDARY-REVERSALS-01/direct-inputs.json) bind seven questions and the exact inputs.

```mermaid
flowchart LR
    O["Required observable"] --> P["Check value and ordered effects"]
    P --> A["Check exact artifact and consumer scope"]
    A --> C["Check current authority and evidence class"]
    C --> V["Scoped route or unresolved condition"]
```

Each gate can ask for stronger evidence. Observations from separate fixtures require a shared exact subject and authority before they can be combined. The comparison is categorical and preserves missing or incomparable cost terms.

## Results and smallest outstanding tests

| Question | Scope where the recommendation changes | Smallest outstanding test |
| --- | --- | --- |
| **LL-014 · POSIX API** | Both positioned I/O controls kept the final file and status on all eight lanes yet moved A's cursor from 2 to 5 and changed its next byte from `c` to `f`. Explicit cursor effects remain necessary when further handle observations are allowed. A final-bytes check accepts all sixteen controls. [Positioned I/O](../../compiler-and-translation/RT-13/POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md) | Replay the cursor and EOF checks through the ordinary positioned-operation interface. A contract hiding further handle observations needs its own applicability argument. |
| **LL-016 · target bindings** | Host Linux, two Linux-user guests and WASI pass 56 common normal cases. Two WASI controls refuse a missing import. A rights failure has different raw numbers on Linux and WASI. An exact errno requirement makes the normalized receipt insufficient on its own. [Target and loader outcomes](../../compiler-and-translation/RT-13/POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md) | Retest the refusal with a declared target ABI wrapper and verify both the raw and normalized result. |
| **LL-020 · LLVM boundary** | The value-key reuse control has zero scalar and 21 ordered-effect mismatches in 27 native cases. Node-only reuse has six scalar and 27 ordered mismatches. Preserve ordered occurrences when the provider can expose a read. [Optimized linked slice](../../compiler-and-translation/RT-13/RT-13-PRODUCTION-READ-OCCURRENCE-SLICES.md) | Check a source-bound premise that the reads are interchangeable, and replay the same linked optimization in hosted CI. |
| **LL-021 · action cache** | Warm and clean Rust archives differ by 1,792 bytes with the same tested crate identity. Eleven consumer tests pass and three older-archive controls refuse. Loopback Bazel retrieval records four fresh hits and refuses a revoked client. Consumer compatibility and byte-exact authorized reuse have distinct scopes. [Consumer metadata](../../toolchain-and-collaboration/RT-11/RT-11-ORDINARY-RUSTC-METADATA-CONSUMER.md) · [Bazel action cache](../../toolchain-and-collaboration/RT-11/RT-11-ACTION-BAZEL-CONSUMER.md) | Check a consumer of one differing metadata table, then require exact dependencies and authority on an ordinary Toolchain cache retrieval. |
| **LL-023 · validation-gated commit** | Two stale requests refuse, while fresh checking refuses both substituted providers. Two separately valid siblings publish. Coordinated plan and Git authority still require a joint route. [Caller revision commit](../../toolchain-and-collaboration/RT-20/RT-20-ORDINARY-CALLER-REVISION-COMMIT.md) | Submit one ordinary commit with an exact base and action roster. Omit a required caller rebind and check the selected Git tree remains untouched. |
| **LL-024 · workspace operations** | Direct HTTP and MCP stdio preserve the local catalog across an external checkout change. Sixteen Git and SPG comparisons match, four stale requests refuse, and explicit import sees the new snapshots. [Tracked import restart](../../toolchain-and-collaboration/RT-19/RT-19-TRACKED-IMPORT-RESTART.md) | Interrupt a competing authorized publication at the same ref and snapshot boundary under each candidate strategy. Check the reopened snapshot and branch together. |
| **LL-028 · native verification** | The exact mixed-state certificate is valid. Withholding the lower bound invalidates it, and automatic exports have holes. The review qualifies zero of eight complete candidate workload groups. Six matching conditional syscall rows coexist with a scalar refusal without Boogie. [Alethe premises](../../formal-verification/RT-07/RT-07-ALETHE-MIXED-STATE-PREMISES.md) · [Migration review](../../formal-verification/RT-33/RT-33-VCG-MIGRATION-EVIDENCE-REVIEW.md) | Reproduce the exact scalar obligation through ordinary native whole-package authoring, then qualify the full mandatory matrix with equivalent evidence strength. |

The [machine receipt](NATIVE-BOUNDARY-REVERSALS-01/evidence.json) binds seven prior recommendations and their exact supporting inputs. Independent code recomputes the sixteen descriptor controls, all 27 cases per read-occurrence export and the warm/fresh archive difference directly from observations. A recommendation ignoring a witnessed condition would fail the corresponding applicability check. Cross-architecture performance, coordinated authorization, complete solver migration and the remaining questions keep [criterion c2](../registry/synthesis.json) open.

## Reproduction

Use CPython 3.12.14 and Git 2.56.1 with the baseline available. The [runner](NATIVE-BOUNDARY-REVERSALS-01/check.py) reads immutable Git inputs. Both seeds produce byte-identical receipts. Mermaid was checked as source with hosted rendering outside this review.

```sh
study=research/research-management/planning-and-synthesis/NATIVE-BOUNDARY-REVERSALS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```
