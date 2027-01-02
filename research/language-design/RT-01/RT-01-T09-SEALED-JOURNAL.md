# T09 sealed preflight for five journal changes

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T09-SEALED-JOURNAL-01
- **Baseline** `4139b8bb9990b3cca1e070e4db15549f38045236`
- **Status** Organizer-side native behavioral calibration, partial criterion evidence
- **Decision status** Exploratory

## Question and scope

Can each [T09 variant axis](../../../agent-test-tasks/VARIANTS.md) be distinguished in a real retry history while preserving immutable first replies and preventing unintended domain execution? The [public T09 calibration](RT-01-T09-IDEMPOTENT-COMPOSITION.md) ran 265 traces on the public stock example and distinguished four faults in the base journal. This follow-up activates one changed rule at a time, crosses each rule with a prior exact success or failure replay, and preserves both the unmodified public evaluation and the [base task](../../../agent-test-tasks/examples/T09-idempotent-commands.md). Both initial stocks in the sealed corpus lie outside the complete public T08 stock grid and also outside the single T09 stock fixture. The [protocol](T09-SEALED-JOURNAL-01/protocol.json) was registered before execution. The selected private case commitments were frozen before the native runs.

| Axis | Distinguishing behavior |
| --- | --- |
| Key scope | The same numeric key under a different client denotes a fresh request. An exact replay by the original client keeps the first reply. |
| Rejection caching | A first stock shortage leaves the key unused. The same request can succeed after cancellation releases stock. A completed missing-order reply still caches. |
| Payload equivalence | A correlation label can change without changing the retry result. Changing a semantic command operand still causes conflict. The first full envelope remains stored. |
| Retry counter | An exact cached read increments its separate count without executing T08. A conflicting request leaves the counter and saved envelope unchanged. |
| Journal key rollover | Advancing the active generation allows a numeric key to run again in the new generation. The archived generation still replays its first reply, and an unseen archived key is refused. The faulty control also advances the generation but aliases the old and new entries. |

## Method

The host [journal subject](T09-SEALED-JOURNAL-01/journal.py) maintains the active generation and original entries. The [runner](T09-SEALED-JOURNAL-01/check.py) calls the exact public T08 domain executable only when the subject chooses a fresh domain action. That executable uses the compiled T07 stock package and the verified T05 checkout with the earlier exact pricing dependency and caller pins. Both the first success and the first failure actually take this route in their corresponding starter. The second submission uses the saved reply without calling the domain.

The independent [oracle](T09-SEALED-JOURNAL-01/oracle.py) reconstructs each prefix from a list of admitted entries and replay observations. It applies the existing independent pure order-model transition and derives stock from the resulting order records. It compares the complete reply, invocation flag, both stock triples, both order records, active generation, original journal envelopes and replay counters. It models each omission separately and reconciles both candidate histories with those expectations.

```mermaid
flowchart TD
  H["Submit envelope or advance generation"] --> J["Host journal selects cached read, conflict, or a new action"]
  J -->|New action| D["Call the pinned native T08 domain once"]
  J -->|Cached or refused| S["Observe reply without a domain call"]
  D --> S
  H --> O["Reconstruct the whole prefix from independent journal events"]
  O --> C["Compare replies, journal, orders, stock and call boundary"]
  S --> C
```

## Results

| Observable | Result per candidate and native optimization setting |
| --- | ---: |
| Exact prior success and failure starters | 5 each |
| Submissions and explicit generation advances | 65 |
| Reference mismatches against whole-history oracle | 0/65 |
| Omitted-policy controls distinguished | 10/10 |
| Native domain invocations | 25 reference, 19 omissions |
| Reference states preserved without a domain call | 40 |
| Reference conflict or expiry outcomes preserving journal | 8 |
| Exact reads incrementing the registered retry counter | 6 |

The reference and the omission variants had identical observations between their corresponding native O0 and O3 dependency builds. Both private runs also produced byte-identical records across hash seeds. The [aggregate audit](T09-SEALED-JOURNAL-01/organizer-audit.json) retains counts, dependency dispositions and runner identities. The different invocation counts show how the selected faults affect when the domain is called. The counts do not measure latency, operational cost or participant behavior. The verified checkout proof covers its exact native pricing call and contract. The journal and generation behavior have finite executable evidence.

## Completion and custody

Criteria c2 and c3 now have a ten-case organizer calibration for T09, with a real starter and distinguishing native control for every cell. Separate external review, durable restricted custody, remaining assignments, and any proof-backed or scored trial admission remain open. The in-memory changes establish no crash recovery, storage durability, client authentication, distributed replay, concurrent publication or state theorem. The scratch organizer directory is outside both the checkout and participant workspaces, with mode `0700` and private records at mode `0600`. Its lifetime is that of the current executor. The [public receipt](T09-SEALED-JOURNAL-01/private-commitments.json) contains only salted hashes and random identifiers. The scope names do not identify individual cases.

The [audit](T09-SEALED-JOURNAL-01/audit.py) checks public roster and ancestry without access to openings. An authorized custodian can run the full audit with the original frozen manifest and commitments. Use CPython 3.12.14, rustc 1.85.1, Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419 with the pinned historical LLMLang binary on Linux x86-64.

```sh
study=research/language-design/RT-01/T09-SEALED-JOURNAL-01
python3 -B "$study/audit.py"
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
