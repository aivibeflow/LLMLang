# POB-025 direct typed records and maintained copy-address proof

**Registry study ID:** `contract-corpus-routing`, criterion c3.

**Experiment:** `POB025-COPY-ADDRESS-01`

**Baseline:** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3`

**Evidence type:** Ordinary typed authoring and required publication, exact generated solver requests and independent finite replay.

**Status:** Completed for the selected ordinary routes and finite comparisons. Both original direct obligations remain open.

**Decision status:** No decision requested.

## Problem and hypotheses

[POB-025](cases/POB-025.json) asks whether a computed subscript lies inside its admitted array (O1), and whether a typed direct lookup returns the element at the requested subscript (O2). A valid address and the correct loaded byte can coexist with a wrong address when the slice contains repeated byte values. The ordinary `copies_sequence` verifier has a distinct hypothesis about the source index and stored element. This experiment checks whether its proof can detect that discrepancy and whether the ordinary direct record-result route can admit the exact guarded indexed-read claim.

The [preregistered protocol](POB025-COPY-ADDRESS-01/protocol.json) requires an ordinary required-commit comparison with actual emitted requests, plus a complete finite comparison over typed content. A wrong physical access would invalidate the own-body safety control. A failure to distinguish an equal-byte wrong address would invalidate the address-provenance claim.

## Prior art and sources

The [original guarded-index comparison](POB025-GUARDED-INDEX.md) ties native observations to the input guard but leaves direct typed proof unsupported. The [typed witness follow-up](POB-025-TYPED-INDEX-WITNESSES.md) preserves out-of-assumption rows, distinguishes selected slots from values and measures a separate first-match scan. The [remaining-obligation audit](C3-RESIDUAL-REVIEW.md) keeps both direct O1 and O2 at projection-only scope. This experiment uses [maintained vector-copy verification](../../../draft/src/server/sequence_proof.rs) and a distinct ordinary [record-result dispatcher](../../../draft/src/server/record_result.rs). The [existing typed copy test](../../../draft/build/server/tests/to_vec_target.py) compares `*element` with repeated `value[0]`. The new discriminator decomposes its actual proof into range, address and byte conditions on equal-content inputs.

## Formal model and assumptions

```mermaid
flowchart LR
    A[Admitted signed request and ByteSlice] --> B[Guarded direct slot and byte record]
    B --> C[Ordinary typed direct proof route]
    C --> D[Unsupported body and public refinement]
    E[Typed CopySequence to Vector] --> F[Ordinary body and public copy checks]
    F --> G[Element projection and source-index trace]
    G --> H[Ground exact wire on finite byte carriers]
    H --> I[Range, address and value checks tested separately]
    A --> J[Detached arithmetic guard control without any load]
```

The direct candidates retain a signed I64 request and actual ByteSlice. Their result has two U8 fields, `slot` and `byte`. Both first guard the admitted request and check the computed index separately before a subscript. The source preserves a safe fallback even for the shifted candidate. The ordinary required rule says `record_result(slot = i, byte = bytes[i])` under the original length and request admission conditions. The no-slice dispatch control uses the same record with a known supported literal constructor. The exact [authored source and variants](POB025-COPY-ADDRESS-01/bodies.json) live in canonical JSON templates.

The typed copy candidates iterate `CopySequence<T>` and write to an owned `Vector<T>`. The valid reference copies `*element` at each iteration. The wrong-address candidate copies `value[0]` inside the nonempty iteration. This address exists whenever a copy step is reached. The guarded-spelling control protects the first-slot read with an explicit positive-length test, but adds a branch outside the ordinary matcher. The copy reference depends on the explicit `builtin__trap` contract that describes abortion on the allocation failure path. The detached grounding focuses on a reached successful-copy step.

For an admitted request, the [audit](POB025-COPY-ADDRESS-01/audit.py) grounds `count = len`, `processed = probe = i` and each input position to a distinct opaque representative of byte 0, 128 or 255. The exact joint violation query is replayed. Separate reconstructed queries preserve the emitted definitions and premises but replace the joint conclusion with one selected-address bound, address mismatch or value mismatch. The independent oracle calculates the referenced address and actual byte from the original list. The finite domain contains 40 arrays and 200 signed requests. Exactly 102 are admitted and 98 remain outside the assumption.

## Results

| Exact ordinary subject | Ordinary evidence and required publication |
| --- | --- |
| Direct guarded reference and guarded shifted record | Both body conformance and public refinement are `UNSUPPORTED`. Neither emits a solver assertion and both required commits return `VerificationFailed`. |
| No-slice record dispatch control | Both record-result roles `VERIFIED`, one exact solver input and ordinary publication. |
| `copies_sequence` reference | Both sequence rows `VERIFIED` by the existing Z3 route. Overall `PARTIALLY_VERIFIED`. Both publication roles are `PROVED_UNDER_ASSUMPTION` with the exact abort-on-allocation-failure primitive pinned. |
| `copies_sequence` repeated first address | Both sequence checks `UNKNOWN` with a countermodel reason. Ordinary publication refused. |
| `copies_sequence` nested guarded spelling | Both roles `UNSUPPORTED`; zero solver inputs and ordinary publication refused. |

Two exact copy requests differ in the selected `source_index` used for the stored element and in the `after_trace` index written for that iteration. The ordinary solver path does not itself return a model. The detached queries below explain the actual refusal using the captured formulas.

| Reached check | Reference SAT / 102 | Repeated first address SAT / 102 |
| --- | ---: | ---: |
| Full ordinary violation condition | 0 | 63 |
| Selected address outside `[0, count)` | 0 | 0 |
| Selected address differs from request | 0 | 63 |
| Observed byte differs from requested byte | 0 | 42 |

The other 21 wrong-address steps load an equal byte. At `[128,128]` and request 1, the original wrong-address query is SAT. Z3 gives `after_trace(1) = 0` and the same opaque representative for the observed `after(1)` and expected `model(1,1)`. This witness checks address provenance even though comparing output bytes would miss it. [Raw case ledger](POB025-COPY-ADDRESS-01/grounded.json)

### Negative guard and unsupported cases

In the separate arithmetic-only diagnostic, removing the shifted candidate's second bound permits `i + 1 = n` on 39 admitted content/request pairs. Requiring the actual pre-access guard gives zero invalid admitted accesses. This contrast answers O1's bound question for the model without creating or executing an invalid subscript. It cannot establish the original source's ordinary typed verification. The copy report concerns how a reachable iteration selects an element, which is distinct from arbitrary caller-provided indexing and returned record fields.

## Reproduction and limitations

**Fixture:** [Protocol and known source pins](POB025-COPY-ADDRESS-01/protocol.json), [canonical typed inputs](POB025-COPY-ADDRESS-01/bodies.json) and [exact first](POB025-COPY-ADDRESS-01/evidence-37.json) and [second](POB025-COPY-ADDRESS-01/evidence-91.json) receipts.

**Tool versions:** CPython 3.12.14, prepared LLMLang server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and Z3 4.13.3 on Linux x86-64. Use the existing Boogie and solver runtime environment. The two captures preserve separate tool and source identities. Only the temporary stream wrapper's executable path and its own digest are projected out of the comparison.

**Expected output:** Both captures agree on the six ordinary subjects. The audit checks exactly 102 admitted steps for each component and subject, identifies 21 equal-byte wrong-address models, and treats 98 outside requests separately.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-COPY-ADDRESS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$Z3" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json" "$Z3" "$out/grounded.json"
cmp "$study/grounded.json" "$out/grounded.json"
```

The ordinary copy proof trusts its sequence encoder, supplied primitive premise and Z3. The independent replay qualifies exact emitted conditions without proving universal compiler correspondence. It covers the declared finite reachable steps rather than every state in the full induction. The categorical table conveys all four checks without latency data. The Mermaid flow was checked against the recorded routes. Hosted rendering and independent human review remain pending.

## Draft impact and decision boundary

The existing typed copy verifier distinguishes addresses independently of bytes. The record-returning direct indexed candidates still have no admitted proof role, so neither original POB‑025 obligation is closed and the residual audit counts remain unchanged. The smallest missing step is a maintained direct typed read rule that binds the caller's signed requested index, the checked generated address and the returned byte in the same ordinary obligation. Existing verification and publication policy remain unchanged.
