# RT-33 — Result conformance, refinement and preservation in a returned record

**Registry study ID:** `vcg-04-modular-generation`, c3 and c4

**Research item:** RT-33 / PLAN §2.7 / `VCG-RETURNED-FIELD-01`

**Status:** Completed for one ordinary closed record constructor. The broader criteria remain open.

**Baseline:** `43719a62c5b5cff242d2fcdf4b929611cf0b4f87`. The full commit and build-source bindings appear in [the protocol](VCG-RETURNED-FIELD-01/protocol.json) and receipt.

**Evidence type:** Ordinary Toolchain, exact solver inputs and recorded C aggregate results.

**Decision status:** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Problem and hypotheses

An operation can compute an advanced output correctly while losing a separate input that its returned record should preserve. This experiment asks whether the ordinary generator and publication gate keep that preservation requirement visible in both the provided-body and public-refinement roles. It also isolates an incomplete predicate and a separate public declaration that expresses the original mapping in a different field order. An accepted result with the wrong preserved byte, a missing field silently ignored, or source and query field roles that disagree would falsify the tested boundary.

The fixture accepts independent `U8` values `value` and `stamp`. It returns a record whose `advanced` field is the first value widened to `U16` and incremented, and whose `preserved` field is the other input. The exact source is a closed record literal. The preservation relation concerns a returned field. There is no mutable receiver, store through an alias or claim about arbitrary memory frames. The mutation returns the same `advanced` value and replaces `preserved` with the constant 7.

## Prior art and alternatives

The [ordinary record result implementation](../../../draft/src/server/record_result.rs) models scalar expressions in closed unsigned returned records. The [decimal fixture](../../../draft/build/server/tests/decimal_target.py) already demonstrates that an incorrect returned digit or an out-of-range narrowing can fail its provided relation. The [projected call study](RT-33-VCG-PROJECTED-CALL.md) separately proves preservation of a sibling field outside an ordered mutable call footprint. The [two-call study](RT-33-VCG-TWO-CALL-SITES.md) isolates public refinement changes for pure scalar callers. This study connects a narrowly defined returned-field preservation relation to exact stored roles, SMT payloads, a complete native input product and the distinct-public admission boundary.

The two equal semantic field maps can be compared independently of the Toolchain by their field-to-expression relation. In the current result route the provided hash is also required to equal the checked Contract hash. As a result the same typed constructor can support a body conformance check while a separate public declaration remains unsupported. The fixture does not generalize that observation to all refinement backends or all contract canonicalization rules.

## Method and assumptions

The runner uses ordinary authoring and verifies the read-back canonical record pin, structure identity, typed signature, exact binding, and each contract rule. The stored source expands the record name to its exact structure pin. The forwarding logger from the [sequence rebind experiment](RT-33-SEQUENCE-PIN-REUSE.md) captures queries issued by the ordinary solver route before forwarding them unmodified to Z3. The verifier's stored body and refinement attempts each identify their own exact obligation and verification context. The audit reconstructs the obligation hash from its fields and checks the reported statuses and bound subject. Replaying the detached exact SMT command is separate from claiming independently certified solver soundness.

```mermaid
flowchart LR
    A["Typed constructor and exact result structure"] --> B["Provided record result: advanced and preserved"]
    A --> P["Public record result"]
    B --> G["Ordinary body conformance role"]
    P --> R["Ordinary public refinement role"]
    G --> W["Actual direct solver query and saved context"]
    R --> W
    W --> V["Required publication decision"]
    V --> C["Accepted O3 C aggregate result"]
    O["Independent finite input and output oracle"] --> C
    O --> Q["Ground exact captured violation formulas"]
```

The audit grounds each captured role formula on a 16-pair boundary grid with values 0, 1, 254 and 255 and stamps 0, 7, 8 and 255. The value relation predicts the advanced result naturally lies between 1 and 256. It compares concrete expected fields against real SAT or UNSAT outcomes for the encoded violation. A separate freshly linked C observer calls the positive artifact under its generated header on all 65,536 input pairs. The observer emits explicit little-endian value bytes plus one preserved byte, without inspecting unspecified padding. A complete ordered raw record is retained.

**Fixture:** [Canonical body JSON](VCG-RETURNED-FIELD-01/bodies.json), [ordinary runner](VCG-RETURNED-FIELD-01/check.py), [C observer](VCG-RETURNED-FIELD-01/observe.c) and [independent audit](VCG-RETURNED-FIELD-01/audit.py).

**Tool versions:** CPython 3.12.14, Linux x86-64, GCC 14.2.0, Rust 1.85.1, and direct Z3 4.13.3. The existing Boogie configuration is pinned as part of the server environment. The recorded constructor queries use the direct state solver.

**Expected output:** Exit zero with four disposition cases, exact direct query captures, one O3 ELF and the complete positive C output stream per seed.

## Completion criteria and observations

| Scoped check | Falsifier | Observed result and evidence | Remaining work |
| --- | --- | --- | --- |
| c3 · Exact body conformance and public refinement | Missing role, switched field, nonmatching required formula or wrong native output. | The positive fixture produces two separate stored `VERIFIED` obligations and actual direct UNSAT for both roles. Their submitted wire is identical. Ordinary publication succeeds. The generated C aggregate has size 4, alignment 2 and field offsets 0 and 2. The 196,608 recorded field bytes match the independent arithmetic and preservation oracle across all 65,536 calls. | Plain and returned-frame behavior in this fixture is bounded to the normal target. No general source-to-VCG or mutable frame theorem follows. |
| c4 · Wrong returned field and incomplete predicate | A correct advanced result conceals failure of preservation, or the result claim can omit the preservation clause while claiming this same checked profile. | With request inputs `(0, 0)`, the ordinary solver reports expected fields `(1, 0)` and actual fields `(1, 7)`. Both stored roles reject and required publication fails. The omitted-field candidate receives `ValidationFailed` in verification and commit, with no complete claim emitted. | General missing obligation admission checks, rank changes and projected receiver frame checks remain separately scoped. |
| c4 · Equivalent but distinct public declaration | Changed public identity is confused with exact identity, or unsupported public evidence is treated as a pass. | Reordering the public field assignments changes the contract and both saved role contexts, despite the same implementation, provided mapping and body SMT input. The body role remains `VERIFIED`, while public refinement is `UNSUPPORTED`. Required publication refuses. Independent grounded checks agree with the original exact meaning. | Distinct valid public refinement must have its own supported production proof route before admission. |

The independent boundary replay gives 16 UNSAT and zero SAT for the reference wire and the same wire in the distinct-public case. It gives 12 SAT and four UNSAT for the changed-preservation wire. On the full declared domain there are 256 × 255 incorrect field pairs for the changed body by arithmetic, with literal 7 agreeing only when the preserved input is 7. The changed body is exercised by the actual proof route and grounded replay. Only the positive package produces and runs a native artifact. The quantitative observations are categorical or a complete finite product. The dispositions table and raw data convey the results without a timing plot.

## Limitations and decision boundary

The source is one single unsigned aggregate literal, the solver constraints are checked for two fields and a simple cast plus increment, and the native artifact uses one hosted C ABI. The build response records `unchecked` independently of the preceding verified publication. Solver results and finite checks provide separate evidence. No independently certified proof is issued in this route. Neither changed write paths nor loop or recursion ranks were tested here.

The public reorder retains the mathematical relation. The ordinary exact-match proof route still has a different public subject and does not admit it. Preserve distinct role and verification-context identities in any proposed generalization and provide an explicit checked refinement derivation before accepting the differently identified public obligation.

## Reproduction and traceability

```sh
study=research/formal-verification/RT-33/VCG-RETURNED-FIELD-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" "$BOOGIE" "$RUSTC" "$out/wire-$seed" > "$out/observed-$seed.json" || exit 1
  cmp "$study/evidence-$seed.json" "$out/observed-$seed.json" || exit 1
  python3 -B "$study/audit.py" "$out/observed-$seed.json" "$out/wire-$seed" "$Z3" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
```

The [first ordinary receipt](VCG-RETURNED-FIELD-01/evidence-37.json), [second seed](VCG-RETURNED-FIELD-01/evidence-91.json), [query and compressed native data](VCG-RETURNED-FIELD-01/raw/) and [audit ledger](VCG-RETURNED-FIELD-01/audit.json) expose the raw outcomes and verification identities. Hosted Mermaid rendering remains untested. The record adds bounded evidence to the [stage 2 modular generator study](../../research-management/registry/stage-2.json) and [PLAN VCG-04](../../../PLAN.md#27-native-verification-ir-and-certified-vcg). It changes no architecture decision or verifier gate.
