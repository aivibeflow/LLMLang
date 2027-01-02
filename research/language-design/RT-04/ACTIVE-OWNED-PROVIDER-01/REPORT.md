# RT-04 · Owned Ticket transfer across active provider selections

**RT04-ACTIVE-OWNED-PROVIDER-01 · type-provider-composition c2 · partial · 2026-12-25**

The candidate conformance server verified a cross-package move of a
contracted record into a free function and return of the same owner.
An exclusive destination was reborrowed through the same call. The
alternative shared source remained usable. The result depends on the
selected provider even when the consumer's published version is unchanged.

**c2 remains open.** This establishes the restricted tail-call case. It
does not establish a move through a local, conversion to a distinct
nominal state, or transfer with cleanup or a nonempty function promise.
The default server refused the candidate profile. No production policy
or language decision follows.

## Question and evidence boundary

[Registered criterion](../../../research-management/registry/stage-5.json)
c2 asks to test an owned record with an explicit receiver and invariant,
comparing admission, inferred effects, ownership transfer and typestate
across alternative representations and provider changes. Can active
provider selection change the state transition without losing the proof
context or the distinction between a move and a loan? A stale success,
missing contract role, wrong state, or usable moved noncopyable input
would contradict the bounded claim. c1 and c3 retain their previous scope.

Research base 055e6ea56938ee4a404549c6af979cbcfe85938e on #1098.
The separate experimental implementation was a detached, clean checkout
of 847e5623efc607f5dd52b983de9e5094a5a744e1 on the #1069 line. No
code was transplanted. The [default gate records](gates.gz) show that the
research baseline rejects the unified field and the implementation default
returns UnsupportedProfile pending AG-3. The older default binary built
at ac4a5b4170b7c2a13bd58ad1311ccafa084020fd has an identical draft tree
to the research base. The first default daemon launch refused store=file.
Both gate calls used SQLite after that startup failure.

The remaining observations use ordinary HTTP MCP and the actual Linux
x86-64 native builder with the unified-conformance feature. They exercise
candidate functionality, with no lab verifier or API bypass. Stock build
responses on this path label the artifact unchecked even after a separate
VERIFIED preview and successful publication. The archive distinguishes
these assertions. Implementation references below are relative to the
experimental commit, particularly draft/src/server/lib.rs (require_profile
and build response), record_call.rs, structural_result.rs and
record_mutation.rs. The maintained unified_record_package and
unified_record_mutation fixtures informed the API shape. Their outcomes
are excluded from these observations.

[Earlier pinned-call evidence](../OWNED-PINNED-CALL-01/REPORT.md) tested
a different wrapper. Its archived audit reproduced per seed four verified
borrows, four rejected corruptions, eight unsupported contracted handoffs
and sixteen no-obligation controls. Its local move, exclusive call and
return case remains distinct from passing the owner directly. See also the
[handoff matrix](../OWNED-HANDOFF-CONTRACT-MATRIX-01/findings.md) and
[managed comparison](../MANAGED-COMPATIBILITY-BOUNDARY-01/REPORT.md).
Interpret under [ADR-026](../../../../draft/adr/026-structure-contracts-and-invariant-verification.md),
[ADR-052](../../../../draft/adr/052-ownership-and-memory-model.md)
and [ADR-054](../../../../draft/adr/054-structure-operations-and-object-behavior.md).

## Protocol and adjustments

These reachable registrations were pushed on work-1098-active-owned-provider-dec25.
The initial remote ref was confirmed before qualification. They await
independent integration on the shared branch. The controls added after
qualification are exploratory.

| Input and change | Commit |
|---|---|
| [Ticket, modes, versions, controls and budgets](protocol.md) | e01d1277be7065b3f8d4996f84cc42d8682f7a8a |
| [External input after constructor refusal](constructor-protocol.md) | 530cf67c9a710a6039d283f5dc7f1d38c379b68a |
| [Immutable copies and control repairs](selection-protocol.md) | 1b4d47efd85bc397c1bd3084767fcc4025278716 |
| [Activate stronger requirements, foreign and cleanup](boundary-protocol.md) | 14105af357fca3335daff794bc5f5249c6c61c66 |
| [Matched copyable repin and crossed cold imports](paired-protocol.md) | 7c4015944c8cd3172d0d5a65280ffaf2da35ec2b |

[Qualification](qualification.gz) verified the provider but adding
constructors to the caller failed. The ordinary constructor accepts
invariants only on this route. Keeping the credit transition required
valid inputs constructed by the Rust client. No verified constructor
credit. [First capture](overwritten.gz) exposed an experimental error.
Both returned package paths end in the same mutable @unified directory.
Reading v1 only after v2 publication imported v2 in both arms. Those
executions cannot compare versions. The first managed signature was
noncanonical, the first stronger promise hit namespace validation and
the first alias probe hit a passing-mode error. All were repeated with
the corrected inputs.

[Primary](primary.gz) and [paired](paired.gz) runs copied both packages
at each publication before rebinding. Each receipt preserves file
digests, requests, responses, inspected source graphs, proof results,
build inputs and client invocations. Temporary package bytes, rlibs and
executables were not retained. Rebuild with [replay.sh](replay.sh).
[Boundary](boundary.gz) and [repeat](repeated.gz) preserve the separate
negative probes. The [initial cleanup](double.gz) tried two writes and
hit the one-write restriction. The corrected release writes only phase.
No failed attempt counts toward the matched positive denominator.

## Matched semantics and results

~~~mermaid
flowchart LR
  A[Ticket owner or shared source] --> B[desk.send or desk.peek]
  C[Exclusive ledger] --> B
  B --> D[Reordered slots 1,0]
  D --> E[vault.consume or vault.sample]
  E --> F[Check write and exit plus credit transition]
  F --> G[Return owner or old destination phase]
  H[Rebind provider and repin desk] --> D
  I[Cold import exact pair] --> D
~~~

Ticket has phase in 0..1 at exit, ready true at writes and equal credit
before and after. The tagged layout adds a leading I64 stamp. Both
move-only representations forbid copying. The third representation uses
the compact fields and allows copying. No operation under test uses method
dispatch. The explicit source argument is by value in consume and shared
in sample. Destination access is exclusive. Both read the old destination
phase. v1 then copies the input phase. v2 reads and rewrites destination
credit and sets phase to 1. Consume returns the input, sample returns
the original destination phase. The function-level required pin is empty.
The actual proof of unchanged credit and state admissibility comes from
the structure rules. The dependency report calls the function comparison
identical_empty_contract.

| Representation | Provider v1 → v2 prefix | desk version prefix | Use source after send O0/O3 |
|---|---|---|---|
| Compact move | d3bc9168 → 050c47a2 | fd6298f5 | E0382 both versions |
| Tagged move | 4403ab41 → be7e04fa | a1f9e475 | E0382 both versions |
| Compact copy | 2e8efd15 → dec3ef25 | 2eec647a | compiled both versions |

[Full edge ledger](edges.txt) binds 12 selected calls across 3
representations × 2 versions × 2 source modes. All verified and published
in six consumer graphs. Six cold SQLite catalogs independently verified
the same selections. The two caller identities per representation and
local consumer version stayed fixed after repinning. Both provider
implementations and both verification contexts changed in each pair.
The stale v1 request failed in all three catalogs after rebinding. Import
of each mismatched copyable pair failed at the consumer with MissingDependency.

The caller writes slot 0 and receives source slot 1. Provider slots are
reversed. In each v1 caller exit row the inferred reads were p0_phase
and p1_phase and the write was p0_phase. In v2 the reads were p0_phase
and p0_credit and the writes were p0_credit then p0_phase. The oracle
checks one ready proof per write and the two exit rules per call, 18
v1 plus 24 v2 caller rows across the selected graphs, repeated cold.
Only the destination is written. The unchanged source has no separate
mutation row. Retained historical bodies at the provider are checked
separately from actively selected edges. These findings cover field
effects, with no evidence of general effect inference.

The [native probes](native.py) test both source phases against opposite
destination phases, credits 29 and −17, ready true and optional stamp 73.
At O0 and O3 the 12 matched builds produced all 48 expected observations.
For source phase 0 the destination became 0 under v1 and 1 under v2.
The returned owner or retained shared source was unchanged. All 12
simultaneous conflicting borrows failed E0502. Eight moved uses failed
E0382 and four copyable uses compiled. These are Rust client results.
The extra copyable v1 arm in primary is a repeat, excluded from those
counts. No stale success or incorrect decisive state result was observed
in this roster.

## Refusals and remaining tests

* Phase 2, a transient false ready followed by restoration, and copying
  unrelated credit each produced a distinct REJECTED witness and failed
  publication. The credit witness used source 0 and destination 1.
* Missing type, incorrect loan mode, overlapping origin and later use of
  a moved argument all failed admission. A local move before the call
  also hit the single-tail-call requirement. Returning a distinct
  cross.Closed under the same state rules failed prototype compatibility.
  Phase 1 remains a value state of Ticket. No nominal conversion occurred.
* A proposed source.phase precondition and returned-phase postcondition
  failed the empty-or-record_result restriction. A stronger required
  result == 0 on sample could be declared. Verification of that unused
  declaration had zero dependency checks. Activating it failed with the
  ordinary wrapper and with the stronger wrapper. Neither is a successful
  nonempty contract proof.
* Shared and owned managed substitutions failed the single-region
  projection requirement. These probes replace one of two arguments
  using the Ticket state pin. They do not supply a valid managed domain.
  A foreign C declaration entered the graph but its required structure
  checks had no verifier model and commit returned VerificationFailed.
  No foreign implementation was run.
* A named one-write cleanup provider verified and published on its own.
  Adding consume to that layout failed because mutation requires a plain
  record without cleanup. No claim of cross-package destruction order.

The smallest next test is this same matrix with an admitted local move,
a nonempty pre/post and explicit Closed result, and a cleanup-bearing
return. Check destination and returned state separately and require the
stronger promise to fail at a live use when the provider only meets the
weak one. Repeat in the default profile if enabled. This explains why
the partial result leaves the plan item open.

## Reproduction and quality checks

[Offline audit](audit.py) imports no producer code. It reconstructs the
rules, parameter kinds, source steps and expected traces, maps roles
through the permutation, cross-checks active bindings and evaluates
the observed outputs. Fourteen mutations challenge omission, duplication,
changed verdict, missing or altered effect, wrong slot, contract, stale
import, output, move, binding, revision, context and ownership mode.
It trusts archived observations, the implementation and rustc for actual
execution. No independent solver theorem or safety for arbitrary foreign
inputs follows. No human trial or held-out selection. The fixed cells
are correlated, so no population interval or speed comparison is justified.

[Costs](costs.txt) count all eight archived captures including retries,
444 MCP calls with 44 error responses, 66 client compilations and 22
native executions. Recorded sums are 55.770 s, 7.385 s and 0.051 s
respectively. These exclude startup, offline builds and quality-gate
reruns. CPython 3.12.14, Rust/Cargo 1.85.1, Z3 4.13.3. MCP client
default 180 s, compiler 60 s and execution 15 s. No recorded timeout.
Run from this directory with assertions enabled.

~~~sh
set -eu
sha256sum -c SHA256SUMS
python3 -B audit.py >/tmp/ticket-edges 2>/tmp/ticket-costs
cmp edges.txt /tmp/ticket-edges
cmp costs.txt /tmp/ticket-costs
python3 -B ../OWNED-PINNED-CALL-01/audit.py
~~~

For a fresh matched collection, use a clean checkout with cached Cargo
dependencies and both Git objects. Keep outputs separate.

~~~sh
set -eu
scratch=$(mktemp -d)
git worktree add --detach "$scratch/source" 847e5623efc607f5dd52b983de9e5094a5a744e1
IMPL="$scratch/source" OUT="$scratch/evidence" sh replay.sh
~~~
