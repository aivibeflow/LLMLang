# CF-007 native replay of fee, reservation, risk and rollback

- **Research item** CF-007 / PLAN stage 2
- **Registry study ID** `fragment-composition`
- **Criterion** `c2` · `CF-007-NATIVE-COMPOSITION-01`
- **Status** Completed for the preregistered synthetic finance cohort
- **Outcome** Supported for the ordinarily lowered candidate under the staged risk premise
- **Decision status** No decision requested
- **Baseline** LLMLang `ab2087a6f6c99d8c67ec77f472aad56d7433a023`, prepared Toolchain source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type** Native execution with a finite independent oracle
- **Updated** 2026-12-19
- **Normative boundary** Bounded synthetic research with no business-policy decision

## Problem and hypotheses

The [CF-007 requirements](cases/CF-007-compositional-bank-transfer.md) specify a transfer that calculates a fee, reserves principal and fee, checks risk and either settles or restores the original financial state. The [composition qualification](COMPOSITION-QUALIFICATION.md) supplies a Lean model and a finite Python oracle. This replay asks whether ordinary native LLMLang functions preserve that oracle, including exact rollback and call ordering. The archive covers two composition cohorts. Its other cohort is CF-008, which addresses pipe prefixes and partial I/O.

The [protocol](CF-007-NATIVE-COMPOSITION-01/protocol.json) fixes the original matrix and the expected falsifiers. Any wrong balance, omitted risk call or incorrect reservation or restoration defeats the candidate. Three deliberately changed bodies should reproduce the archived mismatches. An equivalent fee formula should preserve all observed calls and balances.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| inputs · Reproduce the archived finance cohort. | Any source or archived cohort mismatch falsifies the replay. | All 432 exact inputs are reconstructed, plus the published denial witness and a matched approval. | [Runner](CF-007-NATIVE-COMPOSITION-01/run.py) checks the source, model and archived observations against pinned Git bytes and reruns the historical generator. | Larger amount and state domains require separate bounded or formal evidence. |
| trace-and-frame · Observe the exact lowered result and financial call boundaries. | Any incorrect disposition, returned field, intermediate state or ordered call falsifies the case. | The reference native function matches the oracle across all 432 inputs covering 144 insufficient-funds refusals, 144 risk denials and 144 approvals. | [Raw observations](CF-007-NATIVE-COMPOSITION-01/raw-observations.jsonl.gz) carry actual C ledger records and native results. Python derives expected call arguments and states independently of packed LLMLang arithmetic. | Machine-checked packed-ABI correspondence, compiled equivalence and production risk semantics remain outside the experiment. |
| controls · Replay three historical defects and an equivalent fee formula. | Incorrect historical mismatch totals, a skipped risk call passing as exact, or the equivalent formula failing would falsify discrimination. | The historical exact mismatch totals are 144, 288 and 160. The richer boundary trace detects 80 additional floor-fee cases. The equivalent formula matches all observations. | [Receipt and witnesses](CF-007-NATIVE-COMPOSITION-01/evidence.json) preserve exact source identities and both comparisons. | Other implementations, failure modes and replayed operational risk providers require their own evidence. |

## Prior art and alternatives

The [Lean composition laws](COMPOSITION-QUALIFICATION.md#cf-007-finance-model) cover abstract settlement and rollback. The archived Python model compares successive variants under mathematical integers. A native C rewrite would avoid exercising the LLMLang source, ordinary authoring route or lowerer. This study keeps financial calculations and orchestration in authored LLMLang functions. Only the staged Boolean decision and observation ledger are foreign. A representation with independent named machine fields would permit a further structure-layout test. This bounded study packs four values to isolate the financial control and trace behavior.

## Formal model and assumptions

Write the initial state as `(sender, receiver, reserve, bank)`. Each balance occupies fourteen bits of one immutable value, ordered from least to most significant. The declared fixture inputs and every intermediate balance must fit that representation. The ordinary call ABI uses signed 64-bit values. The return carries an independent success bit and the four balances. The archive's unbounded-integer contract remains the reference for these bounded cases.

```mermaid
flowchart LR
  I["Synthetic amount and four balances"] --> F["LLMLang fee"]
  F --> R["LLMLang reserve principal and fee"]
  R -->|Insufficient| A["Return exact input state"]
  R -->|Reserved| C["C risk decision on immutable reserved state"]
  C -->|Deny| B["LLMLang refund full reservation"]
  C -->|Approve| S["LLMLang credit receiver and bank"]
  F --> O["Foreign call ledger"]
  R --> O
  C --> O
  B --> O
  S --> O
  A --> Q["Check disposition, balances and ordered trace"]
  O --> Q
```

The [callee contracts](cases/CF-007-compositional-bank-transfer.md#31-callee-contracts-language-neutral) specify exact fee, successful reserve, financial frame and updates. The foreign risk provider receives the actual packed reserved state and amount, records the supplied value on both sides of the call, and returns the preassigned Boolean for that synthetic invocation. This supplies the read-only financial premise required by the fixture, with observation storage outside its financial model. It does not express or validate a real risk predicate.

The verification response records `ASSUMPTIONS_RECORDED` and four explicit C imports. The native build reports `unchecked`. The executable package uses an empty-rule public contract for its bounded wrapper. The independent oracle, the assumptions and the reference source contracts provide the study's behavioral comparison. No unconditional native proof is inferred from the Toolchain reports.

## Experiments and method

- **Fixture:** [LLMLang bodies](CF-007-NATIVE-COMPOSITION-01/bodies.json), [C risk and observation archive](CF-007-NATIVE-COMPOSITION-01/observer.c), and the exact [archived qualification](COMPOSITION-QUALIFICATION-01/evidence.json).
- **Tool versions:** CPython 3.12.14, GCC 14.2.0, Rust 1.85.1 and the archived LLMLang server on Linux x86-64. Its existing verification path uses Boogie 3.5.5 and Z3 4.13.3. Exact hashes appear in the receipt.
- **Expected output:** Exit 0 with 2,170 native rows, including 432 archived inputs and two matched canonical cases for each of the five bodies.

The runner pins the historical qualification and reproduces its exact archive input sequence. It authors and publishes the synthetic package through normal MCP tools and builds a native C shared library from the same snapshot. It calls the declared exports and reads the C-side ledger. The financial functions for fee, reserve, refund and settlement are ordinary LLMLang bodies. The historical oracle independently derives final fields from mathematical amounts. The extended observation derives expected argument values, before/after states and total conservation at each financial call.

The historical projection compares disposition, final balances and call names. The detailed comparison also checks the actual fee, reserve and refund quantities, risk decision, and before/after state values. Both projections are retained so a new discriminator cannot silently change the historical denominator.

Set `LLMLANG_SOURCE_CHECKOUT` and `LLMLANG_SERVER_RESEARCH` to the pinned sources and archived server. Set `BOOGIE`, `Z3` and `DOTNET_ROOT` to the existing pinned legacy verifier dependencies and put the matching Rust and C tools on `PATH`.

```sh
study=research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/CF-007-NATIVE-COMPOSITION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" \
    "$LLMLANG_SOURCE_CHECKOUT" "$LLMLANG_SERVER_RESEARCH" "$out" \
    --raw "$out/raw-$seed.jsonl" > "$out/raw-$seed.json"
done
gzip -dc "$study/raw-observations.jsonl.gz" > "$out/archived.jsonl"
cmp "$out/archived.jsonl" "$out/raw-37.jsonl"
cmp "$out/raw-37.jsonl" "$out/raw-91.jsonl"
python3 -B "$study/compare.py" "$out/raw-37.json" "$out/raw-91.json" > "$out/evidence.json"
jq -S 'del(.raw_run_variants)' "$out/evidence.json" > "$out/new-stable.json"
jq -S 'del(.raw_run_variants)' "$study/evidence.json" > "$out/archived-stable.json"
cmp "$out/new-stable.json" "$out/archived-stable.json"
```

## Results and evidence classification

Each row uses the same 432 archived inputs. Counts are finite native/reference observations, not performance or production incident measurements.

| Lowered body | Historical exact mismatches | Detailed trace mismatches | Wrong total | Wrong restored reserve |
| --- | ---: | ---: | ---: | ---: |
| Reference | 0 | 0 | 0 | 0 |
| Refund principal only | 144 | 144 | 0 | 144 |
| Skip risk | 288 | 288 | 0 | 0 |
| Round fee down | 160 | 240 | 0 | 0 |
| Equivalent ceiling formula | 0 | 0 | 0 | 0 |

The native principal-only mutant reproduces the published denial. Starting from `(10000, 2000, 7, 0)` with principal 3,000 and fee 30, the reference restores the entire input. The mutant returns `(9970, 2000, 37, 0)`. The money total remains 12,007 in both cases. The skipped-risk mutant also reaches the same final balances as the reference on approved cases, despite the missing risk event.

The floor-fee control provides an additional trace distinction. In 80 archived cases the returned balances, disposition and call names agree, while the actual fee and reservation quantities differ. One witness starts from `(2, 0, 0, 0)` with principal 1 and a denial. The correct amount reserved and restored is 2 and the floor-fee variant uses 1. Both return the same state. This is an observed difference in call arguments under the detailed reference. [Machine-readable witness](CF-007-NATIVE-COMPOSITION-01/evidence.json)

### Negative results, rejected options and UNKNOWN

The three historical negative controls are ordinary lowered functions. The equivalent ceiling calculation `(amount - 1) / 100 + 1`, capped at 50, preserves all checked inputs and detailed traces. Every variant preserves money totals across the tested states, so conservation alone would fail to distinguish all three defects. The replay does not inject crashes, nondeterministic provider failures, or concurrent ledger changes.

## Limitations and threats to validity

The execution is bounded to small synthetic inputs and one Linux x86-64 build route. All balances are carried by one immutably passed scalar value. The C observer adds diagnostic effects outside the financial-state model. Its risk decision is the supplied Boolean. The fixture checks conditional correspondence on each finite input. General arithmetic over unbounded mathematical integers, proof-to-code correspondence, durable rollback, production risk behavior and concurrent reservations remain open.

## Decision boundary and traceability

The ordinary lowering follows the CF-007 reference on the archived cohort and demonstrates where observing exact call arguments refines the historical summary. This evidence complements the pipe part of the [fragment-composition registry entry](../../research-management/registry/stage-2.json). The native run keeps the assumed foreign boundary and complete verification obligations distinct, consistent with the [native verification architecture](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [proof-checking design](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Reproduction and quality-gate review

The [seed 37](CF-007-NATIVE-COMPOSITION-01/raw-37.json) and [seed 91](CF-007-NATIVE-COMPOSITION-01/raw-91.json) runs produce byte-identical trace rows. All source, contract, C archive and stable observation identities agree, and exact publication/build identities remain attached to each run in the receipt. Q1 pass for archived source and case provenance. Q2 pass for the inspectable native method and raw traces. Q3 pass for distinguishing scoped native evidence, modeled contracts and open foreign assumptions. Q4 pass for the original three defects, canonical witnesses and equivalent calculation. Q5 pass for keeping proof and deployment decisions outside the experiment. Hosted diagram rendering and independent reviewer sign-off remain pending.
