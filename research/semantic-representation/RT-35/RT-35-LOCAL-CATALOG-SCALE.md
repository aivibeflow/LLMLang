# Scoped function retrieval across local catalog sizes

[PLAN §7.10](../../../PLAN.md#710-semantic-function-discovery-and-retrieval-rt-35) asks how shortlist quality, exact selection and maintenance change with catalog size. The [scoped replay](RT-35-SCOPED-RETRIEVAL-2026-11-25.md) compares five rankers on six familiar families. Its full ledger reproduced byte for byte under CPython 3.12.14. This follow-up adds five held-out query families and two independent local SQLite databases per size. Each database stores a separate authorized snapshot and the derived text index. The same descriptions and finite function bodies can occur in both catalogs under different exact implementation identities. A foreign hash returned to the wrong catalog, or a bound call where the exact catalog reports pending or ambiguous, falsifies the corresponding admission policy.

## Candidate mechanism and scope

A query receives an already selected, authorized local SQLite connection and expected generation digest. The candidate compares the ready digest before discovering functions. SQLite FTS5 matches a disjunction of query terms and ranks rows by BM25. A structured channel takes the rows with the declared family label in stable ID order. The combined route interleaves ranked text and structured results, removes duplicate artifact hashes and truncates to the same cutoff. To adjudicate a shortlist, the checker compares each exact outcome vector with the requested vector over input integers −2 through 3. Compatible candidates lacking an applicable fixture receipt remain pending. A lexically plausible row can have an incompatible exact body.

The exhaustive route scans all rows in the authorized source catalog and applies the same exact check. Hand-specified sets derived from the five case constructions cross-check the exact dispositions, independently of the search channels. The cases cover parity (bound), cap at one (ambiguous), wrapping residue (pending), additive inverse (bound), and cubing (absent). Each query has literal and paraphrased wording. The five families do not occur in the original six-family experiment.

```mermaid
flowchart LR
  C["Authorized local catalog and expected generation"] --> K["Require the ready generation"]
  K --> D["Text, structured labels or combined ranking"]
  K --> A["Enumerate exact authorized rows"]
  D --> S["Finite checks on shortlist"]
  A --> E["Complete finite check"]
  O["Independent fixture dispositions"] --> E
  S --> R["Compare recall and false uniqueness"]
  E --> R
```

Scope admission selects the database before ranking. The local fixture supplies the selected tenant via a trusted caller and gives each catalog its own database file. It exercises no authentication service, filesystem access policy, permissions of another OS process, cross-tenant timing inference, or remote routing. A generation comparison depends on an honest publication transaction. The [prior generation study](RT-35-PERSISTENT-INDEX-GENERATIONS-2026-11-25.md) shows that stamping readiness before inserting all rows can pass a digest equality check while still producing incomplete suggestions.

## Coverage and false uniqueness

Each size covers 20 authorization contexts (two databases × five families × two wordings) containing 20 known-compatible context/artifact pairs. Seven timing repetitions reuse these cases and add zero independent quality examples. Recall counts known-compatible pairs in the shortlist. A false unique means the shortlist alone reports bound and the exhaustive route reports pending or ambiguous. The exhaustive route matches all 60 independent dispositions across the three sizes, including 12 missing contexts. No foreign artifact appears in 540 distinct shortlist observations. All six foreign generation digests and all 84 obsolete generation digests after updates are refused.

| Channel and cutoff | Compatible pairs at 64 / 512 / 4,096 rows | False unique at 64 / 512 / 4,096 rows |
| --- | --- | --- |
| Structured, 1, 3 or 8 | 16 / 16 / 16 | 8 / 8 / 8 |
| Text, 1 | 2 / 2 / 2 | 2 / 2 / 2 |
| Text, 3 | 10 / 10 / 10 | 6 / 6 / 6 |
| Text, 8 | 14 / 14 / 14 | 4 / 6 / 6 |
| Combined, 1 | 2 / 2 / 2 | 2 / 2 / 2 |
| Combined, 3 | 18 / 18 / 18 | 4 / 4 / 4 |
| Combined, 8 | 18 / 18 / 18 | 2 / 4 / 4 |

Retain shortlist results as suggestions. In this synthetic workload the combined route at cutoff three offers greater coverage than either baseline at that cutoff. The observed 18/20 at each size is a regression floor for this fixed corpus and ranking profile. Every evaluated shortlist configuration produces at least two false unique decisions per size. Automatic binding needs zero such decisions and separately established scope completeness and applicable receipts. A matching exhaustive verdict is required for admission in the bounded fixture. Production quality thresholds and latency targets require independently collected workloads. More shortlist positions can preserve recall while exposing a different subset of unknown alternatives.

## Query and publication cost

The figure uses medians and observed ranges. There are 140 query timings per size and channel at cutoff three, including both wordings and both tenants. The exact route has no cutoff. There are 14 update timings per size and method. Queries reuse a warm SQLite connection, and each update starts with an independently restored catalog. Seed 2168 shuffles query and update order. These serial, local measurements include Python and SQLite work on a shared host. They exclude tenant connection setup, catalog creation, result transport and authentication.

![Observed medians and ranges for queries and updates across local catalog sizes](LOCAL-SCALE-01/timings.svg)

At 4,096 rows, the median exact check is 10.786 ms. The structured, text and combined medians are 0.027, 0.160 and 0.205 ms. A replacement description is published in one transaction. The delta writes one derived row, while a rebuild deletes and reinserts all 4,096. Both paths compare all 4,096 projected rows before committing the same ready digest. The full rebuild median is 21.087 ms compared with 4.072 ms for delta publication. The measured interval includes transactional application and full projection validation. FTS5 integrity and retrieval of the added token are checked after that interval. Delta publication reduces writes here. Validation still scales with the catalog scan.

Use row deltas with atomic publication and exact validation for this local candidate. A successful query over an incomplete projection could still make suggestions stale. Evidence for scaling past these sizes includes measuring independently validated delta closure, larger corpora, concurrency, approximate vector retrieval, and real service authorization. A representative evaluation with poor combined recall or higher end-to-end cost could reverse the channel preference. Any false binding or leakage over an authorized selection blocks automatic use for that profile. The accepted immutable call boundary and separate provider verification apply irrespective of ranking.

## Reproduce

Use CPython 3.12.14, SQLite with FTS5, and Matplotlib 3.10.8. The [ledger](LOCAL-SCALE-01/evidence.json) records the exact source revision, runner digest, SQLite source ID, host, query inputs, exact selected hashes, raw times and update counts. Timing will vary. Check that dispositions, recall, refusal controls and publication digests match.

```sh
fixture=research/semantic-representation/RT-35/LOCAL-SCALE-01
PYTHONHASHSEED=1 python3 -B "$fixture/run.py" > /tmp/llmlang-rt35-scale.json
MPLCONFIGDIR=/tmp/llmlang-rt35-plot python3 -B "$fixture/chart.py" "$fixture/evidence.json" /tmp/llmlang-rt35-scale.svg
cmp "$fixture/timings.svg" /tmp/llmlang-rt35-scale.svg
```

The [RT-35 dependency map](../../research-management/RESEARCH-DEPENDENCY-MAP.md#23-semantic-function-discovery-and-retrieval-rt-35) retains distinct dependencies on the RT-08 benchmark oracle, RT-11 update/validation work and RT-16 authorization. This report changes the measured local scopes of those links. No production ranking or isolation policy is selected.
