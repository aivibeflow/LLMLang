# RT-32 contract and termination from an ordinary Toolchain SPG countdown

- **Registry study ID:** spg-lean-translation.
- **Local experiment ID:** production-spg-countdown-01.
- **Status:** Completed for stored SPG extraction and the declared model. Native production correspondence remains blocked.
- **Decision status:** No decision requested.
- **Baseline:** ab2087a6f6c99d8c67ec77f472aad56d7433a023.
- **Prepared Toolchain source:** a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1.
- **Lean kernel release:** 4.36.0, 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9.
- **Evidence type:** Ordinary Toolchain source and store observations, exact profile extraction, generated obligation checking and independent finite oracle.

## Problem and hypotheses

Can a source countdown written through the ordinary deployed MCP Toolchain supply exact numerical contract and termination obligations from its stored SPG records? Use a no-dependency edition 2.5.8.1.1 braced function with signature (n: U64) -> U64, required precondition n <= 8 and result == 0, and one local mutable counter initialized from n. The original body repeats guarded positive decrement by one and returns the counter. Two ordinary authored controls alter only the return expression to remaining + 1 or the decrement to zero. The first changes the result while preserving the intended measure. The second invalidates the decrease and is never run natively. The supported extraction profile has one guarded loop, U64 arithmetic and no calls beyond the generated language form. Extract the selected function body, interface, signature and provided/public Contract from the actual workspace SPG, not from the input template alone.

Check the standard verify/commit/build results without overriding a refusal. If the original package publishes and builds through the ordinary route, compare all nine admitted values at O0 and O3 with an independent finite sequential oracle and the generated Lean evaluation. A capture of an ordinary workspace is not a successful commit or deployed proof admission. The Lean module is generated from the selected records and binds exact source and checker identities. A known valid proof of the older body must refuse for a changed subject even if it still compiles by itself.

The original unqualified scalar signature stopped at the deployed scalar grammar before a stored function could be obtained. In a separately labelled follow-up, retry the three unchanged bodies with the supported explicit safe callable qualifier. This is the ordinary callable-effects route and has its own signature identity and verification boundary. Do not reuse evidence across the two signatures or treat an unsupported verifier as success. Only perform the normal commit/build procedure under the reported existing status and verify that the changed or non-terminating control is never built.

## Completion criteria and evidence

| Criterion and test | Falsifier | Observed result | Exact evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| SP-01. Author via ordinary MCP, then resolve exact selected SPG body, signature and both contracts. | Missing row, mismatched implementation or required bounds, target/edition drift, or claiming an unobserved publication. | Plain scalar authoring rejects all three. All three explicit-safe variants are stored in the ordinary workspace with distinct body identities and a shared contract. | The runner checks the exact workspace-table rows against ordinary MCP object reads and the pinned helper and tool identities. | Other SPG shapes remain outside the extractor. |
| SP-02. Generate, check and bind the result and decrease obligations. | Changed-body contract unexpectedly checks, stalled update receives a decrease proof, or old valid proof is reused for the changed subject. | The baseline contract and decrease check. Changed return fails the original postcondition, stalled decrement fails termination, and an old valid theorem cannot be relabelled for the changed exact subject. | Generated source, compiled identities, axiom audit and independent model samples are retained. | General source-extraction and lowering theorems remain open. |
| SP-03. Compare ordinary build and native results where available with the independent oracle. | Exact signed/unsigned range or runtime differences, an unrecognized status, or a bypass of verification. | The ordinary verifier leaves body conformance and public refinement UNSUPPORTED, and the exact baseline commit returns VerificationFailed. | No package is created and no native run is requested. All nine in-domain inputs for each terminating model agree with an independent sequential interpretation. | Keep any verification route or correspondence not exercised outside the closure claim. |

## Prior sources and alternatives

The [generated mutual termination](RT-32-GENERATED-MUTUAL-TERMINATION-2026-11-24.md) study checks a prototype-generated recursive Boolean pair. The [Darwin replay](RT-32-DARWIN-SPG-OBSERVATION-REPLAY-2026-12-18.md) binds two scalar observation witnesses and their verifier identities across hosts. [RT-33's flat-arena study](../RT-33/RT-33-NATIVE-VCG-RECURSION.md) uses archived SPG subjects for an occurrence-level recursion comparison. This experiment supplies new, fresh workspace SPG records through ordinary authoring and constructs a distinct countdown obligation from them. Verifying a hand-transcribed independent Lean countdown alone would leave the actual selected body and contract untested.

## Definitions and method

The declared profile is a single, quiet, explicit-safe U64 function in edition 2.5.8.1.1. It initializes a local counter from its argument, performs one guard-checked natural subtraction, then returns the remaining count with an optional fixed offset. The exact provided and public contracts both require the input to be at most eight and promise a result of zero. The executable adapter admits only this fixed shape and the two named controls. It reads the implementation, callable signature, contract clauses, target-independent selected binding and Linux x86-64 C export from the stored workspace graph. Separate MCP reads match the persisted implementation, signature and interface rows. The profile excludes imports, unreconciled target layout, calls and other effects.

The unsigned model treats a value as the corresponding natural number. A positive remaining count makes subtraction by one well-defined and strictly decreases the measure. The generated bound check keeps the subtraction inside U64. The ordinary guarded loop has no state except that counter. The adapter generates definitions, a decrease obligation, an exact result claim, and a scope-indexed type for the proof. The scope covers the actual selected workspace fields and exact body bytes. There is no published package snapshot identity because the ordinary package gate refuses the example.

```mermaid
flowchart LR
    A["Ordinary safe authoring and stored SPG"] --> E["Independently compare exact selected rows"]
    E --> G["Generate Lean obligations for exact source scope"]
    G --> K["Kernel checks result, decrease and scope"]
    E --> O["Independent sequential model interpretation"]
    O --> C["Compare nine bounded inputs per terminating variant"]
    K --> C
    A --> V["Existing Toolchain verification"]
    V --> B["Unsupported obligations: commit blocked"]
```

The diagram separates the independently checked exact-source model from the ordinary verification and publication route. It has no edge that authorizes a native build with the research theorem.

## Results and evidence classes

| Exact body variant | Ordinary Toolchain observation | Independent result |
| --- | --- | --- |
| [Countdown by one](PRODUCTION-SPG-COUNTDOWN-01/baseline.body.json) | The unqualified scalar grammar rejects the mutable local. The explicit-safe profile stores the exact body and both contracts. The verifier reports `UNSUPPORTED`; ordinary commit returns `VerificationFailed` and leaves no package. | The kernel checks the decreasing function and `result = 0` under the exact stored clause. All nine admitted inputs produce 0 in the generated model and independent sequential interpretation. |
| [Changed return](PRODUCTION-SPG-COUNTDOWN-01/changed-result.body.json) | Explicit-safe authoring stores a distinct implementation under the unchanged signature and Contract. Body conformance and public refinement remain unsupported. | Termination and the actual result of 1 check. The kernel rejects the original result obligation with `1 = 0`. All nine model observations produce 1. |
| [Zero decrement](PRODUCTION-SPG-COUNTDOWN-01/stalled.body.json) | Explicit-safe authoring stores a third implementation under the unchanged signature and Contract. Both required checks remain unsupported. | The generated kernel termination condition fails. Input 1 leaves the measure at 1 after an iteration. There is no native execution of this control. |

The plain authoring refusal is the exact diagnostic “expected a plain immutable local name.” Explicit-safe authoring uses its real callable signature and does not change the source template to route around the publication gate. The [receipt](PRODUCTION-SPG-COUNTDOWN-01/evidence.json) records its safe stored identity, the two unsupported obligations and the refused baseline commit. The changed controls were inspected and checked independently, without any commit or build attempt.

The model sampler implements the loop directly, decrements an independent Python counter and records the result and iteration count for inputs 0–8. It shares the stated arithmetic and exact source grammar with the extractor. It checks 18 model evaluations, not native implementation runs. Falsifiers are an independent mismatch, a changed selected record, a wrongly accepted postcondition or stalled measure, and an admission failure to distinguish exact subjects. In the last kernel negative case, the original proposition is held constant and the proof is offered at the changed exact subject index. Lean rejects that term by type mismatch even though the original module compiles.

Lean reports `propext` and `Quot.sound` for the baseline scoped contract and result lemma, and additionally `Classical.choice` for each decrease-and-range statement. These are recorded actual dependencies, not a project policy admission of any emitted proof. The original source, SPG-to-natural mapping, byte comparison and independent model remain part of the trusted correspondence. Exact hashes make the inputs inspectable and cannot supply a missing semantic theorem.

## Limitations and decision boundary

The ordinary Toolchain result is a successful workspace authoring observation and a failing existing verification gate. No native implementation was built or executed. The checked proof applies to the generated natural model, with a strict source extractor and bounded independent interpretation. There is no mechanized correspondence from the actual deployed parser and SPG lowering to that model or to loaded native code. Extending this result requires an approved exact proof-admission route for the callable shape and a native execution and correspondence check through the normal publication path.

## Draft impact and traceability

This exact stored-SPG case advances [spg-lean-translation c2](../../research-management/registry/stage-2.json) under the [RT-32 plan](../../../PLAN.md#24-verified-spg-to-lean-pipeline-rt-32). Keep c2 open for the missing implementation correspondence and admission. It does not exercise the issuer-rotation criterion. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) continue to separate generated obligations, checked proof, artifact identity and policy. The experiment adopts no change to the callable profile, Toolchain or verification gate.

## Reproduction and quality review

Use CPython 3.12.14 and the pinned Linux x86-64 archived Toolchain, Lean 4.36.0, Rust 1.85.1, Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419. The [runner](PRODUCTION-SPG-COUNTDOWN-01/check.py) reads source and executable identities, creates ordinary workspaces in a disposable catalog and uses actual Lean kernel checks. Both Python hash seeds 37 and 91 produce identical evidence, including generated source and compiled proof digests.

```sh
study=research/formal-verification/RT-32/PRODUCTION-SPG-COUNTDOWN-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" --server "$LLMLANG_SERVER" \
  --lean "$LEAN" --rustc "$RUSTC" --boogie "$BOOGIE" --z3 "$Z3" --dotnet-root "$DOTNET_ROOT" \
  > /tmp/llmlang-production-spg-countdown.json
cmp "$study/evidence.json" /tmp/llmlang-production-spg-countdown.json
```

Q1 passes for the exact source, scope and tool identities. Q2 passes for the inspectable extraction and generation method. Q3 passes for the observed workspace and conditional model distinctions. Q4 passes for the independent finite model and three kernel controls. Q5 passes for retaining the verification gate and wider acceptance work. This is a finite categorical study and no timing was measured. The diagram reflects the verified route; hosted rendering was outside the check.
