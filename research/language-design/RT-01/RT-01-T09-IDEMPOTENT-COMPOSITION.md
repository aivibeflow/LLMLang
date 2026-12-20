# RT-01 — Public T09 retry calibration with native order commands

[T09](../../../agent-test-tasks/examples/T09-idempotent-commands.md) calls for a journal that preserves the first complete command and reply, including failures. The [T08 composition fixture](RT-01-T08-ORDER-COMPOSITION.md) checks the underlying order lifecycle with the compiled T07 stock and T05 quote providers. This follow-up wraps that exact native domain runner with a host journal and exercises the public retry and conflict controls for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

## Method

The principal fixture starts with one unit of A and zero units of B. It uses order IDs 1 and 2, journal keys 1–4, one-unit reservations, and the membership-bit change in the public conflict example. The generator takes the published example's prefixes and inserts up to two earlier submissions at source positions before and after the stock change. It deduplicates equivalent whole traces. Several traces share prefixes, so the result counts refer to observed submissions over this corpus.

```mermaid
flowchart LR
    A["Submit key and full command"] --> J{"Key already stored?"}
    J -- "No" --> N["Run native domain command once"]
    N --> W["Store first payload and complete reply, including failure"]
    J -- "Same payload" --> R["Return original reply"]
    J -- "Different payload" --> C["Return Conflict and keep original entry"]
    W --> E["Compare reply, stock, orders and journal"]
    R --> E
    C --> E
```

The diagram depicts the reference journal behavior. The oracle reconstructs each prefix by finding the first occurrence of every key and applying only those domain commands in their original order. It uses the independent T08 order map and derives stock from its held and shipped records. The candidate maintains a mutable journal and invokes the actual compiled T08 host runner only when it elects to execute a command. Work from independent test cases is batched by submission position. The receipt checks the exact T07 stock, T05 pricing and checkout identities against their T08 counterparts. The wrapper and journal themselves are host logic.

## Findings

The 265 unique traces contain 2,329 submissions per implementation and optimization setting. The reference and four faults were run at both O0 and O3, accounting for 23,290 comparisons. Both builds reproduced the same full streams for each subject. The reference matches every reply, both stock projections, both complete order records and every journal entry.

| Host journal | Mismatching submissions per optimization | Native domain commands per optimization | Distinguishing failure |
| --- | ---: | ---: | --- |
| Reference | 0 | 1,053 | Exact retries and conflicts leave the domain and journal unchanged. |
| Remember successes only | 2,041 | 1,408 | The failed reservation goes unrecorded and some later retries execute after stock becomes available. |
| Overwrite on a conflicting payload | 734 | 1,596 | A mismatched payload can execute and replace the original journal entry. |
| Record a failed outcome as success | 2,041 | 1,053 | The journal preserves the command and stores the wrong reply. A replay can return that fabricated success. |
| Re-evaluate exact retries | 1,514 | 2,022 | An exact retry invokes the domain again, so its response or state can differ from the first submission. |

In the public example, key 2 keeps `Shortage` after key 3 cancels the first order. Key 4 can then reserve the same product under a new key. The changed membership payload at key 1 returns `Conflict`. Repeating the original payload returns the stored `Held(606)` result with the first order still cancelled. A check of only the final stock would miss the incorrect stored reply in the failure-as-success variant, which leaves stock and orders at the expected values throughout this corpus.

This qualifies the public retry controls for the bounded host fixture and exact native domain providers. General key and payload ranges, persistence and interruption, concurrent submission, an LLMLang journal proof and live authoring performance remain open. The public traces are development cases available to future implementers and do not supply held-out trial observations.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, the locked Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Boogie 3.5.5, Z3 4.13.3-1 and .NET 8.0.419. The [runner](T09-IDEMPOTENT-COMPOSITION-01/run.py), [receipt](T09-IDEMPOTENT-COMPOSITION-01/evidence.json) and [compressed observations](T09-IDEMPOTENT-COMPOSITION-01/generated/) preserve exact traces, native command counts, tags, journal entries and first disagreements. The input archive is an array of traces, each with ordered key and command pairs. Each compressed observation file contains one JSON history per line in that same order. Python hash seeds 37 and 91 reproduce the files. The diagram was checked against candidate and oracle behavior. Hosted rendering was not exercised.

```sh
fixture=research/language-design/RT-01/T09-IDEMPOTENT-COMPOSITION-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```
