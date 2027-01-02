# ADR-070 — Declare and check scheduling effects in function contracts

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Scope** — Scheduling bounds for callable contracts, coroutine and OS-thread operations, and native syscall evidence
- **Related decisions** — [Threads, coroutines, and local storage](053-threads-coroutines-and-local-storage.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [Language editions](038-composite-language-version.md) · [Native primitives](040-native-primitive-contracts.md) · [Function target scopes](035-platform-specific-bindings.md#function-implementation-scopes) · [Linux syscall result domains](059-linux-syscall-result-domains.md) · [Verification run history](029-caller-scoped-verification-obligations.md#run-history-and-reuse)
- **Design sources** — [Scheduler fairness and liveness](../../research/runtime-and-systems/RT-10/RESEARCH-SCENARIO-94-SCHEDULER-FAIRNESS-AND-LIVENESS.md)

## Context

A synchronous function can block its OS thread without suspending a
LLMLang task. A coroutine can suspend while leaving its worker available.
A syscall enters the kernel even when the calling thread neither waits
nor relinquishes execution. Callers need independent control over these
actions, including when a call goes through a binding or foreign code.

## Decision

### Effect vocabulary and boundary

An effect describes an action that can occur on a reachable execution
path of the invocation; it is not an OS permission, a promise that an
action occurs, or a scheduler progress guarantee.

| Level | Name | Action being modeled |
| --- | --- | --- |
| 1 | `kernel_entry` | Deliberate entry into the OS kernel on the invocation path, whether or not the same thread returns without scheduling. A raw syscall always has this effect. |
| 2 | `coroutine_switch` | The current LLMLang task can leave its execution interval and hand control to its scheduler. This includes cooperative yielding, parking, and switching executors. |
| 3 | `coroutine_wait` | The current task can park until readiness, cancellation, a deadline, or another event. This implies `coroutine_switch`. A forced reschedule of a known-ready task is a switch but not a park waiting for readiness. |
| 4 | `thread_switch` | The running OS thread can explicitly yield to the OS scheduler while remaining runnable. Classify the attempt even if the scheduler immediately runs the same thread. A runtime park that makes the thread wait is classified as `thread_block`. |
| 5 | `thread_block` | The running OS thread can be put to sleep or parked while waiting for an event, resource, timeout, or other thread. A contention path that may park is enough. |

Level order defines a **permission preset**, not an execution implication.
For example, a user-space executor can switch tasks without entering the
kernel. A syscall that waits contributes both `kernel_entry` and
`thread_block`, not a synthetic coroutine event. A busy loop, a successful
non-waiting lock attempt and a syscall mode transition are distinct from
scheduler yield. The model makes no lock-free, wait-free, latency or
termination promise. OS preemption, interrupts, asynchronous signals and
incidental hardware or OS faults are outside these bounds; code that
deliberately uses a trap as a kernel interface counts as `kernel_entry`.
An intentional runtime call or backend-inserted helper on the modeled
invocation path is not exempt merely because it was not written in source.

### Contract spelling and canonical form

The current language admits one optional scheduling clause on a callable
contract. All five names are reserved only in the clause. Its grammar is:

```text
SchedulingClause = "effects" "{" [Base] [Exclusion] "}"
Base             = "allows" "(" [EffectList] ")"
                 | "allows_up_to" "(" EffectName ")"
Exclusion        = "forbids" "(" EffectList ")"
EffectList       = EffectName {"," EffectName}
```

At least one directive is required. Reject duplicates in a list, unknown
names, multiple base directives and multiple exclusions. Whitespace has
no semantic effect. Normalize in this order:

1. `allows(...)` chooses an explicit set, including known-empty
   `allows()`. `allows_up_to(x)` chooses levels 1 through x, inclusive.
   A clause containing only `forbids` starts with all five names in
   this edition.
2. Enabling `coroutine_wait` also enables `coroutine_switch`. Expand
   exclusions as follows and subtract them from the base:

   | Excluded name | Removed names |
   | --- | --- |
   | `kernel_entry` | `kernel_entry` only |
   | `coroutine_wait` | `coroutine_wait` only |
   | `coroutine_switch` | `coroutine_switch`, `coroutine_wait`, `thread_switch`, `thread_block` |
   | `thread_switch` | `thread_switch`, `thread_block` |
   | `thread_block` | `thread_block` only |

   The broader exclusions are policy shorthands, not claims that OS
   operations perform coroutine switches. Redundant exclusions are valid.
3. Store the resulting set as a mask. Bits 0 through 4 correspond to
   levels 1 through 5. All higher bits are invalid in this edition.
   Reject imported masks containing `coroutine_wait` without
   `coroutine_switch`. Rule absence means no declared bound; it is not a
   zero mask. An unknown invocation has no usable bound and cannot meet
   a strict bound merely because its metadata is absent.

For example, `allows_up_to(coroutine_wait)` together with
`forbids(kernel_entry)` is identical to
`allows(coroutine_switch, coroutine_wait)`. It allows a coroutine to
suspend in a user-space scheduler, but neither a syscall nor OS-thread
blocking. `forbids(thread_block, coroutine_wait)` instead bans both kinds
of modeled waiting while leaving explicit yields and kernel entry
available if their actual invocation paths do not wait.

Use the existing function `contracts` and `contract_rules` records.
Add one rule kind `scheduling_effects`, with exactly one such rule per
function contract, no error label or dynamic check boundary, and
`RulePredicate.scheduling_effects = 7`. Its message
`SchedulingEffectBound` has one required logical member, Protobuf
`optional uint32 allowed_mask = 1`. The enclosing oneof and presence of
`allowed_mask` distinguish an explicit zero from malformed data and
the absence of a rule. The rule uses the existing rule primary key,
contract reference, and graph relationships; the normal rule and
contract hashing consumes the normalized rule, never the source
spelling. The current unified repository admits this arm.
Existing contracts, signatures, packages and hashes are not rewritten.
The accepted callable signature `effects(suspends)` stays a separate
type-level restriction for stackful suspension; it does not assert an
OS-thread or kernel effect bound.

**Current MCP transport and implementation.** Supply a clause string as
one element of `put_contract.rules`, for example
`{"kind":"scheduling_effects","predicate":"effects { allows() }"}`.
The ChangeSet parser accepts the grammar above, normalizes before hashing
and stores `{"scheduling_effects":{"allowed_mask":0}}` as the logical
predicate for this example. The canonical clause printer uses an explicit
`allows` list in level order. Raw protobuf JSON uses
`schedulingEffects.allowedMask`. A stored predicate object is invalid as
MCP clause input. Omit the entire rule to leave a bound undeclared.

Current publication checks closed synchronous scalar control, comparisons,
value transfer, exact local and selected package calls, checked unary
scalar forwarding applications, local scalar computations and bounded
nonmovable stackful scalar package tails on supported native targets.
Each provider must discharge its declaration and the
binding must meet its public contract. Callers see the retained public
premise, including the bound in a checked callable parameter. For a scalar
computation, activation and capture analysis distinguishes cold construction
from polling. A potential wait contributes both coroutine bits. The
intrinsic ban on inline thread blocking applies even to an all-effects
permission. The admitted stackful tail forwards a single synchronous
call with Copy arguments. It has no suspension checkpoint or owned cleanup.
Both success and a declared scalar failure return a completed outcome.
The selected closure, checker revision, canonical rule and
native profile enter the existing effect evidence.

On Linux x86-64 the compiler also checks closed synchronous record
constructors, affine updates and static cleanup. The target binding of
the associated operation supplies the public requirement. An empty
release contract supplies no scheduling guarantee. Charge the selected
public effects on destruction, including early failure and destruction of
completed subobjects during partial initialization. A borrow or successful
transfer retains the selection without running cleanup at the handoff.

The compiler refuses declarations where it cannot check all helpers and
exits. Examples include general stackful bodies, coroutine-owned cleanup,
resource cleanup, external callbacks,
recursion, foreign operations and startup. No syscall annotation is admitted by this transport.

### Classification in the LLMLang execution model

The table gives effects inherent to the stated path. Also compose any
additional effects of the actual executor, platform, cleanup, wakeup,
allocation, adapter or IO implementation. No row grants unchecked
permission to call an operation in a context forbidden by the concurrency
model.

All coroutine execution intervals, stackless and stackful, have an
intrinsic upper bound equivalent to `forbids(thread_block)` on inline
execution. Intersect it with the effective contract; an explicit
permission or executor policy cannot widen it. Ordinary synchronous
OS-thread execution does not acquire this bound merely by using the same
callable. Check admission at the coroutine boundary and compose effects
over all reachable inline paths, including callbacks, cleanup and native
bindings. A separately submitted native operation is checked in its own
execution context; the coroutine is checked for its submission, wait and
result-handling paths.

| Execution path | Inherent effects and boundary |
| --- | --- |
| OS-thread spawn, then ordinary synchronous computation | Spawning another thread is not itself a yield or park of the caller. A native creation call contributes its kernel-entry and other admitted effects. Joining a live thread can contribute `thread_block`; the child entry and teardown have their own bounds. |
| Stackless `async` construction and submission | A cold computation's body is not executed during construction or enqueue. Check argument/capture evaluation, admission, wakeup and failure cleanup on the submitting path. Check the body when polled. An `await` that can park contributes `coroutine_wait` and `coroutine_switch`; a proven immediately-ready path needs neither unless the operation forces rescheduling. |
| Stackful normal call and deep park | A direct call is not a scheduling action by itself. A suspending callee can park the same fiber through nested frames; propagate its effects to the caller. A user-space machine register/stack switch does not establish `kernel_entry` or `thread_switch`. |
| `Yield` and successful `SwitchTo` | `coroutine_switch` without an inherent readiness wait. A rejected placement leaves the execution interval unchanged. Resuming a moved task on another worker is a task placement change, not an explicit yield by an OS thread. Account separately for mechanisms the chosen executor actually invokes. |
| Coroutine `WaitUntilSet`, `WaitFor`, `WaitForFast` | Waiting while unready contributes both task effects. The normal force-yield ready path still has `coroutine_switch`. A proven ready success of `WaitForFast` can omit both; absent that proof take the union of reachable paths. The selected wait machinery may have additional effects. |
| `BlockingWait`, `BlockingGet`, blocking foreign call | A waiting path contributes `thread_block`, not a LLMLang coroutine switch; add `kernel_entry` if reached. A bound that would allow the effect still cannot override the ban on inline thread blocking in coroutine execution or on a worker required by the producer. |
| Scope exit and cancellation cleanup | Account for actual settlement, including waits on normal, error and cancellation paths. Coroutine settlement can park; a synchronous driving wrapper can block or run work inline per its contract. A cancellation request alone is not settlement or a switch, but its wakeup path may have effects. |
| Blocking offload and indirect callbacks | If the submitting task waits cooperatively, charge its task wait effects, not automatically the helper's `thread_block`. Validate the delegated callback and its settlement separately. Inline callbacks and reentrant callbacks are part of the invoking path and must be included. An executor that may execute inline must account for both paths; its inline fallback cannot admit a possibly blocking helper in a coroutine. |
| Thread- and fiber-local access and result taking | Access or taking an already available result has no inherent scheduling effect. Include lazy initializers, callbacks, synchronization and disposal. A non-suspending borrowed callback is not automatically non-blocking. |
| Synchronous FFI and C callbacks | Stay within the permitted synchronous execution interval and do not cross a suspension or task cancellation exit. Classify kernel entry, OS yield and blocking via verified or explicitly admitted boundary evidence; a C signature alone establishes none of these exclusions. |

### Transitive checking and reuse

Analyze reachable typed control flow with exact call targets or required
contract bounds. Union effects over paths, including cleanup, implicit
drops, unwinding and callbacks. An optimization or fast-path annotation
does not remove a branch from the bound unless a checked condition
establishes its unreachability at this use. Treat unknown paths
conservatively. For recursive local bodies without explicit summaries,
compute the least solution of the monotone union equations on each
strongly connected component. Seed native or unresolved edges with
admitted bounds or unknown; an SCC cannot assume its own claimed bound
as evidence. Local inferred summaries are not implicit public guarantees.

For an exact direct call inspect the applicable checked summary or the
exact implementation and its contract. For a binding or indirect or
higher-order call, callers use the required/public bound; admitted
providers and callback values must show their effective bounds are
subsets. An omitted or unknown public bound cannot satisfy a stricter
required bound. A legacy callable can only cross that boundary through
an adapter or admitted evidence establishing the requested bound. A
changed provider under the same public bound needs its own conformance
check, not a new effect premise in the caller.

Report the missing or disallowed effect, call-site/operation and the
first relevant call path or unknown boundary it reaches. Reject a claim
a relevant backend or verifier cannot check. Apply the same rule to
workspace verification, commit admission and native emission, including
backend-inserted helpers. Version the effect semantics and include the
canonical bound and actual dependencies in obligation identities. Proof
reuse may rely on current admitted summaries for public contracts; a
changed consumed native fact or effect semantics invalidates dependent
evidence. Record the platform facts only where relied on, not on all
callers of a portable public bound.

A checked callback's required contract can carry scheduling bounds. Binding must establish those bounds for the provider, and calling code uses the checked interface rather than assuming tighter bounds from an erased implementation. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

### Native syscall annotations

Extend the existing native syscall boundary catalog; do not create a
second registry or reinterpret its existing descriptive `effects`.
The native trap contributes `kernel_entry` even if an entry annotation
is absent, revoked or unusable. Annotate the remaining scheduling
behavior at the pinned wrapper boundary and separately account for
wrapper code outside the admitted native operation.

Use the adopting catalog profile `llmlang-linux-syscall-contracts/v4`.
Add `RecordedSyscall.scheduling = 9` of message type
`SyscallScheduling` with these complete new fields:

| Record/field | Protobuf | Constraint |
| --- | --- | --- |
| `SyscallScheduling.fallback` | `SchedulingEffectBound`, tag 1 | Optional admitted bound covering every case not covered by an applicable refinement. Absent is unknown. Every present native bound includes `kernel_entry`. |
| `SyscallScheduling.cases` | repeated `SyscallSchedulingCase`, tag 2 | Optional refinements keyed by the existing outcome's command-group ID. Unique keys, canonical order by group ID; only valid for a registered `profiled_commands` outcome. |
| `SyscallScheduling.sources` | repeated string, tag 3 | Nonempty unique sorted immutable evidence URLs with anchors for the bounds, including any exclusion of internal sleeps. |
| `SyscallSchedulingCase.group` | string, tag 1 | Required, nonempty exact group ID already present in the enclosing outcome. |
| `SyscallSchedulingCase.bound` | `SchedulingEffectBound`, tag 2 | Required present, with a valid mask including `kernel_entry`. |

For this first profile only registered command groups can refine a
fallback. A new mode or argument condition needs an admitted selector
and schema extension, not a free-form assertion. Validate the selector's
reachable values using the same normalized command and platform
assumptions as the existing boundary. If several cases are possible,
union their bounds with the fallback for any value not covered. An
uncovered value with no admitted fallback or an unrecognized selector
yields unknown beyond the known kernel entry. An absent scheduling field
on an existing wrapper likewise provides no negative guarantee. Do not
change any revoked entry shape. Include the new field in the canonical
catalog digest of the adopting profile; retain exact wrapper, provided
contract, raw primitive, target/ABI, kernel provenance and admission
checks. A new annotation is evidence only after admission of that
catalog. Importing a package cannot self-authorize a claim about a
kernel or foreign implementation.

A registered `sched_yield` can be described by a bound that includes
`kernel_entry` and `thread_switch`. A futex wait command includes
`kernel_entry` and `thread_block`; waking a different thread does not by
itself block the caller, but exclusion of all internal blocking requires
evidence for the exact route. Dynamically selecting between futex wait
and wake cannot erase the wait bound. Likewise `O_NONBLOCK` says the
receive path will not wait for socket data; it does not establish the
absence of internal sleeps or other effects. A public socket adapter may
expose a tighter bound only when the exact admitted implementation
satisfies it.

## Implementation and acceptance

1. Add parsing, normalization, edition and profile validation, hashing and
   round-trip tests. Equivalent clauses must hash identically, zero must
   survive round-trip, and unannotated legacy rows must remain distinct.
2. Implement transitive effect composition and provider/required checks.
   Test recursive graphs, indirect callbacks, cleanup and native/foreign
   unknowns. A provider with a wider bound must be rejected; substituting
   a conforming provider under an unchanged bound must preserve the
   portable caller summary.
3. Validate coroutine and OS-thread lowering. Cover cold versus polled
   work, ready versus pending and forced-yield waits, userspace
   `SwitchTo`, coroutine settlement, an OS-thread join, explicit
   blocking offload and inline fallback. Check rejection in both stackless
   and stackful bodies even if their declared bounds permit blocking,
   and acceptance of explicit offload and permitted native blocking.
   Exercise indirect calls and cleanup, not just emitted annotations.
4. Adopt syscall bounds for a minimal admitted Linux profile before
   expanding coverage. Test a raw trap under forbidden kernel entry,
   a permitted and rejected explicit OS yield, futex command unions,
   an unresolved command, and rejection of an unsupported
   non-blocking-socket claim. Import/export the new catalog and verify
   legacy, missing and revoked annotations cannot grant a stricter bound.
5. Exercise the same cases through verification, commit and native build.
   Check cache invalidation for changed consumed bounds or native
   evidence and ensure code emission cannot add unaccounted scheduling
   effects.

## Alternatives and consequences

A single blocking flag cannot distinguish taking an OS thread off the
run queue from parking a task, or either action from entering the kernel.
A strictly linear permission syntax alone cannot express a user-space-only
coroutine, so the ladder is a shorthand over a set with exclusions.
Trusted boundary evidence is needed for some native operations; ordinary
API documentation or a successful timing test does not establish a
negative effect guarantee. This decision sets no OS fairness, scheduler
latency, interrupt masking, lock-free progress or syscall authorization
policy.
