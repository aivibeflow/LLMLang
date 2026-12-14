# T64. Specify workspace commit

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The read-only [workspace service](projects/commit.py) has two editors, one published application and one provider. Its Python records model a single atomic call.

**Additional minimum capability.** Conditional state transitions, exact evidence identities, failure precedence and frame conditions.

## Inputs and inherited rules

- R1. The application history contains at least one snapshot ID. Only its last entry is active. The provider has one active pin (binding version, snapshot ID). Replacing a provider can change either field independently. Each workspace 0 or 1 has one current edit (nonnegative revision, candidate ID). All IDs and versions are nonempty strings compared by value. Publishing the same ID again is allowed.
- R2. The caller selects either workspace and supplies an expected application base ID and optionally a receipt. A receipt records an editor, the application base, the exact edit and provider pin seen during verification, and a verdict of `Pass`, `Fail` or `Unknown`. Treat receipts as authentic. Every combination of these values is in scope, including stale data.
- R3. At commit, a base different from the active application ID takes priority and gives `Conflict`. Otherwise an absent receipt or any verdict other than `Pass` gives `Unverified`.
- R4. Next, any mismatch in receipt workspace, base, either edit field or either provider field gives `Stale`. No failure may change any field, even when the candidate would be safe to publish.
- R5. In every remaining case return `Published` and append exactly the selected candidate ID to the application history. Preserve the prefix, both edits and the provider pin. Each call terminates in one indivisible transition with no other effects.

## Assignment

**Change.** Submit only `contract.md` specifying `commit` across R1–R5. Give the input domain and the complete relation between entry state, answer and exit state. Keep every failure reachable on its admitted inputs. The project is frozen.

**Examples.** With active application `a`, a call expecting `old` without a receipt returns `Conflict`. A matching pass for workspace 1 with candidate `b` appends `b` and leaves both edits available.

**Contract obligations.** Require the whole approval subject, ordered failures, an unchanged rejection state and a precise success frame. Judge requirement fidelity separately from conformance of the supplied body.

**Independent check.** Vary one field at a time, then combine stale base, nonpass verdict and changed provider. Compare the entire returned server, including retained edits. Reject any contract derived from a partial comparison in the implementation.
