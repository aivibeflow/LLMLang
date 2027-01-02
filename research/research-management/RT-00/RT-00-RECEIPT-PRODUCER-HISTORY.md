# RT-00 historical source identities for the remaining receipt fields

The [first](RT-00-RECEIPT-PRODUCER-PATHS.md) and [second](RT-00-RECEIPT-PRODUCER-MAPS.md) producer audits resolved 147 of the [189 fields originally supported by content matches alone](RT-00-RECEIPT-ALL-FILE-TYPES.md). This study checks the remaining 42 fields against source declarations and documented reproduction inputs. It asks whether a digest identifies the actual declared input when a recipe reads an earlier Git revision, another study's receipt or a combination of archived and generated files. The result contributes to [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).

```mermaid
flowchart LR
  Field[Unresolved receipt field] --> Declaration[Find its producer or archived reproduction command]
  Declaration --> Input[Identify exact input path and revision]
  Input --> Historical[Read the cited Git blob]
  Input --> Review[Read the same path in the review tree]
  Field --> Digit[Compare receipt digest]
  Historical --> Digit
  Review --> Digit
  Digit --> Scope[Record the verified source role]
```

The path and revision come from the producer or its reproduction recipe before hash comparison. A matching candidate by itself cannot identify a path that was shadowed by a different input with the same basename. Reading both the historical and review blobs checks that the earlier path agrees with the archived audit candidate. Full study reruns would additionally test observations and environment assumptions. The static scope is limited to identifying declared inputs. Mixed manifests are checked field by field for this residual cohort.

## Results

| Source route | Resolved fields |
| --- | ---: |
| Producer reads a prototype at an explicit historical baseline | 15 |
| Published replay command selects a historical archive | 7 |
| Earlier package benchmark producer with original basename labels | 7 |
| Source declarations at the audit tree, including adjacent receipt loaders | 13 |
| **Total** | **42** |

All 42 fields across 13 receipts agree with the declared paths, the receipt SHA-256 values and the blobs at review tree `6361ff9c47719d6feb24b5839236895a4e2dd55b`. The four prototype-baseline cases include two small-step and reference modules and thirteen semantic-graph inputs. The documented strict QF_LIA command supplies the `--binding` directory and the original prototype archive. The native merge replay identifies the driver files through its archived `git archive` command rather than a manifest writer in the replay directory.

The package snapshot benchmark illustrates why the producer revision matters. The archived receipt and its initial producer occur at `39706dd20ace54c2873c46531eb28201589e5705`. The initial manifest uses basenames, so the later `PRIOR` entry wins the `run.py` label over the current runner. The later producer uses repository-relative keys and disambiguates those paths. The audit records both label expressions with their revisions and verifies the input chosen by the archived receipt. It leaves the receipt and both source revisions intact.

All 189 initial content-only fields now have a documented input role across the three cohorts. This is closure for the enumerated provenance set. The corpus-wide claim review remains open. Material evidence quality, actual execution histories, dependencies outside the selected fields and source-to-result correctness require independent evidence. A mismatch in the selected input, producer revision, exact declaration or archived bytes would falsify a recorded binding.

## Reproduction

Use Git 2.56.1, CPython 3.12.14 and a checkout with the cited history. The [checker](RECEIPT-PRODUCER-PATHS-03/check.py) reads archived Python and Markdown excerpts, follows the selected source paths and compares their hashes. The [receipt](RECEIPT-PRODUCER-PATHS-03/evidence.json) preserves the declarations, source revisions and exact paths. Both seeds produced byte-identical receipts.

```sh
study=research/research-management/RT-00/RECEIPT-PRODUCER-PATHS-03
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The diagram was checked against the source-role workflow. Hosted rendering and experiment reruns were outside the audit scope.
