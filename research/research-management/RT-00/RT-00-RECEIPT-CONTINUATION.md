# RT-00 — Source identities in new and changed research receipts

The [prior source resolution study](RT-00-RECEIPT-SOURCE-RESOLUTION.md) inspected 747 research receipts and distinguished exact sources from candidates with equal bytes. This continuation checks the new and changed receipts at `2f4b35d46188399e53a9808362da1d29473aa636` against the earlier branch `6361ff9c47719d6feb24b5839236895a4e2dd55b`. It addresses the source-evidence part of [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).

## Method

The existing receipt inventory recognizes flat source-digest maps in files named `evidence.json`. It compares named paths against a fixed set of file extensions and flags mismatches. The new checker first retains those exact screening dispositions. It resolves a direct source reference by reading the named blob from the pinned Git tree, including file types outside the original suffix roster. A producer alias requires separate evidence. For the two Dafny aliases, the runner checks the defining source lines and reads the exact files those declarations select. It also checks the nested case-level generated Boogie and SMT-LIB file references in three recent scalar studies.

```mermaid
flowchart LR
    A["Earlier and current pinned research receipt rosters"] --> B["Select added or changed receipts"]
    B --> S["Apply existing flat source reference screen"]
    S --> D["Fetch explicitly named blobs without a suffix limit"]
    S --> P["Bind producer aliases from exact runner lines"]
    B --> N["Check three nested generated-artifact rosters"]
    D --> E["Record exact path and digest per field"]
    P --> E
    N --> E
```

The flow separates initial screening from source attribution. Additional suffixes can improve an archive inventory, and exact direct paths allow targeted verification without making a global canonical-format choice. Identical file content under one or more candidate paths still calls for evidence of which path the runner uses. The scope selects only the changed receipts and the stated field families. It does not use a passing file hash to decide the truth of the study's result.

## Results

The branch contains 799 `evidence.json` files. There are 53 changed or new files, with 178 flat source fields recognized by the original screen. All 178 resolve to exact tracked files in that cohort.

| Disposition | Fields |
| --- | ---: |
| Direct path verified by the original screen | 152 |
| Exact direct path outside the original suffix roster | 24 |
| Exact path recovered from a producer alias | 2 |

The 24 additional matches include generated Boogie, native observation archives, a shell capture wrapper, JavaScript inputs, patches and LLVM IR. These were format omissions in the screening scope. The two remaining initial flags were Dafny provenance labels. `Cases.dfy` points to the source in the earlier acceptance corpus. `acceptance.json` is the label for that corpus's `evidence.json`. The archived producer declarations verify both mappings. The check also confirms all 26 nested generated Boogie and SMT-LIB file identities across 13 fixtures in the public refinement, overflow refinement and pinned-call studies.

This work resolves the current flagged fields under the stated sources and profiles. It leaves older unresolved entries, other nested schemas, non-receipt evidence and claim-level applicability outside this run. No historical receipt is rewritten. A mismatch at an exact path or a different source path selected by an archived producer would falsify the corresponding attribution.

## Reproduction

Use Git 2.56.1 and CPython 3.12.14. The [runner](RECEIPT-CONTINUATION-01/check.py) and [receipt](RECEIPT-CONTINUATION-01/evidence.json) preserve the source paths, SHA-256 values, original screen dispositions and producer line positions. Python hash seeds 37 and 91 reproduce the same receipt. The diagram was checked against the runner. Hosted rendering was not exercised.

```sh
fixture=research/research-management/RT-00/RECEIPT-CONTINUATION-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
```
