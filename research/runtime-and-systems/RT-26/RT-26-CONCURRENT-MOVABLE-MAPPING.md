# RT-26 concurrent movable child mapping accounting

- **Registry study** `runtime-budget-settlement`, criterion c3.
- **Experiment** CONCURRENT-MOVABLE-MAPPING-01.
- **Baseline** `1a8ac7405b947119760204c0754011e14e1f59dd`.
- **Evidence** Native ordinary executor, exact Linux mapping observations and independent event reconciliation.
- **Decision status** Bounded fixture under [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md) and [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md).

The [serial metric experiment](RT-26-NATIVE-DELEGATED-METRIC-SETTLEMENT.md) separates logical receive, transport dequeue, virtual mapping and resident pages for one delegated worker. The [ordinary two-child replay](EXECUTOR-ADMISSION-CREDIT-01/REPORT.md) checks pipe reads and native admission before and after cancellation acknowledgement. This follow-up keeps those child bodies and adds a small C observer provider. It asks how to attribute two simultaneous mappings, and whether a four-page fixture authority admits both while the original native pipe behavior remains the same.

## Method and falsifiers

The [registered inputs](CONCURRENT-MOVABLE-MAPPING-01/protocol.json) fix three native admission histories and two provider modes. Child A migrates from the source thread to the destination and maps three accessible pages. Its callback touches one. B, when the maintained task gate admits it, attempts an independent two-page mapping on the source and touches both if the provider permits it. Every successful allocation has two inaccessible guard pages to make its exact accessible VMA identifiable in `/proc/self/smaps`. Each observation compares `mincore`, private mapping RSS and proportional PSS. The controller samples A's held mapping at cancellation acknowledgement. In the two open unguarded histories, B samples both mappings before unmapping its own. Both children retain their original pipe observations.

```mermaid
sequenceDiagram
    participant S as Source worker
    participant D as Destination worker
    participant C as Scope controller
    S->>D: A migrates
    D->>D: Map three accessible pages and touch one
    C->>C: Record acknowledgement with A held
    S->>S: B attempts two accessible pages
    alt Observe-only provider
        S->>S: Read B and sample both live mappings
        S->>S: Unmap B
    else Four-page fixture guard
        S->>S: Refuse B mapping and keep its pipe read
    end
    D->>D: Read A and unmap A
```

The illustrated order places B after acknowledgement. The separately executed before-acknowledgement history moves B's attempt and settlement before that sample. The third native history closes admission and has no B task. Wrong worker roles, mismatched accounting, resumed behavior different from the original archive, one accepted mapping in violation of the enabled provider limit or a leaked region would invalidate the result.

## Scoped results

Two independent authoring, cold import and native build runs each yield six process executions. The [machine comparison](CONCURRENT-MOVABLE-MAPPING-01/evidence.json) independently reconstructs active mappings from allocation and release events and checks exact named VMA observations. All earlier pipe traces match. A's cancellation acknowledgement leaves three accessible pages with one resident page; its task releases the mapping after the matching two-byte read. In both open histories B also reads three pipe bytes, regardless of whether its mapping was allowed. In the closed history A alone executes.

| Native gate and fixture authority | Peak accessible virtual | Full virtual span with guards | Joint sampled resident | Logical copy / transport dequeue |
| --- | ---: | ---: | ---: | ---: |
| Open, observe only | 5 pages / 20 KiB | 9 pages / 36 KiB | 3 pages / 12 KiB | 5 bytes / 5 bytes |
| Open, four-page fixture authority | 3 pages / 12 KiB | 5 pages / 20 KiB | 1 page / 4 KiB | 5 bytes / 5 bytes |
| Closed, either fixture mode | 3 pages / 12 KiB | 5 pages / 20 KiB | 1 page / 4 KiB | 2 bytes / 2 bytes |

Scope trace labels A and B are fixture identities. Native thread IDs independently identify a controller, an origin and a destination in every case. The audit checks B's work on A's old source thread, A's release on its destination thread, the observed resident count and exact zero final allocation charge. It rejects a copied trace with wrong-owner thread metadata and one with a removed release. The underlying [seed 37](CONCURRENT-MOVABLE-MAPPING-01/raw-37.json) and [seed 91](CONCURRENT-MOVABLE-MAPPING-01/raw-91.json) observations preserve exact artifact identities, row orders, thread IDs and selected CPU interval endpoints. Some CPU brackets share a common start within one mapping operation. They are reported as intervals without totaling overlapping samples.

![Peak observed accessible virtual and sampled resident pages](CONCURRENT-MOVABLE-MAPPING-01/mapping-peaks.svg)

The one-page overshoot concerns only the reference accessible virtual ceiling in observe-only mode. The explicit provider guard prevents the B mapping within this scope. It still permits the previously admitted B task and its pipe read. The two private mappings account for the displayed RSS and PSS observations. The study does not establish process-wide attribution, physical use, maintained executor-wide quota, runtime-owned task-generation identity or a limit under unbounded contention. Broader c3 remains open.

## Reproduction and review

Use the prepared server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, GCC 14.2.0, CPython 3.12.14 and Linux x86-64 with a 4 KiB page size and readable self procfs. The [runner](CONCURRENT-MOVABLE-MAPPING-01/check.py) verifies the original archived inputs and the actual built subject. The [C mapping observer](CONCURRENT-MOVABLE-MAPPING-01/mapping.c) extends the exact old fixture at seven explicit callback sites. The [audit and chart generator](CONCURRENT-MOVABLE-MAPPING-01/audit.py) checks stable observations while allowing changing process and artifact identities.

```sh
study=research/runtime-and-systems/RT-26/CONCURRENT-MOVABLE-MAPPING-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH"     > "$out/raw-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/raw-37.json" "$out/raw-91.json" --svg "$out/mapping-peaks.svg" > "$out/evidence.json"
cmp "$study/evidence.json" "$out/evidence.json"
cmp "$study/mapping-peaks.svg" "$out/mapping-peaks.svg"
```

Both source replays agree on the audited result. The diagram and chart were checked against the observed states, recorded case order and measurement units. Hosted Mermaid rendering and independent human reproduction remain unverified.
