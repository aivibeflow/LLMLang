# Ordinary Toolchain routing for two proof benchmark cases

**Registry study ID** `contract-corpus-routing`
**Research item** PLAN §1.3.2.3 · RT-33 · `TOOLCHAIN-ROUTING-01`
**Status** c3 partial · c4 met in the ordinary Toolchain evidence gate
**Outcome** Supported within the selected finite case and authority boundaries
**Historical baseline** `ab2087a6f6c99d8c67ec77f472aad56d7433a023`
**Current applicability reviewed** `a2bdd53425e67d6108182174f5cc1df7461d1a8b`, with no changes to the selected cases, verifier, library, Toolchain or applicable ADR inputs
**Decision status** Existing [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
**Evidence type** Executable and source review

## Question and scope

The benchmark distinguishes whether an intended requirement is faithfully
expressed, whether a required obligation is emitted and routed, and whether
checked or assumed evidence supports that exact claim. The finite Python
benchmark checks development case witnesses. Its output alone cannot
identify the verification route selected by the ordinary Toolchain.

This study binds two benchmark seeds to exact authored scalar bodies and
a shared truth-table contract. [POB-013](cases/POB-013.json) requires a
non-vacuous acceptance set and has a reject-all mutant.
[POB-024](cases/POB-024.json) tests correspondence after dropping the upper
bound. The input domain is all seven integers from −2 through 4. Each
correct implementation must return integer 1 exactly for 0, 1 and 2 and
return 0 for the other four inputs. The contract’s input requirement
admits all seven. Rejecting every legal input by always returning 0
fails the claim even though the caller-side input requirement stays
inhabited. The [preregistration](TOOLCHAIN-ROUTING-01/preregister.json)
records independent predictions, falsifiers and the amendments to
exercise ordinary authoring failure and actual partial publication.

## Completion evidence

| Criterion and test | Expected outcome or falsifier | Observation | Exact evidence and independent check | Disposition |
| --- | --- | --- | --- | --- |
| c3 · POB-013 and POB-024 body and public obligations | Each correct implementation emits linked body-conformance and public-refinement roles through Boogie with inhabited domains. Native outputs match independently specified sets. A missing role, missing legal positive witness, wrong mapping or wrong publication falsifies the scoped expectation. | Four initial exact verification rows, two body and two refinement, were `VERIFIED`. Both domains were reported inhabited. Native exported functions returned all 14 predicted values. Input zero was admitted by the POB-013 function. | [Exact Boogie reference input](TOOLCHAIN-ROUTING-01/captured/reference.bpl), [reference run records and native values](TOOLCHAIN-ROUTING-01/raw-37.json) and [independent finite set oracle](TOOLCHAIN-ROUTING-01/check.py). | c3 partial across the benchmark. The two exact scalar cases now have route, obligation and source-oracle evidence. Other cases and non-scalar backend routes remain open. |
| c3 · Known source mutants | Reject-all differs at 0, 1 and 2. Dropped upper bound differs at 3 and 4. Each committed claim must fail on the exact replaced implementation while independent roles remain available. | Both ordinary commits failed. The checker reported a source-confirmed value of 0 at input 0 for reject-all and 1 at input 3 for dropped-upper. Both lie in the corresponding independently derived mismatch sets. Each mutant's failed body check coexisted with a verified contract-refinement run. | [Reject-all query](TOOLCHAIN-ROUTING-01/captured/empty_accept.bpl), [dropped-upper query](TOOLCHAIN-ROUTING-01/captured/dropped_upper.bpl) and [raw exact contexts and checked counterexamples](TOOLCHAIN-ROUTING-01/raw-91.json). | Confirmed for these two mutations. The finite mutant tables derive expected values and mismatch sets. Only the two reported distinguishing inputs were directly replayed as source counterexamples. |
| c4 · Partial route remains conditional | Introducing a foreign target provider under an empty behavior contract allows scalar proof successes and records only a native assumption on the exact foreign body. A strong derived proof for that provider would falsify evidence classification. | The plain foreign binding committed as `PARTIALLY_VERIFIED`. Scalar checks were verified and the exact foreign body received `ASSUMED`. A separately compiled host C provider matched the same finite oracle on all seven inputs. That separate finite check was not supplied to the Toolchain as proof. | [Partial Boogie input](TOOLCHAIN-ROUTING-01/captured/foreign_partial.bpl), [partial attempt and implementation identity](TOOLCHAIN-ROUTING-01/raw-37.json) and [C provider](TOOLCHAIN-ROUTING-01/foreign.c). | Met for the gate’s distinction between verified and assumed claims. |
| c4 · Unsupported required evidence cannot borrow prior proofs or assumptions | Attach the same foreign implementation to the exact strong interface for Linux x86-64. Its required proof must refuse even if unchanged portable/sibling proofs remain verified and the same provider was admitted under a plain interface. A generated verified refinement, admitted package or closed workspace on failure falsifies this gate. | The scalar subreport stayed `VERIFIED`. The requested target refinement was `UNSUPPORTED` on the exact foreign implementation, interface and contract. The normal commit gave `VerificationFailed`, produced no version package, and left the workspace open. The equivalent bounded-loop attempt separately failed source authoring and never reached a planner. | [Mixed Boogie input](TOOLCHAIN-ROUTING-01/captured/foreign_unsupported.bpl), [unsupported exact obligation and authoring refusal](TOOLCHAIN-ROUTING-01/raw-37.json), [second run](TOOLCHAIN-ROUTING-01/raw-91.json). The oracle separately matches the provider on the development domain. | c4 met by actual partial and unsupported routes and the failure to admit a required claim without applicable evidence. Native backend migration and generalized foreign-provider verification remain separate. |

## Source and evidence flow

```mermaid
flowchart LR
    P["POB-013 and POB-024: seven exact inputs"] --> O["Independent acceptance-set oracle"]
    P --> S["Ordinary authored scalar source and truth-table contract"]
    S --> B["Generated body and refinement procedures in Boogie"]
    B --> R["Verified references; seeded bodies rejected"]
    O --> N["Compare two native reference tables and C provider table"]
    F["Exact foreign provider with plain interface"] --> A["Partially verified, foreign body assumed"]
    A --> T["Bind same provider to strong public claim on Linux x86-64"]
    T --> U["Unsupported exact refinement blocks commit"]
    R --> U
```

The link from the verified scalar result to the last step denotes
coexistence in the report. It supplies no applicability to the new
target refinement. `body_conformance` connects implementation
behavior to its provided contract. `public_refinement` connects a
selected implementation and its contract to the public contract.
Matching provided and public clauses can verify the latter even when
the actual implementation disagrees with them. This explains why the
two mutants retain a positive refinement alongside counterexamples on
their bodies. Overall admission requires the body result as well.

The host C fixture tests one independently compiled implementation
of the declared foreign prototype on the seven allowed inputs.
Neither the target binding nor the ordinary checker receives a
checked correspondence theorem or receipt proving the linked provider
satisfies the strong contract. A finite C result cannot replace that
required evidence. The portable prior proof concerns a different
implementation identity. The selected Linux target variant concerns the
same C implementation as the plain partial run, but a different
public interface binding and verification context.

The earlier [evidence composition experiment](EVIDENCE-COMPOSITION.md)
tests receipt admission under a supplied dependency plan.
[Scalar backend correspondence](../RT-33/RT-33-SCALAR-BACKEND-CORRESPONDENCE.md)
captures exact generated obligations for other functions.
[The finite benchmark manifest](README.md) gives the reference scopes
and wider planned routes. The current experiment compares selected
benchmark case obligations with the ordinary verifier and its actual
commit path. It preserves [ADR-082’s separation](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
between the LLMLang-owned verification architecture and this legacy
comparison backend.

## Reproduction and result counts

The [runner](TOOLCHAIN-ROUTING-01/check.py) verifies the prepared
server binary digest and checks selected server inputs against build
source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. It compares
the authored and canonical stored bodies after whitespace
normalization, reads published verifier attempt and obligation rows,
and binds the Boogie digest and procedure names to actual generated
input bytes. The capture wrapper delegates to the unchanged prepared
Boogie binary with the original arguments. The finite oracle uses
explicit sets and shares the intended case domain but neither
interprets generated Boogie nor trusts the backend to choose expected
values. This is a bounded source-oracle comparison, not an
independent proof replay of Boogie’s symbolic results.

Run from a checkout with the exact source inputs and prepared
Toolchain server, Boogie, Z3 and .NET paths. The capture directory must
be new.

```sh
probe=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/TOOLCHAIN-ROUTING-01
run=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    --captured "$run/captured-$seed" > "$run/raw-$seed.json" || exit 1
done
python3 -B "$probe/compare.py" "$run/raw-37.json" "$run/raw-91.json"
diff -r "$probe/captured" "$run/captured-37"
diff -r "$probe/captured" "$run/captured-91"
```

Linux 6.18.64, Python 3.12.14, Rust 1.85.1, GCC 14.2.0, binutils
2.44, Boogie 3.5.5.0, Z3 4.13.3 and .NET 8.0.419 supplied the host
and tools. The native reference artifact uses the optimized Linux
x86-64 C shared build. The separate C fixture uses C17 at `-O2`.
Per replay the archive contains five exact captured Boogie inputs, 21
concrete value observations (14 from the native reference artifact and
seven from the C fixture), two source-confirmed mutant witnesses, one
authoring refusal, two rejected mutant commits, one verified and one
partial publication, and one unsupported commit. Both hash seeds
agree on these categorical results and exact captured queries. The
raw files preserve per-run timing-independent scope fields and
separate package and executable identities. There is no timing
measurement or performance chart.

## Review and decision boundary

| Gate | Result within scope |
| --- | --- |
| Q1 · Traceability | Pass. The exact benchmark cases, criteria, experiment and source/tool digests are present. Preregistered amendments describe the attempted loop and same-provider partial control. |
| Q2 · Inspectable method | Pass. Canonical templates, five generated inputs, finite oracle, archived reports and replay command are available. |
| Q3 · Claim classification | Pass. Inhabited domains, emitted proof roles, verifier verdicts, assumed native conformance, finite source checks and required commit decisions are distinct. The finite values share case inputs with verification, not its implementation. |
| Q4 · Falsifiers | Pass for the selected cases and admission controls. Other benchmark domains, differential backend comparison, independent proof checking, generated query completeness outside the observed routes and hosted Mermaid rendering were not measured. |
| Q5 · Decision-safe conclusion | Pass. c4 is supported by the ordinary mandatory gate, c3 remains open across the corpus, and no backend adoption is proposed. Separate reviewer adjudication remains pending. |

The next c3 comparison should add independently specified multi-obligation
benchmark cases for stateful and concurrent profiles, and show which real
routes can emit and discharge those obligations. The exact results here
support the present [review and verification criterion](../../../PLAN.md#review-and-verification-gates)
without turning the hosted Linux x86-64 target profile or the Boogie comparison into a
canonical language semantics.
