# RT-04 · File ownership and structure contracts

**Deferred at prerequisite review.** [type-provider-composition c2](../../../research-management/registry/stage-5.json) stays open.
Source inspection only at a059d732f4d629e09a2e4cf010a732895e943311,
tree 0200659cf91461857f56fea887d37d481648044a. No package trial,
verifier result or change to accepted semantics. This records the
[execution plan](../../../research-management/registry/PRACTICAL-EXECUTION.md)
stop condition. It does not register executable fixtures.

Can an ordinary consumer move a live file through a local, retain its
acquisition and access rights across a provider change, and discharge
exactly one release on each exit? The [prior candidate trial](../ACTIVE-OWNED-PROVIDER-01/REPORT.md)
covered same-owner tail return without cleanup. The missing consumer is
the server's structure verification job builder for resource-bearing records.

## Trace on the pinned source

In [stdlib 0.9.42](../../../../draft/packages/stdlib/README.md), join
`structure_bindings.json` to `structures.json` by `structImplHash` for
`stdlib.File`. Both rows forbid copying, require dispose and have no
attached structure contract. Both use the same type hash beginning
`af5146fa` and the same ordered fields, I32 fd and FileAccess access.
Resolve the latter via `constants.json` entry `04b5a3a9…`.
These are target alternatives with different resource profiles. They
cannot isolate a representation change on one target.

For the same version and target, follow the named interfaces through
`bindings.json` to `functions.json` by implementation hash and then to
`function_signatures.json` by signature hash. Prefixes locate the source
rows below. Use the full keys for joins.

| Target | File | stdlib.File.dispose | stdlib.io.close |
| --- | --- | --- | --- |
| linux x86_64 | b696c03c | c5a8150d | 8508c0c6 |
| macos aarch64 | 41142a75 | 55445ce1 | 13dec51a |

Dispose takes exclusive self. Close takes ownership, moves to a local
and calls release before interpreting its status. Source calls into
syscalls or darwin_io establish which operation to inspect. They supply
no independently inferred effect summary or invariant proof.

```mermaid
flowchart TD
  A[File with resource and cleanup] --> B[Exact literal extraction]
  A --> C[Flat state extraction if a contract is attached]
  B --> D[Requires copyable and no resource or cleanup]
  C --> E[Requires all fields to be supported scalars]
  E --> F[FileAccess is an enum]
```

These are separate eligibility checks, not a measured execution trace.
[Resource declaration validation](../../../../draft/src/library/structure.rs#L398-L411)
requires forbidden copying and cleanup. [Exact literal verification](../../../../draft/src/server/state_verification.rs#L175-L188)
requires the opposite. Even attaching a structure contract would leave
[flat extraction](../../../../draft/src/server/state_verification.rs#L260-L336)
unable to model FileAccess, including for a predicate mentioning only fd.
Its mutation case requires exclusive self and Unit, which does not describe
consuming close. [Server dispatch](../../../../draft/src/server/lib.rs#L1918-L1952)
places remaining unmodeled checks in unsupported. This says nothing about
ordinary file I/O failing without such checks. The [affine bookkeeping](../../../../draft/src/server/native_resource/affine.rs#L1-L5)
takes admitted operations and reachability as inputs. Connecting those
facts to typed calls, enum fields and exceptional cleanup exits is a
prerequisite. Dropping a guard or assuming a live descriptor would leave
that connection unproved.

## Reopening condition

First provide a general transfer rule that binds acquisition identity,
selected type and contract, field projections, inferred effects and
release obligations through local moves and both close outcomes. Keep
unsupported cases closed. Require an independently authored second
representation on Linux with a distinct layout and identical public
requirements. Keep the target fixed so platform differences cannot
explain the result.

Before measurement publish both SPG inputs, exact MCP requests, tool
versions, effect oracle and replay commands in a reachable follow-up
commit and coordinate execution. Limit the first comparison to two
pins times five cases, one attempt each, 30 minutes local total. Use
ordinary MCP preview, publication, verification and native build.
Check valid explicit close and implicit cleanup separately, then moved
reuse, invalid destination invariant and stale selection. Independently
join the request revision and selected hashes to the resolved graph,
compare inferred operations with reachable package calls and check
native release attempts including a failed close against an external
trace. Missing evidence leaves the case open. A verified invalid case,
stale proof reuse or second release falsifies the claim. Stop at the
first missing prerequisite. No scalar surrogate or assumed invariant.
