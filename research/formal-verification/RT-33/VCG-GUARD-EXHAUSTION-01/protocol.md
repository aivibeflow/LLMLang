# VCG-GUARD-EXHAUSTION-01

Prospective RT-33 vcg-04-modular-generation c3/c4, exploratory under ADR-082/083.
Main 3ea0cc1181545f2a4d770d5d7ec8cc3eccb81a89. Prior
[rank review](../VCG-RANK-ADMISSION-01/protocol.md) checks continuing
paths. Can ordinary MCP publication additionally distinguish entering at
zero remaining work from stopping early, independent of backedge decrease?
For an exhaustive first-byte scan under its existing invariant, require
guard implies positive remaining and guard false implies zero remaining.
Early returns inside the loop are separate from guard exhaustion.
Use the actual symbolic guard before any body assumptions. This optional
stronger loop specification is not necessary for general termination.

```mermaid
flowchart LR
  A[Stored typed byte scan] --> B[Loop head invariant and guard]
  B --> C[Entry and exhaustion]
  B --> D[Original body and backedge checks]
  C --> E[Reviewed preview and commit]
  D --> E
```

Freeze cases.json in order. Use first_byte_declarations and version 1
under language 2.5.8.1.1 in separate JSON catalogs with package guard_scan.
Request verify_workspace guarded_remaining then commit_workspace with
required_obligations. Require initiation, rank_entry, rank_exhaustion,
body, preservation, progress, rank_domain, rank_decrease, exit in order.
Both correct scans must verify and commit. Before valid commit omit each
new goal, duplicate one, reverse IDs and substitute the other positive
subject's goal when available. Require ObligationReviewFailed.
Both malformed guards must fail reviewed commit. Inclusive must have
SAT entry only among new goals, premature SAT exhaustion only. Both
must retain UNSAT decrease. Other SATs are diagnostic. Require agreement
with fresh Z3 on every emitted wire and separately evaluate the exact
stored source comparison on every head through length 8. Verify
implementation binding, order and source correspondence and reject
modified verdict, subject, duplicate, omitted and stale evidence.
Any mismatch refutes this scope, unavailable checks remain open.
No trust change, recursion or general completeness claim.

One measured pass after publication of protocol and implementation on
the isolated research branch. Up to 300 seconds collection and 300
seconds independent check on one local machine. No paid resources.
Allow one published correction and repeat on infrastructure failure,
retaining failures. Existing development integration tests separate.
