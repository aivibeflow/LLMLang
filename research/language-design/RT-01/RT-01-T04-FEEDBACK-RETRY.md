# T04 diagnostic delivery and repair on the same workspace

- **Registry study** `contract-feedback-trials`, criteria c2 and c3
- **Research item** RT-01 / T04-FEEDBACK-RETRY-01
- **Status** Bounded machine replay
- **Evidence type** Actual MCP authoring and verification, with independent native observations
- **Decision status** Exploratory

## Question and comparisons

Can a trial freeze the first complete helper revision before verification, return an ordinary diagnostic only to the designated actor path, and then verify an in-place edit under the same contract? The [first T04 qualification](RT-01-T04-NATIVE-QUALIFICATION.md) compared independently authored helper variants. The [accounting rehearsal](RT-01-CONTRACT-STUDY-HARNESS.md) used synthetic events. This pilot combines actual refusal, guarded retry, publication and native checks. The [preregistered protocol](T04-FEEDBACK-RETRY-01/protocol.json) fixes the comparison, falsifiers and independent oracle. The source checkout is pinned separately from the historical tool binary in the [baseline](T04-FEEDBACK-RETRY-01/baseline).

The workload uses two published, deliberately wrong bodies for the [T04 rebate helper](../../../agent-test-tasks/examples/T04-capped-member-discount.md). The early-cap body returns 250 instead of 249 at member gross 2,999 cents. The rounding body rounds up where the rule calls for floor. In each exact pair, both actors start with the same body and frozen contract. The withheld path retains the initial verifier result in the organizer record and runs no repair. The disclosed path passes the verifier's result to a deterministic repair function, which selects a single registered source replacement using the observed witness. A third workspace for each body uses the same input domain and a frozen range-only contract. Its exact defect witness is replayed in a real native artifact produced under that weak contract. The weak-contract result also permits zero at member gross 2,999 even though the independently specified answer is 249.

```mermaid
flowchart TD
  S["Authoring applies the seeded helper and freezes its revision"] --> V["Organizer verifies the exact revision"]
  V --> B["Exact report withheld from actor path"]
  V --> C["Exact source witness disclosed to deterministic repair"]
  V --> W["Range-only contract passes and body is built"]
  C --> E["One guarded edit puts, binds and retires the old body"]
  E --> R["Retry exact verification, commit and native build"]
  R --> O["Judge native outputs against independent interval oracle"]
  W --> O
  B --> F["Exact initial publication stays refused"]
```

The first complete revision and content identities are read through ordinary workspace resources before running verification. On refusal, the runner verifies that the revision remains current and has no snapshot. The guarded retry keeps the original contract and interface hashes, checks the predecessor's content hash, binds the replacement, and deletes the obsolete function row in the same change set. A [predeclared added control](T04-FEEDBACK-RETRY-01/retirement-control.json), prompted by the initial rebinding-only attempt, checks the effect of leaving the old candidate in the same workspace. The judge compares the emitted C-callable helper with the existing independent interval oracle for every declared gross amount and membership pair.

## Results

| Machine path | Initial verifier detections | Initial escapes | Initial inconclusive | Confirmed repairs per disclosed defect |
| --- | ---: | ---: | ---: | ---: |
| Withheld exact | 2/2 by organizer | 0/2 | 0/2 | Not applicable |
| Disclosed exact | 2/2 | 0/2 | 0/2 | 2/2 |
| Disclosed range only | 0/2 | 2/2 | 0/2 | Not applicable |

Both exact mutant commits were refused before repair in each matched branch. On each disclosed retry the real API recorded one `apply_change_set`, one `verify_workspace`, one `commit_workspace` and one `build_package`. The edit changed one implementation and retained the exact contract and interface. In the rebinding-only control the workspace retained the old body and the verifier still rejected it with the same source-confirmed early-cap witness. The guarded edit which also removed that obsolete body passed. These counts describe one deterministic retry procedure and exclude inspection, initial checks, failed exploratory setup and participant effort.

| Seed | Range-only native helper mismatches | Repaired exact native helper mismatches | Previously passing inputs regressed |
| --- | ---: | ---: | ---: |
| Early cap | 1/80,002 | 0/80,002 | 0/80,001 |
| Rounding | 1,398/80,002 | 0/80,002 | 0/78,604 |

The six projected public quote examples agreed with the oracle even on each weak-contract artifact. A projection computes net cents from the native helper output in the judge. It supplies no separate native quote compilation evidence. Mutation scores for this panel are 2/2 under the exact contract and 0/2 under the range-only contract. Each seeded body counts once. Repeated or shared diagnostic witnesses do not create additional mutations.

## Scope and reproducibility

This experiment gives bounded executable evidence for criteria c2 and c3. The exact branches are machine analogues of B and C. The range-only branch is an escape control for a frozen weak contract. It does not exercise authored contract formation, separate authoring roles, the maintenance comparison or natural defect rates. The organizer process owns both the private and returned diagnostic values. It tests the boundary in this runner and supplies no independent agent isolation or service permission evidence. There are zero human or model trials. Repair costs are recorded in tool actions. Monetary cost and comparative time remain unmeasured. The six-arm trial and its full metrics remain open.

The [runner](T04-FEEDBACK-RETRY-01/check.py), [canonical bodies](T04-FEEDBACK-RETRY-01/bodies.json) and [archived evidence](T04-FEEDBACK-RETRY-01/evidence.json) retain the input, verification, result and tool identities. Use the historical `llmlang-server` with SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, Python 3.12.14, rustc 1.85.1, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. The optional comparison tools require the same local paths and linked dependencies used by the [native qualification](RT-01-T04-NATIVE-QUALIFICATION.md). The runner uses disposable workspace and server state. Hash seeds 37 and 91 produced matching receipts after removing the per-run snapshot IDs and the hashes of the four resulting native libraries. The independent score audit recomputed all tabulated counts.

```sh
d=research/language-design/RT-01/T04-FEEDBACK-RETRY-01
PYTHONHASHSEED=37 python3 -B "$d/check.py" "$LLMLANG_SERVER" > first.json
PYTHONHASHSEED=91 python3 -B "$d/check.py" "$LLMLANG_SERVER" > second.json
python3 -B "$d/audit.py" "$d/evidence.json" first.json second.json
```
