# T21. Nested transactions

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Independent ledger fixture with committed balances and a committed transfer journal.

**Additional minimum capability.** Bounded stacks, rollback and separate views for a transaction owner and an external reader.

## Inputs and inherited rules

Accounts A, B and C each start with 0–20 integer credits. The journal and stack start empty. A single owner submits 1–32 sequential commands. All amounts are integers. The harness observes the full committed state, owner view and depth after each command, including an unfinished prefix. The owner sees its latest tentative state, or committed state at depth zero.

## Assignment

**Change.** Support three levels of nesting. Return `OK` for each successful command. Every error preserves all state, including the open frames.

- `begin` saves the current owner view, returning `DepthLimit` at depth three.
- `move(src,dst,q)` uses distinct accounts and q in 1–20. Return `NoTransaction` at depth zero, then `Insufficient` if the visible source balance is below q. Otherwise transfer q and append the command to the tentative journal.
- `commit` and `rollback` return `NoTransaction` at depth zero. Each pops one frame. Commit retains its effects in the enclosing view. Rollback restores the saved view, including the journal. Only an outermost commit publishes balances and journal together.

**Examples.** Start at `(8,0,0)`. Begin, move 5 from A to B, begin again, move 3 from B to C and commit the child. The owner sees `(3,2,3)` and two entries. Outside readers still see `(8,0,0)` and no entries. Outer rollback restores exactly that initial state. In a separate run, child rollback followed by outer commit publishes `(3,5,0)` and only the first entry.

**Contract obligations.** Preserve nonnegative balances, their sum and the exact retained transfer sequence. No child operation may expose uncommitted changes. A failed transfer leaves the enclosing transaction usable.

**Independent check.** Replay retained commands from the initial balances after every prefix. Exercise depth overflow, sibling frames and failures between moves. Detect early publication, rollback of the wrong frame and a journal entry surviving its balance rollback.
