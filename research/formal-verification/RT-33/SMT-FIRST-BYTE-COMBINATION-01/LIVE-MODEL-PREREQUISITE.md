# RT-33 · Live scan model acquisition · Acquisition prerequisite

**Deferred. No new research authorized.** This is a review proposal for
`smt-20-31-theory-combination` c3/c4. No observations, criterion changes
or permission to run. The consumer is the independent research validator
for the workspace sequence planner. The question is whether complete
assignments can be recovered for exact typed violation jobs and survive
independent evaluation, including their guarded prefix. A failure to
recover total arrays guides the next model transport decision. A rejected
assignment requires investigating the binding, decoding and evaluation
before any use. Neither outcome grants proof reuse or admission.

## Evidence boundary and stop rule

At [the research parent](https://github.com/aivibeflow/LLMLang/commit/e5ed13c17d3345a42ccc67c3521dbf68a2b651b9),
[ordinary.json](ordinary.json) preserves
assertions and roles. [audit.py](audit.py)
requests check-sat and exit. [evidence.json](evidence.json)
contains labels and local groundings. There is no retained raw complete
scan model there. The [other array transports](../SMT-ARRAY-MODELS-01/evidence.json)
use uninterpreted Addr and Value. Do not turn these, prior groundings or
the 300 development comparisons into model observations.

The [live observer](https://github.com/aivibeflow/LLMLang/blob/918e0e4eef4f76c3c2a86eeb7b3eb2b83627445a/draft/src/server/sequence_proof/scan_inspection.rs)
runs after [exact body validation](https://github.com/aivibeflow/LLMLang/blob/918e0e4eef4f76c3c2a86eeb7b3eb2b83627445a/draft/src/server/byte_search.rs).
At that revision only the reference can reach inspection. The three
historical counterexample variants fail the canonical body requirement.
The [planner](https://github.com/aivibeflow/LLMLang/blob/918e0e4eef4f76c3c2a86eeb7b3eb2b83627445a/draft/src/server/sequence_proof.rs)
uses a fixed traversal behind this check. Removing the check would leave
the wrong query. An integrated SHA alone cannot supply a positive arm.

**Do not run a reference-only study.** Require an authorized ordinary
inspection path that actually derives distinct jobs for all three changed
scans with the same required first-match rule. No weakening of validation,
query editing, archived query substitution or alternate detached generator.
If the path continues to refuse these bodies, defer. A different subject
requires a new protocol. No live extractor or solver decoder is claimed here.

## Frozen inputs and units

Use the [maintained workspace recipe](https://github.com/aivibeflow/LLMLang/blob/918e0e4eef4f76c3c2a86eeb7b3eb2b83627445a/draft/src/server/sequence_proof/scan_inspection/tests.rs)
with unified-conformance on Linux x86-64, fresh stdlib workspace per case,
revision 0, CALLABLE_EFFECTS_LANGUAGE_VERSION, no dependencies added.
Pin functions.json row implHash
`92393a1195a5c28ed2637f49e08fa837a85508c86706fd42ac58521af22d1e4a`.
Require exact reference canonicalBody equality with
[bodies.json](bodies.json)
(SHA-256 `1326462582898ea6b4c5aae776556fad7bc24c601315da180b8929c3df61e1ac`).
Use each named canonicalBody with only the recipe's `: Usize` to
`: USize` spelling migration. Use the case key for idempotency.
Signature `(bytes: ByteSlice, needle: U8) -> Option<USize>`, interface
`stdlib.first_byte`, provided and required sole ensures rule
`first_byte(bytes, needle)`, intrinsic `slice::len`, no extra assumptions.
Use the selected implementation and revision returned by apply_change_set.

| Frozen case | Existing basis for expectation | Planned units |
| --- | --- | --- |
| reference | maintained exact scan, no witness expected | 2 |
| wrong_comparison | reversed byte comparison, witness expected | 2 |
| wrong_position | shifted return, witness expected | 2 |
| skipped_byte | stride two, witness expected | 2 |
| unsupported_needle_expression | explicit source refusal before solver | 1 control |

Each of the first four contributes one body_conformance and one
public_refinement slot. Eight planned slots, six expected positive,
two reference. One separate source control. Report counts over 8 and
positive recovery over 6. Also report distinct query hashes and outcomes
per case. Roles can share a formula and are paired, never independent
replicates. No dropping failed slots or replacing them with another query.
A failed case setup accounts for both slots. Unexpected source acceptance
or any missing required identity stops acquisition. Retain all remaining
slots as unattempted. Gate failures before authorization are blockers,
outside the observation table.

## Required publication before any observations

1. Publish this protocol and a separate immutable pre-run manifest.
   Pin its parent, integrated production commit and tree containing the
   observer, research commit and tree, collector, decoder and checker
   source hashes, Cargo.lock, rustc, cargo, Python, OS image, target,
   build flags, executable and dynamic library hashes, solver version,
   environment and reviewer. Use SHA-256 of exact bytes throughout.
   Select only the historical Z3 executable with digest
   `c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c`
   from [check.py](check.py).
   Missing tool or changed options require review and a new pin.
2. Include the exact per-case request bytes and expected deterministic
   role identities from already reviewed integrated fixtures, including
   source, contract, rule, implementation, signature, interface, version,
   v3 bytes, ordered premises, phases and conditions hashes. Require the
   reference v3 SHA-256
   `35a48508cd21ee08d138e7412329046809d59be88d9b6ea2cd278f222d9da399`
   and existing query key
   `abad8e8ae90819bf22af437d84d115cb6833c01f31a774b14b63079e84c0a48e`.
   The key is distinct from a raw wire digest. Historical IDs cannot
   fill missing live pins. No such complete manifest exists yet.
3. Record coordinator confirmation of both exact published revisions
   and chronology before any workspace or solver invocation. Preserve
   publication, approval, start and finish times in UTC. No pilot,
   solver selection by result, retries or retrospective changes.

## Acquisition contract for the future collector

Call Server::inspect_workspace_scan once per accepted case. Retain
unaltered request, SPG, response and revision. Require inspection_only,
exactly one of each role, proper public pin and matching selected target.
Recompute inspection_digest by the pinned server serialization with
workspace ID, revision and item excluding that digest. Compare all
fields against the trusted workspace and manifest. Bind the raw response,
case and role to the run. Reject duplicate JSON keys or unexpected shapes.
Decode canonical v3 under [ADR-082](https://github.com/aivibeflow/LLMLang/blob/96bf469d0cd55a5414697868245ae7d157485704/draft/adr/082-native-verification-ir-and-vcg.md#common-typed-grammar-for-byte-traversal).
Require a strict structural lift of the entire conditions stream equal to
the decoded declarations, premises in order and violation. Refuse unparsed
commands, extra assertions, different polarity, assumptions or dropped
guards. This identity check makes no source correctness claim.

For each slot in table order, body first, use a fresh interactive
`z3 -in -smt2` process with LC_ALL=C. Feed the exact UTF-8 conditions
bytes unchanged, followed by LF, `(check-sat)` and LF. Only after a
single sat response send `(get-model)` and LF in that same process.
Send `(exit)` and LF. No model completion, get-value, added constraints,
query regeneration or cross-role reuse. Save raw stdin/stdout/stderr,
session boundaries, status, exit and hashes in an immutable record
bound to the manifest and item digest. Limit each to 30 seconds wall,
1 GiB memory and 8 MiB combined output, eight processes maximum.
Timeout, truncation, stderr, unexpected replies or abnormal exit give
inconclusive transport failure. Preserve unknown separately. Unsat
provides no candidate and remains independently unproved.

## Decoder and independent oracle

Accept only one complete SAT model list with one nullary define-fun
per declared variable, exact names and sorts, in any order. Permit only
the query's own max_usize constant additionally if identical. Require
len, cursor, calls (Int), needle (BV8), bytes, indices and yielded
(total Int-indexed arrays of BV8, Int and Bool respectively). Even an
unused missing yielded is incomplete. Accept true/false, decimal integers
with unary minus for negatives, #xHH, #b followed by eight bits or
(_ bvN 8) with 0 ≤ N ≤ 255. Require explicitly typed constant-array bases and
finite store chains with literal keys and values. Apply inside out,
last write wins, retain raw ordering, then normalize to unique cells.
Reject duplicates of declarations, aliases, symbolic keys, lambdas,
as-array, let, omitted defaults, coercions, extra definitions, malformed
or trailing input. Separate missing, invalid and unsupported formats.

Implement a reviewed live binding entry to [joint_model.py](../../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/joint_model.py).
Its current check reconstructs archived receipts only. Keep that check
unchanged. Revalidate the live slot and raw transcript independently
against the manifest before passing one complete valuation to the typed
evaluator. Require every ordered premise true and the violation true
under that same valuation. Evaluate full prefix intervals by the exact
exception partition, preserving shared indices and mathematical arithmetic.
Any unsupported binder stays unresolved. Report premise_failed,
non_witness, witness and refusal reasons separately. Never infer UNSAT
from failed replay. A reference witness or rejected SAT assignment flags
a discrepancy for review. A witness cannot discharge a required check.

For every complete decoded SAT slot run six separate offline controls
on copies. Swap the role receipt, remove the length premise, remove the
history default, duplicate the needle declaration, replace needle by its
unsigned Int value, and change the raw transcript digest. Require six
refusals per eligible slot with identity, identity, missing, invalid,
invalid and identity reasons respectively. For format controls exercise
the decoder directly before binding. Also rerun two semantic controls
per eligible slot on decoded copies, setting calls to cursor + 1 and
setting bytes[cursor] to needle for skipped_byte or to a byte unequal
to needle for wrong_position. For wrong_comparison set bytes[cursor]
to needle. For reference flip the low bit at cursor and flag for review.
Require the broken head equality to suppress the violation. The reversed
comparison can still violate preservation after a byte edit, so record
the exact independent evaluation without requiring rejection for that
edit. No mutated copy is eligible evidence. Report each control family
over its eligible count, including zero eligibility explicitly.

Only six independently checked changed-case witnesses, complete
controls, the expected source refusal and two reference UNSAT replies
support recovery for this fixed set. Report all other outcomes and
unresolved reference proof status. Preserve raw artifacts and a separate
independent replay log. No general completeness, backend correspondence,
production decision or registry transition follows.
