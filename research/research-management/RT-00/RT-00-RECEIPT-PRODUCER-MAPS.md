# RT-00 extended archived producer map audit

The [first producer-path audit](RT-00-RECEIPT-PRODUCER-PATHS.md) established source roles for 61 of 189 content-only fields in the original [all-file-type audit](RT-00-RECEIPT-ALL-FILE-TYPES.md). This follow-up checks a disjoint cohort from the 128 remaining fields. The aim is to identify which path each producer selected before comparing bytes. This matters when a label omits a directory, refers to an imported fixture or gives a role such as `runner`. The results contribute to [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).

## Static reconstruction

Use the same archived tree `6361ff9c47719d6feb24b5839236895a4e2dd55b` and identify each field by receipt path, field name and label. Extend the existing bounded interpreter for literal digest dictionaries, dictionary expansion, list comprehensions and a fixed conditional label. For each selected producer expression, read its path construction and local hashing helper from pinned Git blobs. Two integer-runner imports use an explicit adjacent Rust module selected by the preceding path insertion. The checker verifies those statements and follows only the imported `FIXTURE` value. No historical producer code executes. For the route resource study the selected field is the manifest comprehension. An inner result with the same field name hashes a different generated object.

```mermaid
flowchart LR
  Prev[128 previously open digest fields] --> Select[Select 49 complete producer maps]
  Tree[Exact Git tree] --> Decode[Read path and label expressions]
  Select --> Decode
  Decode --> Check[Check complete labels and archived file digests]
  Check --> Found[86 roles now resolved]
  Prev --> Open[42 explicitly retained fields]
```

The count of resolved roles refers to previously open fields. Complete-map comparison also rechecks already named inputs and prevents a path match on one field from masking a missing dependency elsewhere in its map. Copying equal-content paths from the first audit would verify only their bytes. Running full historic experiments could additionally verify execution but may require external runtime, binary or package inputs. Static reading answers the source-role question for this cohort and records the evidence needed to review each assignment.

## Results

| Research direction | Further source roles resolved |
| --- | ---: |
| Compiler and translation | 12 |
| Formal verification | 1 |
| Language design | 21 |
| Packages and ecosystem | 9 |
| Research management | 5 |
| Runtime and systems | 9 |
| Security | 1 |
| Semantic representation | 18 |
| Toolchain and collaboration | 10 |
| **Total** | **86** |

The 49 complete manifest maps account for 155 labels. All 86 selected fields agree with their archived receipts and the original content candidates. For example, the generated Java and C++ runners resolve `integer_fixture.py` and `llvm_integer_probe.py` through the Rust runner's `FIXTURE` binding. The archived declarations identify the files in the LLVM preservation prototype. The earlier 61 roles retain their original evidence and the original receipt still reproduces byte for byte with the shared interpreter. The two cohorts resolve 147 of the original 189 roles. The 42 remaining fields span 13 receipts and retain their candidate sets in the new receipt. They include maps assembled through dynamic helpers, generated inputs and mixes of repository and external paths. The selected cohort was chosen for inspectable complete maps and supplies no statistical estimate for other studies.

The result establishes source roles at one pinned revision. Actual reruns, original external build provenance, and whether the underlying research claims follow from the input files require separate review. A path declaration inconsistent with any complete manifest label or digest would falsify a selected reconstruction.

## Reproduction

Use Git 2.56.1, CPython 3.12.14 and the pinned repository history. The [checker](RECEIPT-PRODUCER-PATHS-02/check.py) reuses the [static reader](RECEIPT-PRODUCER-PATHS-01/check.py). The [receipt](RECEIPT-PRODUCER-PATHS-02/evidence.json) includes the complete declaration trails, exact archived input paths and residual field identities.

```sh
study=research/research-management/RT-00/RECEIPT-PRODUCER-PATHS-02
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

Both seeds produced byte-identical receipts. The diagram was checked against the route and denominator counts. Hosted rendering was outside this check.

The [historical producer follow-up](RT-00-RECEIPT-PRODUCER-HISTORY.md) verifies the 42 roles that remained open at this checkpoint.
