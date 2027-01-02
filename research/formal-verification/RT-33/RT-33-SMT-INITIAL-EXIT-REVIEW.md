# RT-33 — Independent review of the SMT-01–06 research exits

**Study ID:** SMT-INITIAL-EXIT-REVIEW-01

## Scope and falsifiers

This review evaluates only the six written SMT research exits at LLMLang revision `e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c`. It applies the autonomous research rules and the accepted requirement to separate source semantics, proof checking and search. The question is whether the initial research evidence supplies the named deliverables. The review changes no producer, checker, admission route or checklist. [Written exit criteria](../../../plan-smt.md#a-research-and-formalization) · [Completion rules](../../../PLAN.md#autonomous-research) · [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)

Before inspecting the evidence I recorded six disconfirming conditions. An inventory would fail if it omitted required version or license provenance, lacked a meaningful reuse boundary, or promoted a tool visit to verified support. A capability would fail if it admitted an unsupported operation or equated machine and mathematical results. A query interface would fail if sort, assumptions, polarity or scope identity were missing, or if transport became canonical. Format work would fail without a selected narrow profile or with silently admitted unchecked rules. The trust mapping would fail if it omitted required axioms or treated self-reported evidence as closed. Benchmark design would fail without a frozen labelled roster, control roles, reproducible command and limit descriptions, or an interpretable measurement protocol.

```mermaid
flowchart LR
    Rule["Six written exits at the pinned revision"] --> Audit["Examine source, verdict scope and preserved limits"]
    Input["Exact archived inputs"] --> Replay["Reproduce validators and independently derive selected labels"]
    Replay --> Audit
    Audit --> Pass["Supported initial research scope"]
    Audit --> Gap["Concrete missing artifact or synthesis"]
```

The right branches report research scope only. Production qualification and later benchmark results keep their own criteria.

## Criterion-level findings

| Exit | Finding at the reviewed revision | Exact basis and remaining boundary |
| --- | --- | --- |
| SMT-01 | **Open.** The pinned versions and proof interfaces are substantially present. The explicit reuse-versus-independent-implementation inventory and version-scoped algorithm boundary are not complete in the synthesis. | The inventory records Z3 and cvc5 source licenses, selected binary copyright/dependency facts, and reference checker reuse. The historical veriT source and build layers replay, and pinned Nixpkgs declares BSD-3-Clause for distribution version 2021.06.2. The historical container's two installer notices have identical BSD-style text. Whole-binary and dependency license scope remains open. The missing action is to record which exact external routes and code are reused as research references, which are implementation dependencies, which components LLMLang implements independently, and the version-specific algorithm/evidence boundaries and limits. Access to the modern 2026.05 archive is useful follow-up evidence and is outside the versioned historical inventory's scope. [Format inventory](RT-33-SMT-PROOF-INVENTORY.md) · [veriT archive](RT-33-VERIT-ARTIFACT-AVAILABILITY.md) · [Pinned Nixpkgs license metadata](https://github.com/NixOS/nixpkgs/blob/b6018f87da91d19d0ab4cf979885689b469cdd41/pkgs/by-name/ve/verit/package.nix#L39) |
| SMT-02 | **Supported for the declared research profile.** | The seven manifests cover typed Boolean and mathematical numeric terms, exact rational bounds, checked four-bit outcomes, extensional arrays and one explicit mixed Int/array frame. Mixed sorts, undeclared widths and unlisted combinations stay outside the profile. The finite shift claims cover left shift. The benchmark's bounded positive labels carry no larger domain. [Capabilities](RT-33-SMT-INITIAL-CAPABILITIES.md) · [Guarded division](RT-33-SMT-INITIAL-RESEARCH-READINESS.md#division-semantics-and-checked-correspondence) |
| SMT-03 | **Supported for the initial interface specification.** | The accepted interface reuses the RT-07 relational query. Typed declarations and ordered premises bind scope, polarity and source. Identical derived wire with a different typed projection and same syntax under a changed assertion context demonstrate why query and transport identities are separate. No general lowering correspondence is inferred. [Canonical query](../RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md) · [Typed projection](RT-33-SMT-PARALLEL-TYPED-PROJECTION.md) · [Exact cohort](RT-33-SMT-EXACT-COHORT.md) |
| SMT-04 | **Supported for the initial format choice.** | Ordered ASCII LRAT, RUP and legal deletion are selected for the bounded signed DIMACS profile. The manifest requires a unique final empty addition and names finite parser limits and exclusions. DRAT, CPC, Alethe, LFSC and internal rational rules have separate parser and trust evidence. LFSC is a source/interface comparison, and the historical veriT outputs fail before Carcara rule checking. [Selection](RT-33-SMT-INITIAL-CAPABILITIES.md#selected-experimental-certificate) · [Format comparison](RT-33-SMT-PROOF-INVENTORY.md) · [Internal rational certificate](RT-33-LINEAR-CERTIFICATE-BINDING.md) |
| SMT-05 | **Supported for the mapped routes.** | Six route classes identify exact artifacts and declared TCB dependencies, including parser, runtime, compiler and kernel boundaries. Logos retains 2,118 native-computation axioms, while 12 separate scalar closures have their own checking route. The pinned external kernel accepts two mathematical roots and refuses the asserted checker-report root. Compiler/runtime qualification and production source correspondence remain explicit conditions. [Trust map](RT-33-SMT-INITIAL-TRUST-BENCHMARK.md#trust-and-artifact-map) · [Dependency graph](RT-33-VCG-CHECKER-PDG.md) · [Kernel replay](RT-33-SMT-KERNEL-EXPORT-RECHECK.md) |
| SMT-06 | **Supported as a frozen initial cohort and protocol.** | The 297 logical observations span exact DIMACS, QF_LIA, QF_LRA, QF_BV and QF_AX, with independent finite, witness or checked-kernel labels and separate qualification controls. Excluding the swapped DIMACS control leaves 296 timing cases and 78 planned process units per round. Three unchanged licensed public submissions add six units. The protocol pins roster, budgets, command and tool identities, timing boundaries and reporting for refusal or missing evidence. Timings and released-library representativeness remain unmeasured. [Frozen labelled cohort](RT-33-SMT-EXACT-COHORT.md) · [Measurement contract](RT-33-SMT-INITIAL-TRUST-BENCHMARK.md#measurement-contract) · [Pinned public submissions](RT-33-SMT-LIB-SUBMISSIONS-SUDOKU.md) |

## Follow-up SMT-01 synthesis review

The open finding in the table describes the pinned evidence before the [engine reuse follow-up](RT-33-SMT-ENGINE-REUSE-BOUNDARIES.md), reviewed at LLMLang revision `222861364d82cec54360a5914c26937ddc8fb721` with receipt SHA-256 `81801ae46042f099137e733a84a8f33656e487e6642804225a3c2431a1c6c8eb`. I separately reviewed that follow-up and re-fetched the four cited Git blobs independently. The full byte digests, Git blob identities and cited declaration lines agreed for Z3's SMT context, cvc5's propositional and theory ownership interface, the historical Nixpkgs license declaration and Lean's source license. My own earlier archival inspection also independently matched the source-layer engine and installer-notice digests preserved by the follow-up.

**SMT-01 is supported with the follow-up.** It assigns Z3, cvc5 and historical veriT external reference roles, retains Lean LRAT as a bounded independent checking reference and states which parser, canonical query, admission and proof obligations LLMLang owns. The version and evidence boundaries are localized to named artifacts and coordination interfaces. The license declaration for the historical source distribution, notices in the archived source layer and complete deployment licensing are separate claims. No modern veriT archive, whole-application dependency audit or production evidence promotion was required for this bounded research decision. Together with the independently supported SMT-02–06 rows, the six written initial research exits are met in the reviewed combined evidence.

## Independent reconstruction and recorded checks

A separate script reads the raw receipts and enumerates satisfying Boolean assignments for each of five exact signed DIMACS inputs, binding each result to its frozen input hash. It uses signed nibble interpretation and exact integer arithmetic to recompute 1,024 addition and left-shift results. It uses rational truncation and a separate remainder expression for all 256 division pairs. The result is 239 representable values, 16 zero divisors and one overflow. Euclidean and truncated quotients differ on 81 of the 239 representable pairs. The script recomputes the planned whole-process denominator as `4 + 2 × (23 + 5 + 1 + 8) = 78`; the 256 scoped bit-vector inputs occupy one ordered process unit per engine. The script also checks the conditional CPC count and the three observed external-kernel dispositions against the original receipts. [Reconstruction script](SMT-INITIAL-EXIT-REVIEW-01/reconstruct.py) · [Independent observation](SMT-INITIAL-EXIT-REVIEW-01/evidence.json)

I reran the seven repository validators listed below with Python hash seed 91. Each output matched the maintained evidence bytes. These reruns support reproducibility. The separate truth enumeration, exact arithmetic and denominator reconstruction supply an independent calculation over the same archived inputs.

| Validator | Matched scope |
| --- | --- |
| [Proof inventory](SMT-PROOF-INVENTORY-01/check.py) | 19 upstream Git blobs and the pinned observation tools. |
| [Historical veriT](VERIT-ARTIFACT-AVAILABILITY-01/check.py) | Exact selected image layers, older binary, and all five producer/checker cases. |
| [Initial capabilities](SMT-INITIAL-CAPABILITIES-01/check.py) | Seven profiles, 27 bound observations and arithmetic populations. |
| [Exact evidence freeze](SMT-EXACT-COHORT-01/freeze.py) | 297 frozen labels and control references. |
| [Signed division](SMT-SIGNED-DIVISION-SEMANTICS-01/check.py) | Exact Lean and SMT inputs, 256 fixed-width pairs and the mathematical integer controls. The same-version Z3 from the other corpus was refused by the binary fingerprint guard. |
| [Kernel export check](SMT-KERNEL-EXPORT-RECHECK-01/check.py) | Exact rebuilt modules and selected external checked/checked/refused outcomes. |
| [Trust and benchmark design](SMT-INITIAL-TRUST-BENCHMARK-01/check.py) | 21 pinned artifacts, ten locally rehashed tools, six trust routes and six benchmark samples, with three manifest refusal controls. |

The historical veriT layer contains two identical 1,724-byte installer notices with SHA-256 `87df6125cc7b9e6731e915bdecabe0f57fed19b6b5b88d1aa213ecc2eecd5012`. The root of that source layer has no dedicated engine license file matching the license or copying name inventory, so the observation stays narrower than an exhaustive source-license review. No performance timing, deployment proof or hosted rendering was performed.

```sh
study=research/formal-verification/RT-33/SMT-INITIAL-EXIT-REVIEW-01
python3 -B "$study/reconstruct.py" research/formal-verification/RT-33 > /tmp/smt-exit-review.json
cmp "$study/evidence.json" /tmp/smt-exit-review.json
```
