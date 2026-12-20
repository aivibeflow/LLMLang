# T07 sealed preflight for five stock-ledger changes

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T07-SEALED-STOCK-01
- **Status** Organizer-side native calibration
- **Evidence** Native behavior, independently checked state histories and a separate verifier refusal
- **Decision status** Exploratory

## Scope and question

Can each published T07 policy axis be distinguished under both stock histories, while preserving exact transfer, refusal and observation rules? The [public T07 fixture](RT-01-T07-NATIVE-STOCK-LEDGER.md) exhausts the base one-step stock domain. New commands or quantities cannot by themselves supply disjoint evidence against that exhaustive domain. This experiment varies the policy and history specified in the [sealed-variant matrix](../../../agent-test-tasks/VARIANTS.md), and preserves the [original T07 rules](../../../agent-test-tasks/examples/T07-stock-ledger.md) except for the changed portion in each variant. The [baseline](T07-SEALED-STOCK-01/baseline) and [protocol](T07-SEALED-STOCK-01/protocol.json) were frozen before measurement.

| Policy axis | Behavior judged in the changed workload |
| --- | --- |
| Minimum reserve | A hold that would leave too few units available is refused and preserves the snapshot. |
| Lot size | A hold must be a multiple of the stated lot while sufficient stock is available. |
| Backorder bound | A short hold can add the independent unmet amount to a bounded pending counter. It leaves physical stock unchanged. |
| Release limit | One release may move at most the applicable limit from held to available. |
| Sale constraint | A sale may proceed only if cumulative sold stock stays within the applicable cap. |

Physical source insufficiency is judged first. Applicable extra refusal rules preserve both physical stock and pending state. The backorder model tracks the sum of admitted shortfalls. It has no request identity, queue or fulfillment transition. Each selected scenario has ordinary success, shortage or policy rejection, and one result distinguishable from the control implementation.

## Method

Start the compiled reference at a stock initializer without a configured policy. The no-hold path enables the new rule directly. The preexisting-hold path first calls the actual native hold operation under the base rule and observes held stock, then enables the new rule. For each command the driver records the result tag, available, held, sold, original total, pending amount and unchanged selected rule metadata. The same command sequence executes against a native control that keeps ordinary transfers and omits the new policy. All inputs and trace rows stay in restricted organizer storage. The independent checker uses distinct physical stock unit identities to reconstruct transfers and separate slots to account for pending demand.

```mermaid
flowchart LR
  A["Initialize original native stock"] --> B{"Selected prior history"}
  B -->|No hold| C["Activate the chosen policy"]
  B -->|Real base-rule hold| C
  C --> R["Replay changed policy with native reference"]
  C --> M["Replay same commands with policy omitted"]
  R --> O["Compare each outcome and snapshot with independent stock-unit oracle"]
  M --> O
  O --> P["Publish aggregate checks and salted commitments"]
```

The [native checker](T07-SEALED-STOCK-01/check.py) authors the functions over an exclusive receiver through the maintained Toolchain, reads back the exact operation bodies and links the generated library to a separate [Rust caller](T07-SEALED-STOCK-01/drive.rs). A second independent path reconstructs expected rows from the [token oracle](T07-SEALED-STOCK-01/oracle.py). The checker also reruns the public invariant-bearing parent through the normal publication gate. This separately measures the formal capability boundary for the original assignment.

## Result

The [organizer audit](T07-SEALED-STOCK-01/organizer-audit.json) lists the step counts. All ten cases matched the independent reference at both optimization settings. Every native omission control diverged from the reference at its policy witness and matched the independent model of omitted behavior. Every case began from the intended actual starter history. Each reference or omission path produced 69 rows per optimization, comprising 54 post-activation commands, 10 policy activations and five actual prior holds. The reference kept the complete frame on all 18 refusals and recorded two pending admissions separately. The two private runs matched byte for byte. Repeated builds and optimization settings exercise the same frozen cases and do not increase the roster.

The two behavioral subjects reported `NO_OBLIGATIONS`. The invariant-bearing original T07 public fixture reported `UNSUPPORTED` for the three state operations and ordinary publication returned `VerificationFailed`. The unchanged parent study retains its exhaustive concrete comparison. That result and the new policy traces supply separate executable evidence. Proof-grade acceptance of the changed contracts remains open.

| Criterion | Bounded evidence | Remaining work |
| --- | --- | --- |
| c2 · disjoint calibration and sealed variants | Ten restricted changed-rule cases, one per matrix cell, with no use of organizer answers and no arbitrary stock-coordinate disjointness claim | Durable restricted custody, independent reviewer approval and remaining tasks |
| c3 · starter and reference review before admission | Native preexisting holds, full reference and omission traces, and an independent executable oracle | Required state proofs, reviewer approval and any authorized confirmation trial |

## Custody and reproduction

The [public commitment ledger](T07-SEALED-STOCK-01/private-commitments.json) holds random identifiers and SHA-256 commitments to complete case records with separate random 256-bit salts. Public files contain no case parameters, commands, outcomes by case, salts or opening records. The isolated organizer directory has mode `0700` and private manifests and observations have mode `0600`. The directory is outside repository and participant workspaces. Its lifetime is that of the current temporary executor. Durable restricted storage and participant access have not been arranged.

The public audit verifies the roster structure and rechecks the parent ancestry without opening cases. An authorized custodian can rerun the native checker and independent audit with the same frozen manifest. Use the historical binary from Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, pinned in the protocol and aggregate, with CPython 3.12.14 and Rust 1.85.1 on Linux x86-64. The parent invariant check also uses the pinned Boogie 3.5.5 and Z3 4.13.3 verifier environment. The labels target fresh observation filenames. Organizer command output and artifacts remain in restricted custody.

```sh
study=research/language-design/RT-01/T07-SEALED-STOCK-01
python3 -B "$study/audit.py"
# Authorized organizer, fresh restricted replay workspace with the frozen manifest
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
