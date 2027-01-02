# T08 sealed preflight for five order-lifecycle changes

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T08-SEALED-ORDER-01
- **Status** Organizer-side native calibration, partial criterion evidence
- **Baseline** `010724e976153ef454fc5ba687a252983eac7222`
- **Evidence** Native provider execution, host order histories, and an independent order-map oracle
- **Decision status** Exploratory

## Question and scope

Can the five [T08 variant axes](../../../agent-test-tasks/VARIANTS.md) be distinguished through actual native stock transfers and verified pricing while preserving the unchanged order rules? The [public T08 study](RT-01-T08-ORDER-COMPOSITION.md) examined 5,936 reachable states in a complete two-product stock grid with totals zero through three and two order IDs. This experiment selects a private cohort outside that initial stock grid and runs whole command histories, starting from initialized stock rather than seeding intermediate order maps. The [T08 brief](../../../agent-test-tasks/examples/T08-order-lifecycle.md) continues to govern the shared domains and unchanged transitions. The [preregistration](T08-SEALED-ORDER-01/protocol.json) fixes the study and its falsifiers. The measured manifest was committed by salted hashes before native execution.

| Changed rule | Distinguishing observation |
| --- | --- |
| Cancellation window | A held order still cancels at the age limit. A later cancellation returns an expiry refusal and keeps the order held for a subsequent action. |
| Terminal reply | Repeating the matching terminal action returns its replay tag and original quote. The opposite action still returns closed. |
| Duplicate priority | An existing ID with insufficient stock returns shortage before duplicate, without transferring stock or changing the record. Sufficient stock preserves duplicate behavior. |
| Cancelled ID reuse | A successful reuse creates a new generation and quote. A shortage preserves the old cancelled order, and a shipped ID still refuses reuse. |
| Shipping restriction | An oversized held order is refused without a stock transfer. A shipment at the specified limit succeeds. |

A record in the order map has one current generation. The trace observes the old cancelled record before replacement and the new quote after success. It makes no durable archive or receipt store claim.

## Method

For each axis, one case starts with no orders. Its paired case creates an actual cancelled order and an actual shipped order through the composed native providers before enabling the changed rule. This tests the rule on different histories, including the original pre-change quote, without introducing a fixture-only state constructor. The Rust candidate increments the native stock state via T07 and computes each accepted reservation quote via the compiled T05 checkout. The replay checks the public stock, pricing, and checkout identities and the exact verified checkout-to-pricing call against the earlier receipt. The host lifecycle candidate is a Rust test subject with no LLMLang state proof.

The independent oracle uses a separate order map to derive both stock triples from original totals and active held or shipped records. It calculates the quote from independent price arithmetic. Each full snapshot includes all 16 bounded order slots and their phase, product, quantity, membership, original quote, creation tick, and generation. The omitted-policy build runs the same command histories and native dependencies under the inherited rule. The audit checks that the reference and the omission variant each match their separately specified behavior, including unchanged states on all refusals and replays.

```mermaid
flowchart LR
  E["Native stock initializes with no orders"] --> P["Run actual base-rule starter commands"]
  P --> C["Activate the assigned change or leave it omitted"]
  C --> H["Host lifecycle calls native stock and verified checkout"]
  H --> A["Capture full snapshot after every command"]
  P --> O["Independent order-map and quote oracle"]
  C --> O
  O --> J["Compare outcomes, stock and each order slot"]
  A --> J
```

## Results

| Observable | Result |
| --- | ---: |
| Distinct held cases and omission controls distinguished | 10/10 |
| Actual mixed terminal histories | 5 |
| Inherited prefix commands and changed-stage commands | 20 and 54 |
| Rows per candidate and optimization setting | 74 |
| Reference mismatches at O0 and O3 | 0/74 each |
| Reference order and stock frames preserved on refusals or replay | 20 |
| Original quote and other fields preserved on successful terminal transitions | 26 |

The detailed [aggregate audit](T08-SEALED-ORDER-01/organizer-audit.json) and [public commitment ledger](T08-SEALED-ORDER-01/private-commitments.json) separate trial coverage from repetitions. Two private hash-seed runs produced byte-identical observation files. The two backend optimization settings and corresponding host optimization levels produced the same full rows. Those replays all use the same ten cases. Exact checkout verification confirms its declared provider-call contract. The order and stock composition results are bounded executable observations.

## Completion and custody

Criterion c2 has ten prepared and preflighted held development cases for T08. The declared changes and command histories differ from the public study. Both initial product totals also fall outside its entire stock grid. Criterion c3 has actual starter, reference and omission executions, with an independent oracle and a matched checkout proof. Both criteria remain open for the larger roster. This study made no proof-backed lifecycle admission, separate external review, durable restricted escrow, participant or confirmation-trial claim.

The manifest and its commitment openings were stored in a temporary mode-`0700` organizer directory outside repository and participant workspaces, with mode-`0600` records. The public ledger contains only random case IDs and salted hashes. The workspace lifetime limits retention. An earlier plumbing pilot is excluded from the counts. The measurements use the separate frozen cohort and publication records contain no openings or per-case observations.

The [runner](T08-SEALED-ORDER-01/check.py), [native caller](T08-SEALED-ORDER-01/drive.rs) and [independent audit](T08-SEALED-ORDER-01/audit.py) pin the replay inputs. Use the historical Toolchain built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14, rustc 1.85.1, Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419 on Linux x86-64. An authorized custodian can rerun the opening checks in fresh restricted storage containing the original manifest and frozen commitment ledger.

```sh
study=research/language-design/RT-01/T08-SEALED-ORDER-01
python3 -B "$study/audit.py"
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
