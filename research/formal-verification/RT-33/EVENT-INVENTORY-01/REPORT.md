# RT-33 — First-event inventories at preview and publication

**EVENT-INVENTORY-01** · [smt-07-12-proof-checker](../../../research-management/registry/stage-2.json)
· Executable evidence, supported within the tested fragment.
Both c3 and c4 remain open. No normative decision changes.

The [previous preview study](../REQUIRED-BOOL-01/REPORT.md) required one
historical certificate. Here a live edit grew the required inventory from
two subjects to three. **All three had the same Boolean query.** Pinning
the old inventory at the new revision prevented publication. Pinning the
new one succeeded. The result depends on the caller requesting the gate.

## Registration and inputs

The coordinator confirmed publication on PR #1102 before observation.
The clean detached checkout matched commit
`2b84e157c2dfc264453bcb1994d8c27253885d24` and tree
`2ee6cbb15a995d8d38cbe43de8c29acbc375deca`. This pins the
[protocol](protocol.md), [source variants](cases.json), [server gate](../../../../draft/src/server/event_inventory.rs),
[collector](collect.py) and [independent checker](audit.py).
One [offline locked build](evidence/build.log) with issuer-admission in
an empty target produced seven warnings and [binary](evidence/binary.sha256)
`87ab36ebcdba3e7da2b3e66677fa8f115bdd34baf424bc18b410f1e5ee0a6515`.
The hash matched after collection. See the [tool versions](evidence/environment.txt).
Six separate JSON catalogs used no configured issuer policy. No amendments,
retries, exclusions, missing calls or unavailable observations.

## Does the gate reject incomplete or stale evidence?

The [raw calls](evidence/raw.jsonl) include requests, responses, catalog
hashes, publication observations and RPC intervals. Line numbers start at 1.

| Case | Lines | Calls | Outcome | RPC ns |
| --- | --- | ---: | --- | ---: |
| growth | 1–11 | 11 | Two stale digests including zero, one stale revision, updated package published | 2,709,906,252 |
| drop | 12–16 | 5 | Two EventCounterexample refusals | 1,194,842,323 |
| repeat | 17–21 | 5 | Two EventCounterexample refusals | 642,999,047 |
| unsupported | 22–26 | 5 | Nested expression refused twice | 159,509,990 |
| mixed | 27–33 | 7 | Additional scalar function refused twice | 283,051,345 |
| ordinary | 34–38 | 5 | Ungated preview and publication without inventory | 314,273,736 |

Lines 4 and 10 show different source and inventory digests after adding
an unexported implementation. The query key begins with d5728530 in both.
The audited evidence contains false assertion index zero for each valuation.
For both dropping the item and continuing, the yielded=true counterexample
appeared for the implementation and public binding on preview and commit.
All 11 refusals left the catalog hash unchanged and the publication
directory absent. This observation does not cover effects in other caches.

| Operation | Calls | Refusals | RPC ns |
| --- | ---: | ---: | ---: |
| create_package | 6 | 0 | 45,808,990 |
| apply_change_set | 8 | 0 | 378,666,518 |
| inspect_spg | 8 | 0 | 83,048,242 |
| verify_workspace | 7 | 4 | 3,234,495,831 |
| commit_workspace | 9 | 7 | 1,562,563,112 |

## Independent check and costs

The [audit](evidence/audit.txt) derived subjects from inspected functions
and bindings, checked source variants, contract rules, query bytes and keys,
counterexample polarity, empty assumptions, witness vectors or assignments,
and compared four package tables at each publication. It rejected all ten
controls covering omission, duplication, revision, binary, publication,
verdict, assumptions, proof, model and subject. Item mutations included
recomputed inventory digests. The aggregate generator ID remained opaque.

All 38 intervals totaled 5,304,582,693 ns including 2,341,367,743 ns for
refusals. Individual times ranged from 3,543,172 to 1,484,425,632 ns.
[Build](evidence/build.seconds), [collector](evidence/collector.seconds)
and [audit](evidence/audit.seconds) took 507.851, 8.263 and 1.025 seconds
of wall time respectively. All three exited zero. The collector interval
already includes RPC time. These dependent cases support no population
estimate. Recompute from the [archived receipts](evidence/) without a daemon.

```sh
python3 -B research/formal-verification/RT-33/EVENT-INVENTORY-01/evidence/counts.py
```

## Remaining tests

| Criterion | What this checks | Next discriminating test |
| --- | --- | --- |
| c3 | Concrete input and wire agreement only. The source lowering, compiler, server and host remain trusted. | Prove decoder and checker correspondence on admitted and malformed frames including missing proof endings. |
| c4 | Both roles in the selected first-event fragment with empty assumptions. Unsupported packages were refused. | Exercise a supported mixed proof and model inventory with nonempty assumptions and changed polarity at both operations. Test whether persistent policy survives omission of the field. |

The ordinary control illustrates why an optional gate cannot establish
mandatory enforcement. No inference about configured issuer revocation,
cross-theory coverage or binary correspondence follows from this series.
