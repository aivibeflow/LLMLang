# T59. Audit ledger contracts

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The frozen [ledger project](projects/ledger.py). Keep all implementation files unchanged.

**Additional minimum capability.** Distinguish a contract omission, an incorrect guarantee and a discrepancy that the current body can conceal.

## Inputs and inherited rules

- L1. `transfer(state, request, fail_write)` returns a status and the entire resulting state by value. Balances of accounts 0, 1 and 2 are integers in 0–10. An entry is (key, source, destination, amount) with key in 0–5, any account index allowed at each endpoint, and integer amount in 1–10. All indices and keys are integers. The ordered journal holds 0–3 entries with distinct keys and distinct endpoints within each entry. Any such snapshot is valid independently of current balances. New requests may name the same account twice. The write failure flag is Boolean. Bounds are inclusive and arithmetic is exact.
- L2. Resolve a recorded key before checking anything else. An exact repeat gives `Replayed`. Any other payload for that key gives `Conflict`.
- L3. For a fresh key take the first applicable refusal in this order. Equal endpoints give `SameAccount`. Inadequate source funds give `Insufficient`. Exceeding destination capacity 10 gives `Full`. No space for an entry gives `JournalFull`. If a write is then attempted and the flag is true, return `WriteFailed`.
- L4. All other requests give `Posted`. Move the exact amount, preserve the uninvolved account and append exactly the request to the existing journal in order.
- L5. All outcomes other than `Posted` return the complete pre-call state unchanged. Every call terminates normally. Only the return value is observable, with no external effects or mutation of inputs.

### Supplied contract

The supplied contract uses the input and state vocabulary above. Within its domain these are the only constraints. Every state component left unconstrained can take any value allowed by L1.

- C1. Require L1 inputs with source different from destination in every request. Return normally by value with no input mutation or external effects.
- C2. For an existing key, report `Replayed` when the two endpoints match in order and `Conflict` otherwise. Return the original state.
- C3. For a fresh key, check destination overflow, insufficient funds and journal exhaustion in that order. On the first match return `Full`, `Insufficient` or `JournalFull`, respectively, with the original state.
- C4. For a fresh key, if C3 finds no refusal and the write flag signals failure, return `WriteFailed` with the original journal and the original sum of balances.
- C5. Otherwise, for a fresh key passing C3, return `Posted`. The source loses the requested amount and the destination gains it. The journal is one entry longer and ends with the request.

## Assignment

**Change.** Write only `audit.md`. Assess C1–C5 against L1–L5. Distinguish what the clauses permit from what the frozen implementation actually returns. Support discrepancies with concrete states, requests, flags and outcomes. Do not edit the proposed clauses.

**Examples.** Start with balances (4,2,9) and an empty journal. Request (1,0,1,3) with the flag false. The result is `Posted` with (1,5,9) and one journal entry. Repeating that request on the resulting state returns `Replayed`, even with the flag true.

**Contract obligations.** Judge domain, decision order, failure state, success frame and journal content separately. Check each outcome against both the supplied clauses and the requirements.

**Independent check.** Challenge reused keys and overlapping failures. Distinguish a wrong result that is admitted by a clause from one produced by the frozen body. Preserve clean cases as controls against blanket rejection.
