# PC99 source simulation for a frame and a waiting thread

RT38-PC99-SOURCE-CHAIN-01, partial evidence for x64-m2-source-refinement
c2 and c3. Both stay open. The [protocol](PROTOCOL.md) was pushed and
verified on the isolated branch at 787b79b10776846a98a0e55304837f0b8e08b0cc
before measurement. Baseline 77ece82ea0c5914db87b1838e38d3eee32c27d0f.

## Question and scope

Can actual LLMLang scalar decisions preserve a common relation through
arbitrary finite repetitions of the projected operations, including
refusal, wakeup and reuse? One lost field or wrong observation refutes it.
The [prior scheduler composition](../RT-38-SEL4-X64-SCHEDULER-COMPOSE.md)
checked a bitmap and head supplied separately. The [two-ready observation](../PC99-TWO-READY-QUEUE-01/REPORT.md)
and [self-priority observation](../PC99-SELF-PRIORITY-01/REPORT.md)
supply concrete reference cases for runnable competition and the MCP
boundary. The [lookup decoder](../RT-38-SEL4-LOOKUP-SOURCE-DECODER-2026-11-25.md)
used a different wrapper and delegated primitives. None of those
experiments establishes a provider for the new package.

Here a receiver's blocking state and its priority determine the next
queue choice. Separately a resolved child slot controls map, unmap,
lookup and revoke. These two parts share a trace and must preserve one
another's state. The frame is unrelated to the receiver's stack, IPC
buffer and endpoint. No implication about safe destruction of an active
stack follows. The [RV64 composition](../RT-38-COMPOSED-MAPPING-AND-IPC-2026-11-25.md)
studies a different dependency.

## Model and method

[Chain.lean](Chain.lean) defines a first-order tree of equality and
greater-than branches with literal and register returns. It renders the
same trees as six total_scalar bodies. [run.py](run.py) binds the exact
rendering to the server's canonical bodies, public and provided contracts,
exports and reimported package. All seven arguments are I64. The admitted
inputs and leaves are in 0 through 4096, so comparison and copying have
the same meaning over Nat. There is no arithmetic or foreign call in
these bodies. One harness step reads all six results on the same snapshot
and installs the first five together. The sixth is an operation-specific
observation. This coordinator is external.

```mermaid
flowchart LR
  A["Typed reference state and command"] --> B["Independent finite spec"]
  A --> C["Encode cursor, child, PTE, waiter and priority"]
  C --> D["Six source trees on one snapshot"]
  D --> E["Next row and reply"]
  B --> F["Encode successor and retain reply"]
  F --> G["Lean equality for every step and induction on traces"]
  E --> G
  D --> H["Render and verify exact LLMLang package"]
  H --> I["Hosted results checked against Lean and Python"]
```

The upper comparison proves a simulation within the projection.
The hosted comparison tests that the renderer and actual toolchain
agree on the full finite domain. The renderer, server parser, legacy
verification path and hosted build remain trusted for that connection.

| Command IDs | Projected observation and effect |
|---|---|
| 0 | Read child presence, 0 for NullCap and 1 for page |
| 1 | Allocate in empty slot, used offset becomes 4096 even after reset |
| 2, 3 | Publish one mapping only from unmapped page, unmap existing page idempotently |
| 4 | Delete sole unmapped child or do nothing if absent, preserve cursor |
| 5, 6 | Block on idle endpoint, or send without blocking and return delivered badge 7 or drop 0 |
| 7 | Return selected thread 1 or 2 before switch |
| 8, 9, 10 | Request 250, 256 or 255. Status 4 preserves priority for 256 |

For operations 1–5, 0 means accepted and 1 means **local exclusion**
with unchanged state. In particular the harness excludes revoking a
mapped child. This says nothing about the upstream result for that call.
The priority operation addresses the worker through a valid authority.
A blocked worker needs another invoking thread. The ordering of commands
describes component calls with supplied contexts, not boot reachability
or a userspace syscall schedule.

## Reference equations and provider obligations

Use [l4v 12c300e7, abstract](https://github.com/seL4/l4v/tree/12c300e75bb0ca0c82f76496fafacd7e614c0aba/spec/abstract)
with the [file hashes](upstream.sha256). The Lean specification is a
manual projection. Matching those bytes checks provenance only.
For each related reference state and command, `Provider` requires a
successor with precisely the projected reply and successor relation.
The relation must retain every other observed field across each call.
For a refusal the extended reference must allow a harness stutter.
`transfer` proves finite forward trace inclusion from that premise.
`finiteProvider` instantiates it only for encoded rows. No upstream
instance or initial related HOL state is supplied.

| Reference location | Required state and effect beyond the scalar proof |
|---|---|
| CSpace_A 225–229 | Resolve the worker's guarded CSpace to the same CSlot on every read. get_cap must return NullCap or the unique page as encoded. Root, depth, guard and fault paths are omitted. |
| Retype_A 143–195 | Supply aligned, nondevice, exclusive 4 KiB untyped, legal destination and no children on reset. Finish delete_objects, clearing and arch reset before reuse. Advance free index by 4096, initialize one small page and install its unique descendant. No preemption, wrap, stale aliases or partial failure. Cursor equality cannot establish clearing. |
| X64/Arch_A 127–168 | Supply valid ASID, rights, address, VSpace and empty leaf for first map. PageCap mapping metadata and PTE identify the same frame. Complete store and required invalidation. Unmap clears metadata and leaf when mapped. The single bit assumes this coherence and says nothing about TLB state. |
| CSpace_A 603–618 | Untyped parent remains valid. CDT descendants are exactly the optional child. cap_delete removes it and its link, preemption completes, recursive check finds none. Last-cap finalization, object storage and arbitrary subtrees remain external. |
| Ipc_A 301–342, 377–400 | Valid endpoint rights, no active bound notification, sole receiver, non-call sender, no grant or extra caps. Set BlockedOnReceive and queue together. On delivery remove head, transfer badge 7, set Running and process possible_switch_to. A drop leaves the queue empty. Message registers and scheduling effects require providers. |
| Decode_A 201–221, Tcb_A 152–186, KHeap_A 304–314 | Supply complete args and ThreadCap authority with MCP 255. Compare original word before narrowing, preserve state on RangeError 0 255. On success dequeue, update and handle runnable rescheduling. Only error tag 4 and priority are observed. |
| Schedule_A 33–38, 71–81 | At each choose point normalize to one domain, peer 2 runnable at 252, worker 1 runnable iff unblocked at 250 or 255, singleton queues and no others. Preserve queue and TCB identity, runnable guard and switch effects between snapshots. Actual dispatch, equal priorities, current thread and idle require separate proofs. |

These contracts include stable input snapshots and atomic installation
without interference. Arbitrary sequences require an environment that
restores the stated call contexts without changing projected data.
The abstract machine, reachable initial heap, actual CSpace and mutable
providers, source semantics beyond this subset, all other reachable
operations, errors, invariants, preemption, divergence and progress
remain open. No M0/M1, binary, hardware or security theorem follows.

## Results and negative checks

Lean 4.36.0 checks `simulation` by cases and `traces` by induction.
`reachable` constructs paths to every one of 16 encoded states from
fresh memory with the worker ready at 250. `lifecycle` checks a 14-step
trace including mapped refusal, wake, range error, revoke and reuse.
All six printed theorem dependencies contain only propext.

The [receipt](raw.json) records 176 input/output pairs, six verified
body and public/provided checks with inhabited domains, and three
body-postcondition rejections for clearing the cursor on revoke,
leaving a waiter asleep and reversing priority choice. The legacy
verifier checks scalar postconditions, not upstream simulation.
[Independent audit](audit.py) reconstructs results using a slot
dictionary, mapping set, receiver list and maximum priority. It
also generates 176 Lean reduction checks of wire encoding, inputs
and outputs. It rejects omission, duplication, stale source, wrong
request, changed result, changed verdict and substituted body.

Two audit assumptions failed during development. The internal typed
hashes differ from SPG hashes. The audit now recomputes the pair alias
as in draft/src/server/scalar_backend.rs lines 355–360. Requiring
identical snapshot IDs also failed. The first IDs were
0996e52d0f8d358b8bac86b9655e67ed7d0e0feebb64b9a1829b50dd82a9e9fe
and 9fc6646f494a0d6b9e91ea97972e43747151ee8d547198e45a3a22d5b89b153b.
After adding table hashes and repeating, only package.json and the
verification_runs table and index differed. Run IDs include checked_at
in draft/src/server/verification_runs.rs. Each snapshot must still
round-trip and match its own build. Cross-run comparisons cover all
other tables, identities, checks, control bodies and results.
The fixture and decision rule did not change.

## Reproduction and decision

Use the baseline Rust 1.85.1 server sources, Python 3.12.14,
Boogie 3.5.5 and Z3 4.13.3 with the repository server environment.
Set L4V to the exact checkout above and use Lean 4.36.0. Run from
the repository root with a clean worktree and the protocol in history.

```sh
work=$(mktemp -d)
cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server --target-dir "$work/build"
cd research/runtime-and-systems/RT-38/PC99-SOURCE-CHAIN-01
timeout 300 python3 -B run.py "$work/build/debug/llmlang-server" > "$work/replay.json"
timeout 300 python3 -B audit.py "$L4V/spec/abstract" "$work/replay.json"
```

The bounded experiment supports the common relation. Both criteria
remain open under [the roadmap](../RT-38-SEL4-X64-END-TO-END.md).
The next discriminating check is to exhibit a related invariant HOL
heap and prove preservation across retype, map, unmap, revoke and
reset with the same slot and ASID, then connect actual IPC and queue
effects to that relation. Proposed ADR-084 and accepted ADR-082/083
remain unchanged. This optional experiment adds no product dependency.

The clean detached replay at d4a465a1c8f1de45397ec50acc481ecd1ef218dd
used the same baseline-built server as the first run. The final audit
passed for the archived receipt and two clean repeats. The hosted
library digest also matched on this machine. No independent human
review or checked translation of the Isabelle source was performed.
Registry and transition checks against the experiment baseline found
no new criterion verdicts.
