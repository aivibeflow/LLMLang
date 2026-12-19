# RT-00 — Replay of current research paths and heading anchors

The [earlier main-tree scan](RT-00-A-CURRENT-MAIN-LINK-ANCHOR-AUDIT-2026-11-25.md) observed 82 offline errors in the intentionally partial third-party snapshots. The [newer inventory](RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#latest-checkpoint-and-repeated-proof-inputs) checks local path existence, including targets reached through directories. This follow-up tests resolved file links and their fragments with the same Lychee version as the repository workflow. It includes `PLAN.md` and `RESEARCH.md` alongside all research Markdown and MDX. This extends the local-navigation evidence for [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus).

## Method and results

The runner checks the archived tree at `b7399a9f85fcb7378280ee67e04304bffec51612`, then applies only the two exact reference repairs to the same tree. This controls for subsequently added documents. Each scan runs offline and includes Markdown fragments. The runner compares the unresolved occurrences by source, target, and source position. It keeps the upstream snapshot findings separate from locally authored references.

```mermaid
flowchart LR
    P["Exact branch tree"] --> A["Check local paths and fragments"]
    A --> F["Repair two stale authored heading links"]
    F --> R["Recheck the same document set"]
    R --> C["Verify that only the two stale fragment failures disappear"]
```

The diagram follows the baseline and repaired scans. Both cover 1,391 research documents and two root pages. Of 13,990 link occurrences, 11,216 pass and 2,690 are excluded in the initial offline scan. There are 84 errors and 5,819 unique targets. The two authored errors concern fragments of existing local files and are repaired as follows:

| Source | Restored target |
| --- | --- |
| The hosted C import paragraph in PLAN §6.6 | The current [Hosted C imports](../../../draft/build/server/README.md#hosted-c-imports) heading documents static archives and the supported ABI boundary. |
| The closing scope paragraph of the [Scenario 133 generated Rust report](../../compiler-and-translation/RT-13/RESEARCH-SCENARIO-133-GENERATED-RUST-OWNED-RESULTS.md) | The current ADR-016 [Implementation validation](../../../draft/adr/016-compiler-bootstrap.md#implementation-validation) section states the exact clean-machine and conformance criteria. |

The repaired scan accepts 11,218 occurrences and leaves exactly 82 errors, all with the same third-party snapshot origins and target fragments as before the repair. Lychee still returns exit 2 because of those occurrences. Their upstream file identities and the one renderer-specific fragment uncertainty are recorded in the [pinned route audit](RT-00-PINNED-SNAPSHOT-ROUTES-2026-11-25.md). The reference edits preserve the research dispositions and navigate to the current headings. The offline scan cannot establish the contents of external targets or correctness of the material claims a working link supports.

## T26 checkpoint

The [T26 checkpoint](LATEST-LINK-ANCHORS-01/continuation-d300c328.json) rechecks 1,415 research documents, `PLAN.md` and `RESEARCH.md` at `d300c328111035aa5fe2d20d53e2cb323e1a0e35`. The scan accepts 11,451 of 14,223 occurrences and excludes 2,690 under offline mode. Its 82 errors exactly match the retained third-party snapshot occurrences, including their source positions and targets. It finds zero first-party errors. This pass uses the same path and fragment lookup shown above and compares the new output against the earlier repaired receipt. Both historical and new receipts replay under hash seed 91, and the new checkpoint also matches hash seed 37.

## T69 checkpoint

The [T69 checkpoint](LATEST-LINK-ANCHORS-01/continuation-d1561eea.json) rechecks 1,443 research documents, `PLAN.md` and `RESEARCH.md` at `d1561eea0ea9af6dca9a6495ffbf5a521141b74a`. Of 14,498 occurrences, Lychee accepts 11,726 and excludes 2,690 offline. The same 82 occurrences in partial third-party snapshots produce the same errors, with zero first-party errors. CPython hash seeds 37 and 91 yield byte-identical receipts. Run the checkpoint command below with this pin and compare against the T69 receipt.

## Loaded arithmetic checkpoint

At `eeb529bc7dd4538b7ee8e4cd778b1bbe1ce73f7b`, the [checkpoint](LATEST-LINK-ANCHORS-01/continuation-eeb529bc.json) rechecks 1,450 research documents, `PLAN.md` and `RESEARCH.md`. It accepts 11,836 of 14,608 occurrences and excludes 2,690 in offline mode. The remaining 82 occurrences are the same scoped third-party errors. There are zero first-party path or anchor errors. Both seed runs reproduce the receipt. Use this pin with the checkpoint command below.

## Public calibration checkpoint

At `a328691c0d8a920400fc698924d2ac96a83b1875`, the [checkpoint](LATEST-LINK-ANCHORS-01/continuation-a328691c.json) scans 1,455 research documents, `PLAN.md` and `RESEARCH.md`. It checks 14,666 occurrences and finds zero first-party errors. The 82 retained third-party occurrences agree with the earlier offline scan. Use this pin with the checkpoint command below. Both hash seeds produce the same receipt.

## Producer path audit checkpoint

The [checkpoint at `2b26f744`](LATEST-LINK-ANCHORS-01/continuation-2b26f744.json) scans 1,463 research documents and the two root pages. It checks 14,744 occurrences with zero first-party path or fragment errors. The same 82 third-party failures remain. Both seed runs produced identical receipts.

## Checkpoint after integrating the three upstream roadmaps

The [checkpoint at `1f4b7084`](LATEST-LINK-ANCHORS-01/continuation-1f4b7084.json) scans 1,470 research documents plus the two root pages. It checks 14,914 occurrences with zero first-party path or fragment errors. Its 82 errors match the historical third-party snapshot occurrences. Both hash seeds produce identical receipts.

## Historical source audit checkpoint

The [checkpoint at `b46d058d`](LATEST-LINK-ANCHORS-01/continuation-b46d058d.json) scans 1,485 research documents plus the two root pages. It checks 15,056 link occurrences with zero first-party path or fragment errors. The 82 remaining errors are the same pinned third-party snapshot occurrences. Both hash seeds reproduce the receipt. This check covers the newly linked provenance and VCG reports in that tree.

## Verification continuation checkpoint

The [checkpoint at `960d8fad`](LATEST-LINK-ANCHORS-01/continuation-960d8fad.json) scans 1,495 research documents plus the two root pages. Lychee checks 15,150 link occurrences and finds zero first-party path or fragment errors. The remaining 82 errors have the same historical snapshot identities. Both hash seeds reproduce the receipt. Offline validation does not check the contents of external targets.

## Predicate-transformer continuation checkpoint

The [checkpoint at `6a60db54`](LATEST-LINK-ANCHORS-01/continuation-6a60db54.json) covers all 1,504 research documents plus the two root pages and 15,309 link occurrences. It finds zero first-party path or fragment errors and preserves the same 82 historical third-party occurrences. Both hash seeds reproduce the receipt. This is an offline check for the pinned tree. Reproduce it using the command below with commit `6a60db5417993af5228468d3016c129a69503170`.

## Certificate-stream continuation checkpoint

At `e80332e5c07acb492cf51fe142cb7d6bda26ba95`, the [offline receipt](LATEST-LINK-ANCHORS-01/continuation-e80332e5.json) covers 1,512 research documents and the two root pages, with 15,400 link occurrences and zero first-party path or fragment errors. The same 82 retained upstream snapshot errors are attributed to exact paths and spans. Both seeds reproduce the output. The [external citation delta](RT-00-VERIFICATION-CITATION-DELTA.md) separately checks the new HTTP(S) requests at this pin.

## Reproduction

Use CPython 3.12.14, Git 2.56.1 and the Linux x86-64 GNU release of Lychee 0.24.2. The [runner](LATEST-LINK-ANCHORS-01/check.py) checks both exact scans and the presence of the repaired links in the working tree. The [receipt](LATEST-LINK-ANCHORS-01/evidence.json) preserves the executable digest, counts and every unresolved occurrence. Runs with hash seeds 37 and 91 produce the same receipt. The diagram was checked against the two-pass procedure. Hosted rendering was not exercised.

```sh
fixture=research/research-management/RT-00/LATEST-LINK-ANCHORS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" "$LYCHEE" > "$out"
cmp "$fixture/evidence.json" "$out"
```

```sh
fixture=research/research-management/RT-00/LATEST-LINK-ANCHORS-01
out=$(mktemp)
pin=d300c328111035aa5fe2d20d53e2cb323e1a0e35
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" "$LYCHEE" --checkpoint "$pin" > "$out"
cmp "$fixture/continuation-d300c328.json" "$out"
```
