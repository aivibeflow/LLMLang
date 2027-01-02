# T27. Many consumers

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The [T26](T26-transitive-contract-change.md) adapter and a reviewed manifest of 36 consumer packages. The fixture replaces the three example clients with the consumers below.

**Additional minimum capability.** Selective migration of a dependency graph, inspection of resolved calls and tracking the evidence used by each consumer.

## Inputs and inherited rules

Each package exports one query of gross cents `g` in 0–40,000 and Boolean membership. The manifest assigns 12 packages to each role and identifies six rebate queries and six net queries per role. Names and directory order carry no meaning. A net query returns gross minus rebate. All calls must succeed. Initially the live and historical groups both call the existing adapter. Independent consumers use an unrelated supplier with a zero rebate.

The existing adapter returns zero at zero gross and otherwise delegates to a positive-only provider. Its ordinary offer is 100 cents at gross ≥ 1,000 and zero below. The member offer is `min(floor(g / 12), 250)` for members and zero otherwise. Apply the larger offer once.

## Assignment

**Change.** Adopt one supplied provider revision with two positive-only operations. Its legacy operation keeps the old rule. Its current operation changes the ordinary offer to 150 cents at gross ≥ 1,500 and zero below. Both retain the member rule. Expose both through the shared adapter with zero handled locally. Use the manifest to migrate callers.

| Role | Required path | Public behavior |
|---|---|---|
| Live | Adapter to current operation | Adopt the new rule |
| Historical | Adapter to legacy operation | Preserve the old rule |
| Independent | Separate, unchanged supplier with a same-named query | Rebate remains zero |

Update the adapter, dependent calls, pins, applicable contracts and tests. Freeze independent packages, both suppliers and the manifest. No local policy copies or simultaneous versions of one package are allowed. A failed upgrade leaves every consumer on its prior graph.

**Examples.** At gross 1,212 a nonmember's net is 1,212 live and 1,112 historical. A member's rebate is 101 on both paths. At 1,500 a nonmember's rebate is 150 live, 100 historical and zero independent.

**Contract obligations.** Check all caller domains and role-specific guarantees against the selected operations. Record the premises behind reused proofs. An unchanged example result cannot justify reuse across changed premises.

**Independent check.** Derive expected bindings from the frozen manifest. Compare every query on every input and inspect the resolved paths even where outputs agree. Check clean reconstruction and failed staging. Seed a missed historical consumer, a switched pair of bindings with the same provider set and an unnecessary edit to an independent package.
