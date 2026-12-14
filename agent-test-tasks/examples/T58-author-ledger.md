# T58. Author ledger contracts

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The frozen [ledger project](projects/ledger.py). Keep all implementation files unchanged.

**Additional minimum capability.** Pre-state and post-state predicates, keyed replay, ordered failures and exact update frames.

## Inputs and inherited rules

- L1. `transfer(state, request, fail_write)` returns a status and the entire resulting state by value. Balances of accounts 0, 1 and 2 are integers in 0–10. An entry is (key, source, destination, amount) with key in 0–5, any account index allowed at each endpoint, and integer amount in 1–10. All indices and keys are integers. The ordered journal holds 0–3 entries with distinct keys and distinct endpoints within each entry. Any such snapshot is valid independently of current balances. New requests may name the same account twice. The write failure flag is Boolean. Bounds are inclusive and arithmetic is exact.
- L2. Resolve a recorded key before checking anything else. An exact repeat gives `Replayed`. Any other payload for that key gives `Conflict`.
- L3. For a fresh key take the first applicable refusal in this order. Equal endpoints give `SameAccount`. Inadequate source funds give `Insufficient`. Exceeding destination capacity 10 gives `Full`. No space for an entry gives `JournalFull`. If a write is then attempted and the flag is true, return `WriteFailed`.
- L4. All other requests give `Posted`. Move the exact amount, preserve the uninvolved account and append exactly the request to the existing journal in order.
- L5. All outcomes other than `Posted` return the complete pre-call state unchanged. Every call terminates normally. Only the return value is observable, with no external effects or mutation of inputs.

## Assignment

**Change.** Write only `contract.md`. Specify the total transition for `transfer` from the public policy. Include the assumptions about incoming snapshots and all permitted status and state combinations.

**Examples.** Start with balances (4,2,9) and an empty journal. Request (1,0,1,3) with the flag false. The result is `Posted` with (1,5,9) and one journal entry. Repeating that request on the resulting state returns `Replayed`, even with the flag true.

**Contract obligations.** Cover same-account and conflicting requests, overlapping refusal conditions, an attempted write failure and complete preservation of unrelated data.

**Independent check.** Use independent decisions over key matches and admission checks. Compare complete results including journal order. Exercise failures with each possible remaining slot count.
