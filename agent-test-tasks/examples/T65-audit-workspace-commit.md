# T65. Audit workspace commit

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The read-only [workspace service](projects/commit.py) has two editors, one published application and one provider. Its Python records model a single atomic call.

**Additional minimum capability.** Conditional state transitions, exact evidence identities, failure precedence and frame conditions.

## Inputs and inherited rules

- R1. The application history contains at least one snapshot ID. Only its last entry is active. The provider has one active pin (binding version, snapshot ID). Replacing a provider can change either field independently. Each workspace 0 or 1 has one current edit (nonnegative revision, candidate ID). All IDs and versions are nonempty strings compared by value. Publishing the same ID again is allowed.
- R2. The caller selects either workspace and supplies an expected application base ID and optionally a receipt. A receipt records an editor, the application base, the exact edit and provider pin seen during verification, and a verdict of `Pass`, `Fail` or `Unknown`. Treat receipts as authentic. Every combination of these values is in scope, including stale data.
- R3. At commit, a base different from the active application ID takes priority and gives `Conflict`. Otherwise an absent receipt or any verdict other than `Pass` gives `Unverified`.
- R4. Next, any mismatch in receipt workspace, base, either edit field or either provider field gives `Stale`. No failure may change any field, even when the candidate would be safe to publish.
- R5. In every remaining case return `Published` and append exactly the selected candidate ID to the application history. Preserve the prefix, both edits and the provider pin. Each call terminates in one indivisible transition with no other effects.

### Supplied contract

- C1. Use the records and domains in R1–R2. Require a present receipt for every call.
- C2. When the expected base differs from the active application ID, return `Conflict`. Otherwise if the verdict is not `Pass`, return `Unverified`.
- C3. For the remaining calls, return `Stale` exactly when the receipt and current request disagree on workspace, base, candidate ID or provider binding version. Return `Published` in all other cases.
- C4. On every rejection the complete server is unchanged.
- C5. On `Published`, the new history is the old history followed by the selected candidate ID. Both edits are preserved. The provider pin may be any valid pin.
- C6. Each admitted call terminates atomically. There are no effects outside the returned server and reply.

## Assignment

**Change.** Submit only `audit.md` assessing the supplied clauses against R1–R5. Evaluate the unchanged implementation against both the requirements and the supplied contract. Give separate findings for each comparison. Do not edit the contract or service.

**Examples.** When both editors select the same candidate, a receipt for workspace 0 cannot authorize a call in workspace 1. A valid pass with a matching base and edit publishes the candidate only when the provider also matches.

**Contract obligations.** Require a clause-level decision on domain, outcome partition and frame. Distinguish a missing guarantee from an observable defect in the current body.

**Independent check.** Compare the three relations on fresh states. Use a valid case outside the candidate domain, isolate both provider fields and both edit fields, and examine states that the contract admits but the implementation never produces.
