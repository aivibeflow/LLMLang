# T36. Lease fencing

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** A dispatch counter with one durable storage authority, two remote workers A and B, and a simulator that can delay a worker's write across a lease change.

**Additional minimum capability.** Atomic conditional writes, logical time, durable receipts and a typed SPG transition model with TLA+ and TLC checks.

## Inputs and inherited rules

The authority stores the lease and counter together. Its logical time starts at 0 and each tick advances one unit, up to 5. The counter and last token start at 0. No lease or receipts exist. Workers have no trusted clock. A restart of any node loses only local caches. Each delivered operation is one atomic storage action. The driver may delay, lose or redeliver any request or reply between actions. Observe replies and the durable state after each action.

## Assignment

**Change.** Implement `Acquire(worker)` and `Add(worker,token,key,units)`. A lease lasts two ticks, valid from grant time up to but excluding its deadline. While active, acquisition by the owner returns its unchanged token and deadline. Another worker gets `Busy`. Otherwise issue exactly `lastToken + 1` and persist it, even for the previous owner. The new deadline is `now + 2` and can reach 7 despite the clock bound of 5. There is no renewal. Check time at the authority when each request executes.

A dispatch key is X or Y. Units are 1 or 2. Compare the submitted owner and token to the active lease **before** consulting receipts. An expired, absent or mismatched lease returns `Fenced` without changes. Under a valid lease, a new key adds units and atomically records the units and resulting total. Return `Applied(total)`. For the same key and units return the original result across owners and epochs. Different units for a recorded key return `Conflict`. Rejections never consume a key.

**Examples.** At time 0 A receives token 1 due at 2. A repeats acquisition at 1 and gets the same lease. A's first write arriving at 2 is fenced, even before anyone else acquires. B can now acquire token 2 and apply X for two units.

**Formal deliverable.** Generate TLA+ from typed SPG state, guards and atomic effects. For TLC use both workers, times 0–5, at most three grants, both keys and both amounts. Model each delivery independently with a token from 0 through the last issued token, including mismatches. Lost replies and cache restarts may stutter. Check safety without fairness. Separately fix a valid lease, stop ticks and submit one fresh key with fixed units. Under weak fairness of that continuously enabled delivery, require eventual application. Show a stale-write counterexample when the deadline check is removed and a stuttering loop without delivery fairness. Compare enabled actions and observable successors to an independent reference. Report bounds, traces and runtime replay separately. Mark unsupported projections explicitly.

**Contract obligations.** Each new effect has a live matching lease at its storage action. Tokens never repeat across grants. The counter equals the sum of unique recorded units and a key's first result is immutable.

**Independent check.** Reconstruct grants from the authority clock and sum accepted keys. Delay a write across expiry, reuse a worker name and replay a lost reply after takeover. Vary both key and payload. Check that failed attempts leave the durable state unchanged.
