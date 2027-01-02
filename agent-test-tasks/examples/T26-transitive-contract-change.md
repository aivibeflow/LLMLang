# T26. Transitive contract change

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** A reviewed [T06](T06-replace-the-pricing-provider.md) fixture with a shared adapter and an additional reconciliation client.

**Additional minimum capability.** Transitive caller discovery, contract checks at package boundaries and atomic dependency updates.

## Inputs and inherited rules

All prices are integer cents. For gross `g` in 0–40,000 and Boolean `member`, the rebate is the larger of 100 cents when `g >= 1000` (zero otherwise) and `min(floor(g / 12), 250)` for members (zero otherwise). All admitted calls succeed.

Arrows show required calls. The public clients keep their original domains even after the underlying provider restricts its inputs.

```mermaid
flowchart TD
    A["Reconciliation"] --> B["Checkout"]
    A --> C["Receipt"]
    B --> D["Public rebate adapter"]
    C --> D
    D --> E["Pricing provider"]
```

Checkout returns `g - rebate` for `g = u × q`, with unit price `u` in 0–2,000 and quantity `q` in 1–20. Receipt returns the rebate for any gross. Reconciliation takes the checkout inputs and returns the sum of checkout and receipt for the same gross and membership.

## Assignment

**Change.** Adopt the supplied provider whose contract requires `1 <= g <= 40000` and guarantees the original rebate there. Only the adapter may change its logic. It must still serve the entire public domain and return the new provider’s result unchanged for every positive gross. Update affected references and evidence. Keep client logic, public guarantees and the supplied provider frozen. Activate one consistent graph or retain the old graph on failure.

**Examples.** For a member buying two units at 606, checkout returns 1,111, receipt 101 and reconciliation 1,212. At zero gross all three return zero. Receipt must also accept gross 2,999 and return 249 for a member.

**Contract obligations.** Establish the provider precondition on every call, the full adapter guarantee including zero, and each client's own result. A provider with an identical body but only a 0–250 result guarantee cannot satisfy the required modular proof for this adapter.

**Independent check.** Enumerate the adapter and receipt domains and all checkout and reconciliation inputs. Inspect both dependency paths and compare clean and incremental builds. Test the weaker provider separately on a fresh starter. Reject a dropped zero case, a stale pin or offsetting gross and rebate errors that leave reconciliation correct.
