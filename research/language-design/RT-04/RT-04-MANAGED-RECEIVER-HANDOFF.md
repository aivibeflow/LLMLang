# RT-04 — A managed invariant through owned receiver handoff

The [earlier receiver study](RT-04-OWNED-RECEIVER-PROVIDERS.md) could verify individual flat receiver edits and separately run a typed owned-record handoff. It could not publish the combined contracted by-value record routes. This [Stage 5 follow-up](../../research-management/registry/stage-5.json) tests a distinct supported route. An opaque managed owner holds the record when its domain invariant is checked at admission and publication. Ordinary explicitly typed receiver calls observe, transfer and consume that same owner. The [synchronized publication study](RT-04-SYNCHRONIZED-PROVIDER-COMPOSITION.md) checks a separate threaded schedule. This experiment uses one owner and a sequential schedule.

## Candidate and observations

The compact representation stores accounts in fields `left` and `right`. The padded representation uses distinct names `incoming` and `outgoing`, reverses their declaration order and adds two unmapped fields. Both configure the source and destination roles through exact typed mappings. The invariant requires the two mapped balances to sum to 13. The backing records are copyable for staged snapshots. Ownership applies to the opaque handle around the published state.

Each provider package is published twice. The second publication opens the first immutable snapshot and replaces only the proposal implementation through an exact expected-implementation binding. The scalar provider declares a safe result and proposes 3 in version 1 or 4 in version 2. Both shared receiver projections, the typed owned forwarder and the consuming receiver retain their implementation identities across versions. The generated consumer verifies its exact selected implementation edges. The forwarded signature repeats the exact domain, record and mapping descriptor for both the parameter and the result.

```mermaid
flowchart LR
    A[Admit exact record with one owner] --> I[Read source and destination by shared receiver]
    I --> X[Stage debit only and refuse invalid sum]
    X --> P[Stage matching debit and credit and publish]
    P --> B[Read before handoff]
    B --> H[Move through exact owned forwarder]
    H --> R[Read through returned owner]
    R --> C[Consume returned owner and return source balance]
```

The invalid update leaves the original pair observable. The legal update changes the published pair before the owner moves. The forwarder returns its input directly. The native consumer then reads the revised snapshot and consumes the handle in a separate typed call. It returns nine four-bit observations in one scalar so the external ABI observer can check each value without taking ownership itself.

| Proposal revision | Initial | After refused debit | Before handoff | After handoff | Consuming result |
| --- | --- | --- | --- | --- | ---: |
| 1, debit and credit 3 | (9, 4) | (9, 4) | (6, 7) | (6, 7) | 6 |
| 2, debit and credit 4 | (9, 4) | (9, 4) | (5, 8) | (5, 8) | 5 |

Both representations match this independent arithmetic across eight native runs, covering each representation, revision and build mode once per replay. Every run also checks that an initial sum of 12 is refused.

## Effects and ownership boundaries

The receipts distinguish observable state changes from effect inference. The debit-only failure leaves both published balances unchanged. The matching edit changes both, and the shared receiver calls reveal those values at each boundary. The Toolchain verification reports give `NO_OBLIGATIONS` with empty primitive and state mutation rows for these candidates. That confines the invariant evidence to the managed runtime and the bounded native observations.

An attempted first parameter named `self` is rejected because that spelling requires an exact structure receiver. The successful route uses an ordinary parameter named `receiver` with an exact managed descriptor. Authoring rejects a write in the shared typed observer and refuses to produce an owned result with a relabeled role map. The native build refuses a consumer whose admitted handle uses the swapped mapping with E0308. Reborrowing the source variable after forwarding or reborrowing the returned variable after consumption yields E0382. The move checks occur at native build after publication of the controls.

This executes admission, mutation and ownership handoff on one opaque instance. The forwarder returns the same managed type and the terminal operation returns a scalar. A different nominal post-handoff receiver, general inferred effects, and verified by-value transfer of the originally contracted record remain open under c2. The [structure contract](../../../draft/adr/026-structure-contracts-and-invariant-verification.md) and [ownership](../../../draft/adr/052-ownership-and-memory-model.md) decisions govern the corresponding boundaries. This fixture adopts no new rule.

## Reproduction

The [preregistration](MANAGED-RECEIVER-HANDOFF-01/preregister.json), [runner](MANAGED-RECEIVER-HANDOFF-01/check.py) and [receipt](MANAGED-RECEIVER-HANDOFF-01/evidence.json) retain the exact scope, implementation and signature identities, refusal diagnostics and native witness values. The runner requires the x86-64 Linux Toolchain server built from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1 with its ordinary verifier environment, Rust 1.85.1 and CPython 3.12.14. It uses one local MCP daemon and removes each native build after observation. The optimization flags are true and false. The comparative outcomes are categorical and shown in the table. The [seed-91 replay](MANAGED-RECEIVER-HANDOFF-01/replay-91.json) agrees with seed 37 on signatures, implementation identities, refusal gates and native observations. Exact publication and executable identities are recorded per run.

```sh
study=research/language-design/RT-04/MANAGED-RECEIVER-HANDOFF-01
PYTHONDONTWRITEBYTECODE=1 PYTHONHASHSEED=37 python3 "$study/check.py" \
  > /tmp/llmlang-managed-receiver-handoff.json
```
