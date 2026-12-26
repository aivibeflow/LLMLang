# T14 sealed preflight for rolling pricing changes

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T14-SEALED-CUTOVER-01
- **Baseline** `abe59a4337b5f74b201cf258f281e918725f1fc1`
- **Status** Organizer-side activation calibration, partial criterion evidence

## Scope

Can five [registered T14 changes](../../../agent-test-tasks/VARIANTS.md) remain observable through a clean or interrupted activation without changing historical requests or orders? The [public T14 study](RT-01-T14-POLICY-CUTOVER.md) verifies an ordinary pricing replacement and replays one frozen old image. This experiment retains the [inherited activation and historical rules](../../../agent-test-tasks/examples/T14-rolling-policy-change.md), starts each case with a private old-format image made by actual old-policy commands, and tests one changed rule per case. The [preregistered protocol](T14-SEALED-CUTOVER-01/protocol.json) fixes the ten cells, controls and falsifiers. Both initial stock quantities lie outside the corresponding public image.

| Changed rule | Exact comparison |
| --- | --- |
| Fee schedule | The new checkout adds a fixed service charge with an updated result contract while using the exact public replacement rebate provider. Existing quotes remain frozen. |
| Membership rule | The member divisor changes. The exact native provider retains the cap and maximum-of-two-offers rule, and the verified checkout uses its new pin. |
| Eligibility cutoff | The new ordinary-offer threshold changes without changing its amount or the member formula. |
| Policy tag mapping | The schema assigns declared distinct visible tags to historical and new orders. Active generations remain the internal values 1 and 2. |
| Migration fallback | A host validation refusal after staging leaves the old generation runnable and able to accept a fresh old quote. The paused-control process safely refuses that request. Both subsequently reach ordinary activation. |

The checkout fee, member divisor and threshold change are authored with [canonical body templates](T14-SEALED-CUTOVER-01/bodies.json) populated in organizer storage. The [policy runner](T14-SEALED-CUTOVER-01/policy.py) checks old public identities, rejects explicit stale old pins under edition 2, and verifies each new checkout with its exact rebate implementation and required contract before publication. The verified contracts cover provider and scalar caller behavior. Visible policy tags and fallback are host migration choices.

## Method and results

The SQLite [worker](T14-SEALED-CUTOVER-01/worker.py) creates an actual old successful hold, an old expired order with a sequenced event, and an old rejected request. A pause refuses new work, and an admitted-count gate refuses migration until the host declares a drain. Under an interrupted cutover, the worker exits once after staging the new column and active pointer before commit, then exits a separate process after the complete activation commits. Both times an independent reader reopens twice. Work after successful activation uses the ELF for the new generation. Old requests use stored replies without a new checkout call. A subsequent logical advance expires the older hold and preserves its stored quote and deadline.

```mermaid
flowchart LR
    A["Generate old image through selected old native checkout"] --> B["Pause and logically drain"]
    B --> C["Stage tag schema and generation together"]
    C --> D["Exit before commit: intact old generation"]
    C --> F["Commit and exit after commit: complete new generation"]
    C --> E["Validation refusal: reopen old service in fallback case"]
    E --> B
    F --> G["Reopen, repeat activation and compare frozen history"]
    G --> H["Replay historical decisions and price new work with actual selected caller"]
```

The [independent price and state model](T14-SEALED-CUTOVER-01/oracle.py) derives each native quotation from gross, membership, eligibility and fee parameters. It independently tracks holdings, expiries, journal, tags, pause and active generation. The [audit](T14-SEALED-CUTOVER-01/audit.py) checks the complete images and actual caller selections, and compares every selected policy with the route using the original public rule.

| Observable | Count per checked profile |
| --- | ---: |
| Sealed changed-rule cases, all controls distinguished | 10 |
| Clean activations | 5 |
| Precommit exits and postcommit exits | 5 each |
| Repeated activations with unchanged state | 10 |
| Historical success and rejection replays after activation | 20 |
| Fresh native new-generation quotes and post-activation expiries | 10 each |
| Fresh old-generation service operations after validation refusal | 2 |

The two checked profiles pair O0 with incremental publication and O3 with fresh imports. Exact pins and observable lifecycle results agree. Fresh artifact and snapshot digests are per-profile and remain in restricted receipts. This comparison does not independently vary each build factor. The sanitized [aggregate audit](T14-SEALED-CUTOVER-01/organizer-audit.json) binds the source, SQLite and tool versions. Logical drain checks the host counter under a controlled pause. No concurrent draining, wall-clock outage bound, power-loss recovery or independent schema proof is established.

## Custody and completion

Criteria c2 and c3 have ten held development cases with real native price calls, exact source verification, ordinary activation, and an independently checked outcome for each omission. The broader roster, external independent review, durable organizer archival and any authorized confirmation runs remain open. The [commitment ledger](T14-SEALED-CUTOVER-01/private-commitments.json) contains only salted hashes and random identifiers. Private manifests, materialized policy authoring text, SQLite histories, and exact observations are confined to mode-`0700` temporary organizer custody with mode-`0600` records. The current executor bounds retention, and no participant had access.

Use the [runner](T14-SEALED-CUTOVER-01/check.py) with the historical Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14, Rust 1.85.1, SQLite 3.53.1, Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419 on Linux x86-64. The public ancestry audit needs no case openings. An authorized custodian with the frozen manifest and commitments can rerun in fresh restricted storage.

```sh
study=research/language-design/RT-01/T14-SEALED-CUTOVER-01
python3 -B "$study/audit.py"
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
