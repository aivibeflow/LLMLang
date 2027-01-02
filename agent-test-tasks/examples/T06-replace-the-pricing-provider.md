# T06. Replace the pricing provider

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T05](T05-shared-pricing-package.md) with two consumers.

**Additional minimum capability.** Staging, rejection, atomic replacement and clean replay.

## Inputs and inherited rules

Prices are integer cents. Inputs are signed 64-bit integers unless marked Boolean. Unit price `u` is in 0–2,000 and quantity `q` in 1–20. All bounds are inclusive. These are input preconditions. For valid inputs the function must succeed with the specified value. No additional precondition, permitted error, I/O or hidden mutable state is allowed. Gross amounts `g` are in 0–40,000. Validate full public input domains independently, including direct helper tests when a helper is required.

The required [T04](T04-capped-member-discount.md) rebate is the larger of the ordinary rebate (100 cents at gross ≥ 1,000, zero otherwise) and the member rebate (zero for nonmembers, otherwise `min(floor(g / 12), 250)`).

## Assignment

**Change.** The [T05](T05-shared-pricing-package.md) starter adds a `receipt` consumer of `pricing.rebate`. Its body and requirements are frozen. Only its dependency selection may change. It accepts the full gross domain and reports the rebate, including zero. Three candidate providers are supplied separately with opaque identities. One uses an equivalent alternative body, one requires positive gross, and one keeps the same body but promises only a result in 0–250. Select the compatible replacement, update dependency selections for both consumers and retain their bodies and requirements. Do not alter the candidates.

**Examples.** The replacement must serve `receipt(0, true) → 0` and `checkout.quote(606, 2, true) → 1111`. A public guarantee permitting a rebate of 0 at gross 1,212 for a member is too weak even when the candidate body returns 101.

**Contract obligations.** Check that both consumers can supply every required input and deduce their full postconditions solely from the new public guarantee. A correct body under a weaker guarantee fails this modular check.

**Independent check.** Stage each candidate against a fresh copy of the same starting state, with one active version per package name. Verify the proposed candidate before activating it. Check the exact selected implementation, both consumers, and the same behavior on a clean build. Reject each incompatible candidate without changing the prior active graph. Inspect evidence for each replacement. A stale dependency selection or reuse of the previous provider's conformance result must fail. Report any missing automated admission capability separately.
