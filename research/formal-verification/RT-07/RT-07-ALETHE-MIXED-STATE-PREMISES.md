# RT-07 mixed Boolean and numeric state premises in Alethe evidence

RT07-ALETHE-MIXED-STATE-PREMISES-01 extends the open certificate-source-correspondence criterion c2 with one ordinary, admitted state-construction case. The flat record has three copyable fields and a conjunction over Boolean state and a numerical range. The study asks whether the same source, encoded obligation, polarity and role survive checker admission, portable publication and replay in a fresh catalog. Its [preregistered protocol](ALETHE-MIXED-STATE-PREMISES-01/protocol.json) was committed at b1fae830 before measuring against repository baseline 4c68f734ce46ed8c4e7f8761e33cede5190d83d8 and server source a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1.

## Source and verification boundary

The ordinary operation copies its unsigned 8-bit amount into the record and copies one Boolean input, flag, into both armed and confirmed. A separate spare Boolean input is unused by the reference body. The state contract at operation exit requires that armed equals confirmed and amount is nonnegative. The exact [body fixtures](ALETHE-MIXED-STATE-PREMISES-01/bodies.json) exercise the maintained authoring, preview, publication and verification APIs. Runtime graph and artifact checks cover the caller, record implementation, state contract, obligation, verification context and certificate role.

The SMT-LIB query has one integer declaration, assertion bounds 0 through 255, and two distinct Boolean declarations. Both output Booleans resolve to the same Boolean argument in the reference. The copied-argument identity determines the equality operands, so the Boolean relation enters through the goal term. The lower and upper bounds are source typing premises for the integer declaration. The query asserts the negation of the conjunction. A refutation establishes the invariant within this encoding. The fixed seven-command [Alethe proof](ALETHE-MIXED-STATE-PREMISES-01/candidate.alethe) uses reflexivity, a rule for negated conjunction, and resolution with the lower bound. The upper bound participates in exact query identity but the proof does not use it.

~~~mermaid
flowchart LR
    A["Flat constructor and invariant"] --> B["Operation-exit obligation"]
    B --> C["QF_LIA query with negated invariant"]
    C --> D["cvc5 export and Carcara check"]
    D --> E["Holey export; separate trusted Z3 result"]
    C --> F["Fixed candidate and Carcara check"]
    F --> G["Portable construction certificate"]
    G --> H["Fresh catalog and exact Carcara recheck"]
~~~

The branches share the ordinary source and reconstructed query. The automatic branch records the solver verdict and the exporter/checker result separately. The supplied branch gives the ordinary checker a complete, untrusted candidate at the exact local cache key, then sends the resulting portable package through ordinary verification in a fresh catalog.

## Ordinary results

| Case | Checker or solver evidence | Required gate |
| --- | --- | --- |
| Automatic cvc5 export on reference | Preview and commit each invoked Carcara on the cvc5 proof. Both returned holey and each contained two hole steps. Trusted Z3 discharged the obligation. | Published as verified without a portable construction certificate. |
| Fixed proof supplied with producer unavailable | Preview and commit each ran Carcara on the exact candidate and returned valid. The portable package retained those bytes. | Published as verified with an Alethe construction certificate. |
| Package imported into a fresh catalog with empty proof cache | Ordinary workspace verification selected the package run. Carcara rechecked the exact proof with matching query and role. | Verified with no solver check for the selected construction. The run also issued a separate static compatibility query. |
| Only confirmed copies spare | Counterexample amount 0, flag true, spare false. Only the Boolean conjunct fails. | Required commit returned VerificationFailed. |
| Only amount field and its input use signed 8-bit values | Counterexample amount −1, flag false, spare false. Only the numeric conjunct fails. | Required commit returned VerificationFailed. |
| Unsigned amount initialized with amount + 0u8 | Ordinary state extraction returned UNSUPPORTED for the value-preserving expression. | Required commit returned VerificationFailed. |

The independently checked encoded query digest is 08a0d2bd036b48188833620f3caa8b6d089f157346b35bd68a2ea520b2711eba for the shared reference. The package retains a structure_contract_check for the operation-exit construction and the format alethe/carcara-qf-lia-v1. The [raw evidence](ALETHE-MIXED-STATE-PREMISES-01/evidence.json) preserves all complete scope IDs, canonical fields, input assertions, evidence bytes, checker invocations and separate solver observations. No deliberately changed proof bytes entered a normal publication or workspace gate.

## Independent checks and premise controls

The [independent audit](ALETHE-MIXED-STATE-PREMISES-01/audit.py) checks the source-to-query links separately from the ordinary runner. It evaluates each numerical domain and all four Boolean input combinations exhaustively. It found 0 invariant violations out of 1,024 reference assignments, 512 out of 1,024 with the changed Boolean copy, and 512 out of 1,024 with the signed amount. These denominators count source inputs including the unused spare Boolean in the reference. The [Lean model](ALETHE-MIXED-STATE-PREMISES-01/Relation.lean) separately kernel-checks the mixed implication and both concrete witnesses without axioms. It models the two premises directly.

| Local detached checker input | Carcara outcome | Meaning |
| --- | --- | --- |
| Exact query and fixed certificate | Valid | Independent replay of the ordinary certificate. |
| Only the upper bound omitted | Valid | The bound is unused by this proof. The altered query has a distinct identity outside this package result. |
| Only the lower bound omitted | Invalid | Carcara cannot match the premise. Amount −1 with equal Booleans satisfies the remaining assertions and falsifies the invariant. |
| Only one equality operand changed to the spare Boolean | Invalid | Carcara cannot match the negated goal. Amount 0 with distinct Booleans satisfies the changed query. |
| Only the goal omitted | Invalid | Carcara cannot match the assumed negated goal. |
| Only the goal polarity reversed | Invalid | Carcara cannot match the assumed negated goal. |
| Final inference removed | Invalid | The certificate does not derive the empty clause. |
| Final delimiter malformed | Invalid | The parser rejects the certificate. |

The [audit receipt](ALETHE-MIXED-STATE-PREMISES-01/audit.json) retains the exact detached inputs, checker status and concrete independent satisfying assignments. These local checks test the logical and syntactic proof boundary. The positive upper-bound control illustrates why checker validity for a second query does not identify the query or evidence role published by LLMLang.

## Reproduction and remaining evidence

Run on baseline 4c68f734ce46ed8c4e7f8761e33cede5190d83d8 with a release server built from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1, Z3 4.13.3, cvc5 1.4.2, Carcara 1.2.0 and Lean 4.36.0. Export the local executable paths in LLMLANG_SERVER, Z3, CVC5, CARCARA and LEAN and run from the root of the baseline checkout. The runner checks the stored source contents and executable fingerprints. Lean identifies its kernel build in the receipt. Each seed uses fresh temporary catalogs. Both evidence and independent audit were byte-identical for Python hash seeds 37 and 91.

~~~sh
study=/path/to/ALETHE-MIXED-STATE-PREMISES-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" "$CVC5" "$CARCARA" "$LEAN" > "$out/$seed.json"
    cmp "$out/$seed.json" "$study/evidence.json"
    PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$CARCARA" | cmp - "$study/audit.json"
done
~~~

For this selected construction, automatic solver success did not yield a portable certificate. A complete Alethe proof supplied locally was checked, stored, and rechecked on the ordinary package path. The result extends [numeric construction premises](RT-07-ALETHE-CONSTRUCTION-PREMISES.md) and complements [nested construction evidence](RT-07-NESTED-CONSTRUCTION-CERTIFICATES.md). The accepted [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) govern the evidence distinctions. Trusted components in this run include the ordinary source resolver, state extraction and SMT encoding, package scope and admission code, proof parser and Carcara checker. The separate Lean and finite checks cover the arithmetic and Boolean relation and witnesses, with no proof of source encoding or checker implementation. Z3 remains part of the trusted automatic verdict and the separate static compatibility path.

[c2](../../research-management/registry/stage-2.json) remains open for general source-to-checker correspondence, including staged writes, observations, and other source shapes outside this flat copy profile. An exact staged-write mixed Bool/range case with retained before/after field identity and a cold package receipt would test a remaining production boundary. The run adds no production scope or trust rules.
