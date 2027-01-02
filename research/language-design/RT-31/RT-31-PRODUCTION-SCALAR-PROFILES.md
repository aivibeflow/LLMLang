# RT-31 — Production scalar authoring, identity and native equivalence

[ADR-022](../../../draft/adr/022-syntax-dialects-and-shared-semantics.md) requires equivalent spellings of a canonical object to preserve semantics and semantic identity. The [three-profile research prototype](RT-31-CROSS-PROFILE-SPG-2026-11-24.md) compares infix, JSON and S-expressions through an experimental SPG elaborator. This experiment submits structured scalar trees through ChangeSets and compares them with ordinary braced source in the production Toolchain. It checks exact stored identity, generated Boogie, native outcomes and the effect of changing the actual operation. [PLAN §7.9](../../../PLAN.md#79-ai-oriented-syntax-experimentation-and-mcp-session-observability-rt-31)

## Compared inputs

The three bodies express an asymmetric signed branch, division that truncates toward zero, and multiplication before addition. For each body the public contract specifies its result at every input from `-10` through `10`, using independent arithmetic. The runner first submits the structured tree, then resubmits the server's rendered source verbatim, submits a compact braced spelling and adds one comment to that spelling. A separate change to a branch condition, division operand or precedence serves as a counterexample. This is a shared scalar semantic subset. Native records, effects and complex qualified calls require additional profiles and checks.

~~~mermaid
flowchart LR
    A["Structured tree through the public Toolchain API"] --> R["Read stored braced representation and exact identity"]
    R --> B["Resubmit exact source and alternate spellings"]
    B --> I["Compare stored source and ImplHash"]
    B --> P["Capture actual Boogie output and check the fixed contract"]
    P --> N["Build with both native optimizations and check every legal input"]
    O["Independent arithmetic and source mutations"] --> N
~~~

## Results

| Compared form | Exact identity | Captured proof effect | Native outcome |
| --- | --- | --- | --- |
| Structured submission and its verbatim rendered body | Same implementation hash | Same exact Boogie file | Same results |
| Compact braced source and its comment-only edit | Different implementation hashes | Files differ. They agree once the generated subject procedure identifier is renamed consistently. | Same results |
| Changed branch, division operand or precedence | Different implementation hash | Captured obligations differ even after renaming. The verifier rejects each body with a source-confirmed witness. | Publication refused against the fixed obligation. |

All twelve equivalent authoring subjects verify and agree with the independent arithmetic on all 504 ABI observations. The three behavior-changing subjects are refused. For each program the four equivalent submissions yield three distinct stored implementation identities and three distinct exact Boogie files. After replacing the known generated identifier consistently, each program has one Boogie text across those four submissions. The runner compares the entire resulting text and leaves its assertions and statements intact. It does not normalize arbitrary source rewrites or infer proof reuse from behavior alone.

The observed authoring distinction matters for frontend conformance. The structured path produces the same identity as its exact rendered text. A source formatting or comment edit can have the same native behavior and rendered proof structure and still alter `ImplHash` in this profile. The result isolates the current source-form contribution to identity without changing ADR-022. Any proposal to reuse existing proof evidence across those identities needs a separately checked mapping from the exact relevant proof context to the canonical semantic subject. This study leaves a parser-to-SPG theorem, full dialect coverage and live model and human outcomes open. The [follow-up proof reuse experiment](../../formal-verification/RT-33/RT-33-SCALAR-SPELLING-PROOF-REUSE.md) measures the production cache separately through ordinary previews.

The [corpus comparison](../../research-management/RT-00/RT-00-IDENTITY-CORPUS-BOUNDARY.md) traces the exact stored body input to the shipped identity routine and distinguishes the historical profile from the accepted [ADR-074](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/074-bodyhash-and-duplicate-discovery.md) canonical AST codec.

## Reproduce

Use the locked Toolchain server at repository revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14, Boogie 3.5.5, .NET 8.0.419 and Z3 4.13.3-1 on Linux x86-64. The [runner](PRODUCTION-SCALAR-PROFILES-01/run.py), [capture directory](PRODUCTION-SCALAR-PROFILES-01/captured/) and [receipt](PRODUCTION-SCALAR-PROFILES-01/evidence.json) preserve exact subjects, proof source digests, witnesses and both native result sets. Two Python hash seeds yield identical categorical observations and all twelve exact Boogie files. The diagram was checked against the actual paths. Hosted rendering was not tested.

~~~sh
fixture=research/language-design/RT-31/PRODUCTION-SCALAR-PROFILES-01
work=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" \
  --captured "$work/captured" > "$work/evidence.json"
cmp "$fixture/evidence.json" "$work/evidence.json"
diff -r "$fixture/captured" "$work/captured"
~~~
