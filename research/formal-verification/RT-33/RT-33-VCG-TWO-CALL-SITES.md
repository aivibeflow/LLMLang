# Typed modular obligations for two dependent pinned calls

**Registry study ID** `vcg-04-modular-generation`
**Research item** RT-33 · PLAN §2.7 · `VCG-TWO-CALL-SITES-01`
**Status** Additional partial evidence for c3 and c4
**Decision status** Exploratory under accepted [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
**Historical baseline** `3970ac7ac8e7a0e2df70bf5278aca3b5629460a8`
**Current applicability reviewed** `ac1434d2406977a774de23f6625cddfa1461dbd8`, with no changed maintained server or Toolchain inputs or relevant ADRs
**Evidence type** Ordinary Toolchain, detached executable generation and Lean kernel-checked finite role witnesses

## Question and source profile

The result of one modular call becomes the argument of another. A
valid actual computation on the exact provider can still be insufficient
under the first call's broader required contract. The second precondition
must hold for every result that the first contract permits. The two
calls can use the same provider identity while relying on different
required contracts.

The initial caller accepts input 0 through 2 and forwards the result
of two nested additions through separate call sites. The provider
accepts inputs 0 through 4 and promises an increment by one. The first
site requires that increment on 0 through 2. The second site requires
it on 1 through 3. The caller and public interface each promise input
plus two on the caller's interval. Everything in the fixture's finite
domains, including the deliberately widened outcomes, fits in I64.
The finite Lean model uses mathematical integers for those exact
inputs. Checked I64 behavior outside this domain lies outside the
experiment. The [preregistration](VCG-TWO-CALL-SITES-01/preregister.json)
records the cases, expected roles, falsifiers and the finite native
execution addendum before the respective runs.

## Completion evidence

| Criterion and observable check | Prediction or falsifier | Result | Evidence and independent check | Remaining scope |
| --- | --- | --- | --- | --- |
| c3 · Derive ordered typed call sites and modular role roster from ordinary authored source | Two exact UTF-8 source spans, two distinct required hashes, and the first result passed as the second argument. Each role's witness list must match independently stated finite expectations. An omitted or switched role, altered value flow or unresolved pin falsifies this fixture. | The decoder matched both source sites to ordinary MCP SPG call edges and verifier attempts. Detached Lean emitted 11 rows per profile and kernel-checked equality to the finite oracle. The normal reference commit published and the exported native caller returned 2, 3 and 4. | [Templates and runner](VCG-TWO-CALL-SITES-01/), [Lean generator](VCG-TWO-CALL-SITES-01/Modular.lean), [source, VIR and exact attempts](VCG-TWO-CALL-SITES-01/raw-37.json), [reference backend input](VCG-TWO-CALL-SITES-01/captured/reference.bpl). | c3 remains open. The candidate generation is detached from the maintained verifier. Projected frame/effect and loop and recursion termination generation are outside the fixture. |
| c3 · Distinguish legal exact execution from broader required outcomes | A tighter second domain admits no argument 3. Broadening the first result to allow plus two can pass argument 4 to the second site on original input 2, even though the exact provider only returns 3 there. Replacing a modular witness by an unsupported concrete diagnosis falsifies the expected distinction. | The tight case produced an ordinary confirmed source violation at original input 2, second argument 3. The broad case produced one abstract precondition failure and two wrong outcomes along legal abstract call branches. Ordinary verification reported `UNKNOWN` with no confirmed source precondition witness and refused commit. | [Tight case capture](VCG-TWO-CALL-SITES-01/captured/tight_second.bpl), [broad case capture](VCG-TWO-CALL-SITES-01/captured/wide_first.bpl), [source-confirmed and independent abstract observations](VCG-TWO-CALL-SITES-01/raw-91.json). | This checks a dependent result flow over two pure calls. Additional effects and nondeterministic policies remain separate. |
| c4 · Changed exact provider and changed public promise | The new second implementation returning plus two violates its unchanged provided promise. The alternate public claim can fail even when the provider, pin requirements and caller body remain unchanged. Each ordinary commit must refuse. | Both controls refused. The detached replay isolates the changed second provider's five body witnesses and the changed public guard's three outcome witnesses. Old portable/native call compatibility remained verified where its required contracts were still established. | [Changed provider input](VCG-TWO-CALL-SITES-01/captured/changed_provider.bpl), [changed public input](VCG-TWO-CALL-SITES-01/captured/changed_public.bpl), [exact ordinary failures and context-bound attempts](VCG-TWO-CALL-SITES-01/raw-37.json). | c4 remains open for write path and rank changes in the generator and applicability gate. |
| c4 · Missing or stale candidate record | Omit the second-precondition row from the otherwise valid candidate. Reuse the reference candidate against each changed authority, then retry by replacing its subject digest. Acceptance would falsify this evidence boundary. | The detached assembly refused the missing row and all stale and relabeled bundles under the current exact generated roster and finite witness lists. The normal legacy gate separately refused all four changed requests. | [Admission checks](VCG-TWO-CALL-SITES-01/check.py) and [replay controls](VCG-TWO-CALL-SITES-01/raw-91.json). | Checks apply to candidate assembly with a fresh independent rerun. Production import, arbitrary receipt authentication and these mutations for loop and projected profiles are still open. |

## Representation and obligations

```mermaid
flowchart LR
    S["Authored body, typed signature and exact contract rules"] --> P["MCP resolved SPG and both pinned edges"]
    P --> V["Research VIR: two ordered typed sites with source spans"]
    V --> A["First required input and all permitted outcomes"]
    A --> B["Second input obligation for each first outcome"]
    B --> C["Caller output and public refinement"]
    V --> F["Exact provider body and required refinements at each site"]
    F --> C
    P --> L["Separate legacy Boogie verification and commit"]
    O["Independent finite witness lists"] --> K["Lean kernel equality checks"]
    K --> C
```

For each call, the required precondition constrains permitted input.
Provider conformance tests the exact implementation against its
provided relation. Required input refinement checks that every
required input is within the provider's domain, and required outcome
refinement checks that every outcome the provider promises on that
domain is allowed by the required relation. The candidate generates
these four roles for each site. The remaining roles are the caller's
output obligation and the input and outcome sides of public
refinement. If the second call precondition fails on an abstract
trace, that trace cannot subsequently justify a caller outcome. Its
failure remains visible in the separate precondition row.

The VIR stores both provider and required pins, exact source bytes,
contract hashes and typed rule readback, interface binding and the two
half-open source spans. The restricted decoder refuses shapes outside
this grammar. In this profile the SPG stores candidate call petitions
by exact provider and required-contract pair. The two required
contracts are distinct. The exact check covers distinct pins. Occurrence handling for repeated
pins in the maintained SPG remains outside this scope.
Lean emits witness rows over the decoded contracts. Python states
the opposing witness sets from preregistered fixture meanings. The
emitter and the finite oracle share the declared roles and inputs.
The kernel checks equality of each entire emitted roster to its
independent expected rows. These are five exact finite equalities. General source and compiler correspondence
remains open.

| Case | Independent failing roles and witness examples | Ordinary disposition |
| --- | --- | --- |
| Reference | All 11 witness lists empty. | `VERIFIED`, published, native inputs 0, 1, 2 return 2, 3, 4. |
| Tight second pin | Second precondition at input 2 and argument 3. | `REJECTED`, exact source counterexample at the second call. |
| Broader first required outcome | Second precondition at input 2 and abstract argument 4. Caller outcome faults on traces `(0,2,3)` and `(1,3,4)`. | `UNKNOWN`, commit refused without a confirmed source precondition counterexample. |
| Changed second provider | Second provider body has five faults on its provided domain, starting at input 0 with actual value 2. | `REJECTED` on provider body while both call-compatibility attempts verify. |
| Changed public promise | The three public outcome pairs starting with `(0,2)` disagree with the plus-three public promise. | `REJECTED` on public refinement while both call-compatibility attempts verify. |

The [single pinned I64 call](RT-33-NATIVE-VCG-CALL.md) distinguishes a
required relation from concrete replay. The [mandatory constant call](RT-33-VCG-MANDATORY-SCALAR-CALL.md)
separates body, required, caller and public proofs. The
[projected call](RT-33-VCG-PROJECTED-CALL.md),
[loop](RT-33-NATIVE-VCG-LOOP.md) and
[recursion](RT-33-NATIVE-VCG-RECURSION.md) studies retain their separate
model and production limits. This report adds checked generation and
ordered result flow over an exact admitted two-site scalar subject.
The ordinary gate retains its existing proof authority.

## Reproduction and quality review

The [runner](VCG-TWO-CALL-SITES-01/check.py) checks the prepared server
digest and build input equality against source
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Ordinary MCP creates and
reads the two source sites and their rules, verifies, commits or
refuses, and builds the accepted reference on hosted Linux x86-64.
The unchanged legacy verification command is observed through the
existing transparent Boogie capture wrapper. Its returned digest
identifies the archived input, and reported procedure names occur in
those bytes. Detached Lean uses generated data and returns independent
rows after kernel checking. The exact binary and source digests,
captured Boogie runs and witness rows are retained in the JSON and
raw BPL archives.

```sh
probe=research/formal-verification/RT-33/VCG-TWO-CALL-SITES-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    --captured "$out/captured-$seed" > "$out/raw-$seed.json" || exit 1
done
python3 -B "$probe/compare.py" "$out/raw-37.json" "$out/raw-91.json"
diff -r "$probe/captured" "$out/captured-37"
diff -r "$probe/captured" "$out/captured-91"
```

The available tools were CPython 3.12.14, Lean 4.36.0, Boogie 3.5.5,
.NET 8.0.419, Z3 4.13.3 and Rust 1.85.1. The finite proof axiom audit
reports `propext`, `Classical.choice` and `Quot.sound` for each
generated equality. The experiment records categorical dispositions,
11 rows in each of five exact cases and no timings, so the diagram and
table convey the result directly.

| Gate | Assessment |
| --- | --- |
| Q1 · Traceability | Pass. Plan, baseline, input bytes, attachments and preregistered expectations are named. |
| Q2 · Inspectable method | Pass. Typed scope, raw MCP and emitter observations, generated wire captures, runner and replay checks are present. |
| Q3 · Claim classification | Pass within scope. Ordinary trusted legacy verification, detached kernel finite equalities, source counterexamples, abstract witness traces and three native reference values are distinct. |
| Q4 · Falsifiers | Pass for omission, changed exact pins, changed provider body and changed public promise. Missing loop, projected write/rank controls, same-pair repeated calls, wider integers, independent reviewer and rendering were outside this run. |
| Q5 · Decision safety | Pass for partial disposition of c3 and c4. The detached VCG does not become the source of production proof authority. |

The next step for c3 and c4 is to repeat exact source-derived generation
and obligation omission checks on the already admitted loop, recursive
and projected profiles. It must include separate controls changing a
write path and a rank. The candidate's current result leaves those
obligations open in the [VCG-04 plan](../../../PLAN.md#27-native-verification-ir-and-certified-vcg).
