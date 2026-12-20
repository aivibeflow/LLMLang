# RT-33 versioned scalar VIR and exact subject admission

[VCG-02](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) asks for a versioned typed Verification IR (VIR) derived from the resolved SPG. The [restricted SPG replay](RT-33-NATIVE-VIR-SPG.md) extracts canonical body, signature and proof identities from the actual local Toolchain, while the [checked Lean decoder](RT-33-NATIVE-VIR-LEAN-DECODER.md) relates decoded structures to the local operational model. This follow-up freezes an admission contract for the initial single-I64 scalar profile and checks that a candidate envelope cannot substitute a different source, binding or semantic profile. It repeats the production capture before applying that contract.

## Representation and admission

| Field | Role |
| --- | --- |
| `version` | Identifies the `research-vir/1` syntax and semantics. |
| Language edition, numeric profile and target | Select the admitted scalar language and checked I64 interpretation for the exact Linux x86-64 SysV target. |
| Canonical signature, source bytes, source digest and row-content identity | Identify the exact stored function and the bytes decoded to form the typed candidate. |
| Implementation, interface and provided-contract identities, Contract IR digest, public input interval and result clause | Bind the modeled body and admitted call scope to the exact declarations reported by the normal Toolchain. |
| Program projection and candidate digest | Commit to the typed branch and operation tree with exact source offsets. The digest is computed from canonical JSON. |

```mermaid
flowchart LR
  Toolchain["Fresh Toolchain readback and proof identities"] --> Authority["Pinned stored subject"]
  Candidate["Candidate versioned envelope"] --> Gate["Check version, profile and exact source authority"]
  Authority --> Gate
  Gate --> Decode["Decode the original complete canonical body"]
  Decode --> Projection["Compare typed tree and half-open source offsets"]
  Projection --> Result["Require the issued candidate identity"]
  Gate -.-> Refusal["Return refusal before generating path conditions"]
  Decode -.-> Refusal
  Projection -.-> Refusal
```

The runner first republishes the prior subjects through the local Toolchain and checks exact source, signature and provided/public identities. It compares the full stored envelopes and native observations with the archived receipts. The candidate boundary then independently requires the correct profile and authority binding. Its program data must equal the tree rederived from the complete stored body, including source offsets. JSON duplicate keys and malformed envelopes fail before this comparison. The checker separately requires the issued candidate digest. A fresh digest on an altered payload does not supply the earlier subject authority.

The [existing relational Query IR](../RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md) represents typed solver-independent Int and Bool expressions, shared declarations and predicates for paired executions. The scalar VIR represents one checked source execution, including a tagged error from intermediate I64 arithmetic. The same symbolic addition yields a normal return or an overflow depending on the input and width. The [checked scalar path model](RT-33-NATIVE-VCG-PATHS.md) and [paired direct SMT replay](RT-33-NATIVE-VCG-SYMBOLIC-SMT.md) retain the guard and range distinction before a relational query is formed. This keeps source subject identity and outcome selection upstream of any individual solver's canonical expression representation.

## Outcomes

Three stored bodies reproduce their exact typed envelopes and all 56 native observations across O0 and O3. Division by three remains a verified legacy body and yields no VIR in the selected profile. It is a control for explicit unsupported syntax. The independent [Lean fixture receipt](NATIVE-VIR-LEAN-DECODER-01/evidence.json) names the same source and signature fields and supports the admitted constructor semantics.

The 19 refusal controls cover alternative version and profile data, changed target and edition, stale implementation/interface/contract identities, altered public domain, mismatched source digest, changed branch projection and incorrect source offsets, missing and duplicate fields, malformed data and stale candidate digest. Attempts that recompute a digest over a changed body or scope are refused at the exact authority or typed projection check. The forced attempt to supply an admitted program for the division body refuses before any obligation is generated. The [receipt](VIR-SUBJECT-BINDING-01/evidence.json) binds every submitted input and expected refusal.

This completes the initial VCG-02 comparison profile. The profile is research-only and deliberately narrow. General typed SPG extraction, resolved calls, effects, fixed-width types beyond the specified scalar model, full contract-to-obligation lowering and the production verifier's admission policy remain open. The candidate envelope does not adopt a new persistent identity or change the required verifier.

## Reproduction

Use CPython 3.12.14 and the [pinned Toolchain environment](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](VIR-SUBJECT-BINDING-01/check.py) checks the inherited sources and receipts at LLMLang commit `beaa70a72a7b8875b91b0564d5f8104fea2878c0` and enforces the archived server executable identity. Both hash seeds reproduce the same result. The pipeline diagram was checked against the replay and gate. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/VIR-SUBJECT-BINDING-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" > "$out/vir-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/vir-$seed.json" || exit 1
done
```
