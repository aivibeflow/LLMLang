# RT-35 — Does changing the archive change active-catalog relevance?

- **Study:** `RT-35-CORPUS-LOCAL-RANKING-01`
- **Evidence class:** Bounded native SQLite observation and separate equation-based audit.
- **Registration:** [88a7ecfac897d52c557baa1eb096260fbda69ae1](https://github.com/aivibeflow/LLMLang/commit/88a7ecfac897d52c557baa1eb096260fbda69ae1), published before measurement.
- **Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`. This is a follow-up to the [local catalog study](RT-35-LOCAL-CATALOG-SCALE.md), not a new architecture selection.

## Question and controls

Should suggestions in an active function catalog be allowed to change when only archived descriptions change? SQLite FTS5's [BM25 score](https://www.sqlite.org/fts5.html#the_bm25_function) uses statistics from the indexed collection. A SQL filter restricts returned rows; the experiment checks separately whether that filter changes the collection used for ranking.

All four fixture cases have the exact same active descriptions. The [frozen protocol](CORPUS-LOCAL-RANKING-01/protocol.json) adds no archive, a parsing-oriented archive, a formatting-oriented archive, or a balanced archive. Both ranking routes request the same disjunctive query. The shared route applies the active filter to one table containing the active and archived rows. The dedicated route indexes only the active rows. Each case and route is replayed in both insertion orders with the same stable ID tie-break. The oracle enumerates eligibility from the active metadata and recomputes relevance from term frequencies, document frequencies, and document lengths. An archived match and an active nonmatch are controls for the result roster.

```mermaid
flowchart LR
  A["Fixed active descriptions"] --> S["Shared FTS5 collection"]
  B["Varied archive descriptions"] --> S
  A --> D["Dedicated active collection"]
  S --> F["Return active matches only"]
  D --> F
  F --> C["Compare IDs, scores and rank"]
  P["Protocol data and independent score equations"] --> C
```

The diagram shows the two collections, which differ only in whether archive rows contribute to relevance statistics. It does not describe any production access control.

## Results

Both routes returned exactly the same two eligible IDs in every run. The shared route changed top-1 in one archive condition even though the active inputs were identical. In the other skewed condition the shared route kept the original top-1 but changed a score tie into a strict order. The dedicated route changed neither scores nor order.

| Archive case | Shared rank | Dedicated rank | Shared first / second score |
|---|---|---|---|
| None | A-parse, B-format | A-parse, B-format | −0.510826 / −0.510826 |
| Parsing-oriented | B-format, A-parse | A-parse, B-format | −1.466337 / −0.000001 |
| Formatting-oriented | A-parse, B-format | A-parse, B-format | −1.466337 / −0.000001 |
| Balanced | A-parse, B-format | A-parse, B-format | −0.788457 / −0.788457 |

Smaller SQLite scores rank first. Each number is a rounded score from the [raw ledger](CORPUS-LOCAL-RANKING-01/evidence.json), not a latency or probability measurement. The independent audit recomputed all 32 scores over 16 executions; maximum absolute difference was zero in this exact run. Both ordering controls agreed. Separate altered ledgers with an omitted attempt, duplicate attempt, wrong study identity and wrong score were all refused, as recorded in [the audit receipt](CORPUS-LOCAL-RANKING-01/audit-result.json).

## Consequence and limits

Use a dedicated collection if an unchanged active catalog is required to have reproducible rankings through archive changes. If collection-wide context is desirable, version that context with the ranking result rather than treating unchanged active rows as an unchanged ranking input. Keep rank context separate from exact function compatibility or binding. A shared score may deliberately use a broader reference corpus; this experiment does not compare its human usefulness against a dedicated one. A dedicated index costs additional space or maintenance; neither cost was measured. This fixed fixture does not establish production performance, semantic relevance, persistence or any general applicability to other rankers.

## Reproduction

Observed with CPython 3.12.16 and SQLite 3.55.0 with FTS5; the raw ledger includes the exact SQLite source ID. The two scripts were fetched from `4d0baf20e0b28c16b1cd7a44ac508ff2d3978f5d` and executed in memory on an attached Linux environment. No repository checkout or generated registry check was performed in that environment; no repository-wide criterion was marked met.

```sh
d=research/semantic-representation/RT-35/CORPUS-LOCAL-RANKING-01
python3 -B "$d/check.py" > /tmp/rt35-ranking-run.json
python3 -B "$d/audit.py" /tmp/rt35-ranking-run.json
```

For the altered-ledger controls, independently mutate the recorded JSON: remove the first attempt; replace the second attempt with the first; change the top-level study ID; or double the first score. Run the same auditor individually for each altered input. All are expected to exit nonzero.
