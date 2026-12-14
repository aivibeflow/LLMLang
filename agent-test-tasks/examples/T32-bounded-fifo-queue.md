# T32. Bounded FIFO queue

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** An independent two-slot channel fixture with two producers, two consumers and a controlled interleaving adapter.

**Additional minimum capability.** Bounded collections, atomic admission and removal, ordered event observations and finite temporal verification.

## Inputs and inherited rules

The channel starts empty and open. Producer A submits A1 then A2. Producer B submits B1 then B2. Consumers X and Y share a single FIFO order. Each actor has at most one call in flight. Observe the contents in order, closed flag and each producer's accepted count after each operation. Overlapping calls must admit one atomic order respecting nonoverlapping calls.

## Assignment

**Change.** Implement two nonblocking operations.

- `put(p)` returns `Done` if producer p already submitted both items. Otherwise return `Full` if both slots are occupied. On success append the next item of p, advance only p's count and return the item. Accepting the fourth item closes the channel in that same step.
- `take(c)` removes and returns the oldest buffered item, including after closure. For an empty channel return `Empty` while open or `End` after closure. A status reply never changes state. A caller may retry after any status.

**Examples.** A and B put one item each. A retries and sees `Full`. X takes A1, then A successfully submits A2. Y takes B1. B submits B2, closing the channel with A2 and B2 still buffered. The next three takes return A2, B2 and `End`.

**Formal deliverable.** Derive TLA+ transitions from the typed SPG contracts and compare enabled actions and observable successors against an independent sequence model. With TLC explore the two slots, four distinct items and four actors. Check safety without fairness. Require eventual closure and emptying only under weak fairness of each producer's successful append and of the combined action that removes an item for either consumer. A stream of failed calls counts as no progress. Replay a wrong-end removal and a full-buffer loop without removal fairness. Save model and configuration, commands, versions and witnesses. Report native traces, source correspondence and any unsupported steps separately.

**Contract obligations.** At every prefix the sequence of items returned by successful takes followed by the current buffer must equal the sequence of successful puts. Each producer's contribution is an ordered prefix of its two items. Capacity is two and closure occurs exactly at four successful puts.

**Independent check.** Compare all reply histories to the sequence model. Race two producers for the last slot and two consumers for the last item. Detect advancing a producer on failure, dropping buffered items on closure or reporting `End` too soon. Confirm the progress failure is allowed by the reduced assumptions.
