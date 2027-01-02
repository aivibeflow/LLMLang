# RT-19 — Rebuild each SPG archive envelope from a pinned Git replica

**Study** `replica-object-recovery`, criterion `c2`. **LLMLang baseline** `bd7f6cf381af991ed3a581e63bd2b18b12bad3f0`.

[PLAN §4.1](../../../PLAN.md#41-semantic-object-storage) asks whether candidate SPG object envelopes can rebuild an exact replica from Git after interruptions. The [two-repository experiment](RT-19-TWO-REMOTE-PUBLICATION-2026-11-25.md) checks delivery of Git refs and witnesses. The [RT-12 graph follower](../../packages-and-ecosystem/RT-12/RT-12-GRAPH-REPLICA-RECOVERY-2026-11-25.md) checks local file staging and revision selection for a small graph bundle. The [RT-05 archive comparison](../../semantic-representation/RT-05/RT-05-SPG-OBJECT-GRANULARITY-2026-11-24.md) provides three SPG storage envelopes and a typed restorer. This experiment combines those implemented surfaces on two exact, typed Git snapshots. [Preregistered scope](REPLICA-ENVELOPE-RECOVERY-01/scope.md) · [Fixture pins and oracle](REPLICA-ENVELOPE-RECOVERY-01/fixture.json)

## Reconstruction boundary

The source is a disposable bare repository serving a single tracked canonical graph file at baseline commit `c63af2b9cb28764d3f557bacecb88d60b55a543f` and its successor `41b25efdd44c3471d50a0a452a80a1f1508be91b`. Each Git commit and blob is pinned. A local replica fetches the exact successor into a tracking ref. The storage experiment imports those bytes into the maintained typed SPG, encodes one archive profile, stages its addressed files, reconstructs and checks the result against the source bytes, and selects its revision in SQLite. The revision binds its archive root, complete object inventory and predecessor. The pinned source premise comes from the fixture. Authenticated release and writer authority remain untested.

~~~mermaid
flowchart LR
    U["Bare upstream with pinned graph version"] --> F["Fetch and compare exact Git tracking ref"]
    F --> G["Read the pinned graph blob from local Git"]
    G --> A["Encode snapshot, value, or expression archive"]
    A --> W["Stage exact object files"]
    W --> C["Read back, restore, compare to pinned graph"]
    C --> S["Commit the selected revision in SQLite"]
    F -. "transport unavailable or stale" .-> O["Preserve old selection"]
    W -. "child exits during private write" .-> O
    S -. "child exits before SQL commit" .-> O
    G --> D["Fresh process can rebuild an empty derived store offline"]
~~~

The whole-snapshot profile uses one physical object. The per-value profile stores a manifest and separately addressed SPG value blobs. The expression profile also shares ordered expression subtrees. The archive root identifies the profile's physical layout. The reconstructed SPG root identifies the typed selections. Git object IDs remain separate. The selected historical graph may stay readable when preparation leaves additional valid but unselected files in the store. This follows the authoritative Git and derived storage roles in [ADR-014](../../../draft/adr/014-git-semantic-merge.md). These physical layouts leave identity-wire and digest-suite choices open.

## Findings and controls

| Storage envelope | Addressed files per exact source | Named files after partial private write | Named files after exit before SQL commit | Semantic objects recovered per source |
| --- | ---: | ---: | ---: | ---: |
| Whole snapshot | 1 | 1 | 2 | 18 |
| Per-value | 19 | 19 | 21 | 18 |
| With expression blobs | 43 | 43 | 45 | 18 |

In each profile, one child exited after writing and syncing half of the new root to a private temporary file. No addressed files changed. A second child staged every needed file, updated the SQLite selection inside a transaction and exited before committing it. The old selection reopened and remained exactly readable after both exits. A retry selected the successor in every case. Repeating its request returned the same selected revision. The measured physical counts include the prior graph's files and exclude the private partial file.

The experiment also disabled the native local Git file endpoint once per profile. Git fetch returned status 128. The tracking ref and SQLite selection remained at the baseline, and the successor object was absent from that replica's Git database. An available transport that advertised the old ref returned success from Git fetch and was independently refused against the requested successor pin. After the authoritative fixture ref returned to the exact successor, all three profiles caught up. The runner then dropped every derived file and the selection database, disabled the transport again and launched a fresh process. Each process reconstructed the exact current archive inventory and selected the same revision from the already fetched Git objects.

Missing and corrupted archive objects made selected reads fail in all three profiles. The damaged object was the root for the whole snapshot and an inner value or expression for the split profiles. Exact Git regeneration repaired the same selected revision in every case. The selector identity stayed fixed during refusal. The test distinguishes a recorded selection from a successfully reconstructed read.

The independent oracle declares that direct callers keep the left and right providers while the operation-bound caller changes from left to right. On inputs −2, 0 and 5, callers using left return the input plus 16 and callers using right return the input plus 27. Each result emits `first` followed by `last`. The runner explicitly checks the three typed references, the operation-binding dependencies and the observations in both revisions. All profiles reconstruct the same complete typed object inventory and source bytes. Only the `binding:provider` slot changes. The oracle derives those answers from the fixture declarations and uses the maintained interpreter as the system under test. Exact direct and rebound references illustrate the binding distinction in [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md).

## Scope and implications

All three maintained storage profiles satisfy the scoped criterion. The whole snapshot has the smallest physical inventory here. The split forms reuse most addressable files across this rebind and have more files to validate. These are structural counts from one closed scalar SPG fixture. Latency, throughput, storage amplification and concurrency remain separate measurements. Keeping the source in an exact local Git clone permits offline reconstruction of the already fetched revision. A replica missing that commit remains dependent on source availability. The fixture supports retaining the source commit and checking the local read against exact bytes before promotion.

Physical power loss is untested. The child exits leave the kernel and storage running. Persistence under abrupt host restart, filesystem journal ordering, controller and device write caches, write barriers, torn sectors and directory metadata durability need crash or device evidence. Cross-host packet loss, partitions after partial message delivery, authenticated remote selection, simultaneous writers, quorum, permanent loss of the pinned source and concurrent garbage collection are outside this rehearsal. The experiment leaves production replica implementation and policy open.

## Reproduce

CPython 3.12.14, Git 2.56.1, SQLite 3.53.1, Linux x86-64. The [runner](REPLICA-ENVELOPE-RECOVERY-01/run.py) checks the maintained input sources against the pinned Git blob identities. It creates disposable Git and SQLite repositories and uses only local Git file transport. The [ledger](REPLICA-ENVELOPE-RECOVERY-01/evidence.json) contains exact roots, address inventories, selected revisions, observed refs, case outcomes and independent oracle observations. Seeds 37 and 91 produce byte-identical ledgers. The diagram was checked against the observed actions. GitHub rendering was unverified.

~~~sh
study=research/toolchain-and-collaboration/RT-19/REPLICA-ENVELOPE-RECOVERY-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" > /tmp/llmlang-replica-envelope-recovery.json
cmp "$study/evidence.json" /tmp/llmlang-replica-envelope-recovery.json
~~~
