# OS-07-ENTRY-01 — The fixed client misses all eight native selectors

**Study** [OS-07](../README.md#os-07-compatibility-environments), `os-linux-abi/c1`,
partial executable evidence. The unrestricted fault-only route fails
a necessary condition in the tested dispatch fragment. Native entry and
authority remain open. No decision or change to proposed ADR-084.

## Question and publication

Would every tested Linux register input select the unknown-call handler?
The [previous comparison](../OS-07-ELF-01/REPORT.md) interpreted the
client's instructions in user space. It could not establish this property
of the PC99 kernel. The coordinator confirmed publication on
[PR 1102](https://github.com/aivibeflow/LLMLang/pull/1102) before execution.
The clean detached checkout of the [protocol](protocol.md) at
`837b2b346000bd608d1f59eb992e2520471993d8` matched tree
`497e54f57d2e26bbb65c6a561f6bf8f5049fdae4`. Its study subtree matched
the prepared protocol. No amendment, retry or held-out selection.

One build of upstream seL4 `62e345c240a15671484530b4e6e069ce266c28d7`
matched the [fastpath-disabled PC99 receipt](../../SEL4-X64-BUILD-SCOPE-01/evidence.json),
including generated configuration and ELF
`c487b888316ae4893ec47b48a4c670feaf0bac6d73979bfd7f8fd1dd99b15934`.
The [ABI map](protocol.md#subject-and-mapping) connects Linux argument
three to the selector by static inspection. Only slowpath up to the
first callee was emulated. The client rows are archived inputs.

## Registered observations

| Input in [raw order](raw/raw.jsonl) | handleUnknownSyscall | handleSyscall | Missing |
| --- | ---: | ---: | ---: |
| 23 fixed client sites | 23 | 0 | 0 |
| 13 [controls](fixture.json) | 5 | 8 | 0 |

The client supplied only 0, 1, 8 and 168 in RDX. With RAX fixed at
zero, each 64-bit master selector from −8 through −1 instead reached
the ordinary dispatcher. The lower neighbor, zero, zero-extended word,
RAX-only change and high-bit control all selected the unknown handler.
These deterministic cases give no population rate or uncertainty estimate.

```mermaid
flowchart LR
  A[23 archived sites] --> U[Unknown handler boundary]
  B[5 comparison controls] --> U
  C[8 master selectors] --> N[Ordinary dispatcher boundary]
```

The arrows summarize observed destinations. Neither destination executed.
The [separate checker](check.py) reconstructed client registers from
the prior independent predictions and native membership from the master
XML. It checked both relative targets, ordered PCs, selector argument,
subject and tool identities. The [audit](raw/check.json) accepted all
36 records and rejected 11 mutations for their specified reasons.
These cover omission, extra and substituted duplicates, reversal, stale
revision, wrong ELF, changed PCs, callee, argument, registers and site.
Shared pins, Python and architecture assumptions remain trusted. An
internally consistent record cannot independently certify its origin.

## Reproduction and cost

Follow the [registered commands](protocol.md#reproduction-and-cost)
at the published SHA. Linux x86-64 6.18.64, Python 3.13.5, binutils
2.44, GCC 14.2.0, CMake 3.31.6, Ninja 1.12.1 and Unicorn 2.1.4.
[Command records](raw/commands.jsonl) include the timeouts, 3 GiB
per-process virtual limit, exits and monotonic elapsed nanoseconds.
The build and trace command took 83,393,723,041 ns and the checker
4,087,052,960 ns, totaling 87,480,776,001 ns. Both exited zero with
empty [driver](raw/run.err) and [checker](raw/check.err) stderr.
The driver's narrower internal timer excludes initial input checks.
Run `/usr/bin/python3 -B recount.py` here to regenerate the table
counts and costs without executing the experiment. The table preserves
the exact small denominators. Wall time is resource accounting only.

## Consequence for LLMLang

Do not rely on unknown-call fault forwarding alone for unrestricted
Linux inputs on this profile. Keep instruction interpretation as the
tested service route. A restricted mode would require mediation before
dispatch and separate validation of saved state and reply semantics.
A VM changes the machine assumptions. Neither alternative was tested.
The next check needs actual entry and return, all applicable entry
paths, restricted capability and reply state, and independent effect
observations. This fragment establishes no exercised rights, handler
effects, LLMLang kernel implementation, hardware result or proof.
