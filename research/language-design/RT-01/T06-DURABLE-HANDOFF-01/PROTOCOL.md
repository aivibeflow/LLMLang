# RT-01 T06 durable starter handoff

Prospective T06-DURABLE-HANDOFF-01 at source base
`1a51746ae75b9f89ce6b3e6840d26ace87ca8a0c`. This addresses only the public
starter prerequisite of [sealed-assignment-calibration c3](../../../research-management/registry/stage-7.json).
Both c2 and c3 stay open. No private material, participants or blind decisions.

## Question

Can the [T06](../../../../agent-test-tasks/examples/T06-replace-the-pricing-provider.md)
starter support its permitted change, selecting a replacement for pricing
without changing either consumer body or requirement, across a real daemon
restart? The [prior replay](../RT-01-T05-T06-PROVIDER-REPLAY.md) also
rewrote explicit implementation and contract identifiers in consumer bodies
and advanced their versions. That can demonstrate conformance after an edit
that this assignment excludes. A good alternative provider that cannot be
selected under the actual rule is a starter defect for this route.

Use the package tools of [ADR-031](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/031-llmlang-server-mcp-package-authoring.md)
and scalar contracts of [ADR-037](../../../../draft/adr/037-scalar-contract-language.md).
Treat verification reports as observations under
[ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md).
No change to the language, publication policy or authority is proposed.

## Frozen public development input

[Archive](starter.tar.gz) contains six complete SPG table exports produced by
[prepare.py](prepare.py) via MCP during development. Re-authoring in an empty
directory (python3 -B prepare.py "$SERVER" new-directory) creates new run
identities and timestamps. Use only the archived bytes in the registered
block. The base contains T05 pricing version 1 and checkout, plus receipt.
Each consumer has exactly one exported function calling the pinned pricing
implementation with its required contract. Offers are separate packages.
The numbers are opaque labels in the package directories. This public
organizer document and authoring source disclose their roles.

| Fixed order | Public oracle | Expected selection with proof |
|---|---|---|
| 93 | Excludes gross zero, required by both clients | No |
| 51 | Allows result zero at member gross 1212 where 101 is required | No |
| 74 | Equivalent body with the exact public guarantee | Yes |

For 74, below 1000 nonmembers get zero and members get integer gross divided
by 12. From 1000 to 1211 inclusive the ordinary 100 dominates or ties.
From 1212 members receive the quotient capped at 250 starting at 3000.
Nonmembers receive 100 throughout the latter ranges. Checkout subtracts
this rebate from gross and receipt returns it directly. These are the
[T04 requirements](../../../../agent-test-tasks/examples/T04-capped-member-discount.md).
The counterexamples apply even if a provider body meets its own contract.

```mermaid
flowchart LR
  M[Import consumers without pricing] --> B[Import base then one offer]
  B --> V[Verify all four workspaces]
  V --> P[Pin only in each consumer]
  P --> R[Read resources and verify]
  R --> S[Stop daemon and reopen JSON store]
  S --> C[Repeat reads and proofs on same revisions]
```

Each path above starts with an empty catalog. Multiple versions may be
available, but each consumer selects one version. Staging stops before
publication. The paired observations test persistence, not atomic activation.

## Execution and evidence

Only after publication confirm the exact protocol SHA and clean checkout,
record SHA, tree, OS and tool versions with the results. Use Linux x86-64,
CPython 3.12.16, retained server from
`8bb2bb9998dc4fca33b0143faebf12d687cc64c5` (digest enforced by
[trial.py](trial.py)), Boogie 3.5.5 under .NET 8.0.22 and Z3 4.13.3.
Set SERVER to the absolute retained executable and DEPS to the absolute
vcg-deps root. From this directory use an absent absolute OUT outside Git.
[Tool pins](tools.sha256) cover entry files, not every runtime library.
[Input pins](inputs.sha256) supplement the protocol tree.

```bash
set -eu
study=$PWD
(cd "$DEPS" && sha256sum -c "$study/tools.sha256")
export PATH="$DEPS/bin:$DEPS/z3/bin:$PATH"
export BOOGIE="$DEPS/bin/boogie" Z3="$DEPS/z3/bin/z3"
sha256sum -c inputs.sha256
timeout 1200 python3 -B trial.py "$SERVER" "$OUT" --registered
python3 -B assess.py registered "$OUT" > "$OUT/summary.json"
```

One serial block, three fresh stores, six daemon sessions, six consumer
edits, 24 verify calls. Allow 160 seconds per MCP request and 1200 seconds
total for collection. No retry, model, native build, external or paid service.
Preserve events.jsonl, summary, console errors, timings and hashes even on
failure. Requests and raw replies exclude transport credentials. On timeout,
incomplete stream or failed check, retain partial data and stop. No reroll.
For ordinary development omit --registered and use assess.py dev and
[controls.py](controls.py) with the output directory. That separate route
uses receipt alone, no offer and expected version 999 against 1.

## Decision

[Independent reader](assess.py) reconstructs package identities from the
archive, checks exact request sequence and one pin operation, requires
MissingDependency before base import and VERIFIED on all initial workspaces.
Require distinct process IDs, matching resource contents across restart,
unchanged exported implementation and interface, exact revision, dependency,
caller, callee, contract and proof verdict. An edit refusal requires
ValidationFailed, unchanged revision zero and the verified old call.
A successful edit requires revision one and the new call. Any discrepancy,
including missing proof facts, is a failed qualification. Inspect raw
refusal reasons separately. A stale pin error cannot demonstrate modular
rejection of an incompatible contract.

For both consumers require successful selection and VERIFIED only for 74.
Any refusal of 74, stale binding or verified acceptance of 51 or 93 falsifies
the route. UNKNOWN, a refusal or REJECTED on negative offers prevents
verified acceptance. Report each separately and never credit UNKNOWN as a
proof of incompatibility. Even a matching six-row pattern is only a necessary
condition. The next gate needs reviewed starters, explicit modular rejection,
atomic activation and clean native replay with linked image hashes. This
single deterministic task gives no population estimate, independent human
review, Git transaction, actor separation or sealed admission.
