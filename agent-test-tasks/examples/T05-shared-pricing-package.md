# T05. Shared pricing package

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T03](T03-extract-the-pricing-rule.md).

**Additional minimum capability.** Exports, import, package build and binding checks.

## Inputs and inherited rules

Prices are integer cents. Inputs are signed 64-bit integers unless marked Boolean. Unit price `u` is in 0–2,000 and quantity `q` in 1–20. All bounds are inclusive. These are input preconditions. For valid inputs the function must succeed with the specified value. No additional precondition, permitted error, I/O or hidden mutable state is allowed. Gross amounts `g` are in 0–40,000. Validate full public input domains independently, including direct helper tests when a helper is required.

For `quote(u, q, member)`, subtract the larger of the ordinary rebate (100 cents at gross ≥ 1,000, zero otherwise) and the member rebate (zero for nonmembers, otherwise `min(floor(g / 12), 250)`).

## Assignment

**Change.** From [T03](T03-extract-the-pricing-rule.md), implement the [T04](T04-capped-member-discount.md) rule and signature changes. Move `rebate(g, member)` behind the public interface of a new `pricing` package. Keep `quote` in `checkout`. It must call the exported operation through the declared dependency. Remove the obsolete local policy.

**Examples.** `checkout.quote(606, 2, true) → 1111`. A separate consumer calling `pricing.rebate(1212, true)` receives 101.

**Contract obligations.** Prove the exported rebate over its full domain. Require checkout to establish the call preconditions and derive its exact net from the public guarantee.

**Independent check.** Use the [T04](T04-capped-member-discount.md) oracles against the two built packages. Check an external caller, rebuild in a fresh environment and require a missing dependency to fail resolution. Detect a checkout that shadows the provider with a local copy.
