# ADR-037 — Function contracts and unified compilation and verification

- **Status** — Accepted design
- **Source decisions** — [ADR-037](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/037-scalar-contract-language.md) · [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md) · [ADR-086](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/086-function-case-proofs.md) · [ADR-087](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/087-typed-exit-projections.md) · [ADR-091](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/091-conditional-function-effects.md)

## Contract semantics and shared compilation pipeline

Use a typed, manifest-scoped canonical signature and typed contract rules from the same resolved language definition used for compilation. Type-check each function contract against the exact signature of its subject or required call; one rule set may apply to multiple compatible signatures. The owning package manifest supplies the language edition and registered component digest. Contract kind and the normalized typed rules enter contract identity as specified below. A verifier may define and version a supported fragment of the language.

The grammar below describes the scalar predicate fragment. Apply later accepted rules for typed exits, conditional effects and supported numeric types within their admitted editions.

## Scalar rules and predicate grammar

### Decision

[ADR-076](076-target-profile-capability-bitset.md) defines the edition-gated static rule `only_features` for any contract kind. Its canonical textual feature set participates in contract identity and is checked over the executable subject's exact reachable closure. It is not a scalar Boolean predicate. Register the adopting rule and encoding before interpreting it in an edition.

| Rule kind | Required fields besides `kind` | Meaning |
| --- | --- | --- |
| `requires` | `predicate` | Defines which inputs the caller may supply. |
| `ensures` | `predicate` | Constrains the successful result for admitted inputs. |
| `error_declaration` | `error_label` | Declares one named error outcome. |
| `error_guard` | `error_label`, `predicate` | Constrains when an already declared error is allowed. |

A predicate is a Boolean expression string or a JSON Boolean.
Preconditions and error guards can read parameters. Postconditions can
also read `result`, with the type specified by the signature. Each group
of predicates is a conjunction. An empty conjunction is true. A declared
error without guards is allowed throughout the input domain. When its
guards hold, the error is permitted. The implementation can also succeed
if its result satisfies the postconditions. Outcomes consist of either a
typed success value or a declared error label without a value.

#### Predicate expressions

| Form | Operands | Result |
| --- | --- | --- |
| Integer literal | Decimal digits, with optional digit separators | Mathematical integer |
| `True`, `False` | Boolean literals | `Bool` |
| Parameter, `result` | Name in scope | Mathematical integer or `Bool` |
| `-x` | Integer | Integer |
| `x * y`, `x + y`, `x - y` | Integers | Integer |
| `quotient(x, y)` | Integers | Integer |
| `<`, `<=`, `>`, `>=` | Integers | `Bool` |
| `==`, `!=` | Two operands of the same sort | `Bool` |
| `not`, `and`, `or` | Booleans | `Bool` |

Parentheses group expressions and delimit quotient arguments. Precedence
from strongest to weakest is literals, names, groups and quotient calls,
unary minus, multiplication, addition and subtraction, comparisons,
`not`, `and`, then `or`. Binary arithmetic at the same precedence
associates to the left. A comparison chain is a conjunction of adjacent
comparisons, so `0 <= x < 10` means `(0 <= x) and (x < 10)`. The expression
checker rejects names outside the clause scope, mismatched operands, and
other expression forms. The current checker uses a native expression parser
with a restricted set of checked nodes. The table specifies the expression
forms of this profile.

Values of type `I64` at the function boundary range from `-2^63` through
`2^63 - 1`. Predicates interpret these values and all intermediate
arithmetic as mathematical integers. The total function `quotient`
truncates toward zero and returns zero when its divisor is zero. Program
arithmetic remains checked and can produce `ArithmeticOverflow` or
`DivisionByZero`. Predicate evaluation has no program side effects.

##### Scalar contract quality before body verification

A guard permits an error. To require `DivisionByZero` at a zero divisor,
require a nonzero divisor for success while still admitting zero as input.
For `(left: I64, right: I64) -> I64`, restricting the dividend to
nonnegative values also excludes the signed minimum divided by minus one.

```json
[
  {"kind":"requires","predicate":"left >= 0"},
  {"kind":"ensures","predicate":"right != 0 and result == quotient(left, right)"},
  {"kind":"error_declaration","error_label":"DivisionByZero"},
  {"kind":"error_guard","error_label":"DivisionByZero","predicate":"right == 0"}
]
```

In a profile adopting these checks, analyze each scalar contract in its
provided, public or caller-required role after type-checking its rules
against the resolved signature and before proving body conformance. A rule
set without a resolved signature has no quality verdict. Use only the typed
input and result domains and the contract rules, independently of any
implementation. The initial analysis covers Boolean and fixed-width
integer predicates with the four rule kinds `requires`, `ensures`,
`error_declaration` and `error_guard`.
Other rules retain their own checks. If an unmodeled rule may change these
domains or outcomes, report the affected analysis as `UNSUPPORTED`.

Let `P(x)` conjoin the preconditions on a typed input tuple, `S(x,r)` the
postconditions on a typed success result, and `G_e(x)` the guards of
declared error e. Each empty conjunction is true. Let `V(x)` mean that
some representable result r satisfies `S(x,r)`. The disjunction of guards
over no declared errors is false. Use mathematical predicate arithmetic
while enforcing the boundary types, including the range of r.

| Check | Question | Consequence in the adopting profile |
| --- | --- | --- |
| Inhabited domain | Does any x satisfy `P(x)`? | Required. Reject a proved empty domain. |
| Outcome coverage | Does every x satisfying `P(x)` satisfy `V(x)` or at least one `G_e(x)`? | Required. Reject a confirmed gap. |
| Success and error overlap | For each e, can `P(x) and S(x,r) and G_e(x)` hold? | Report a witness for each confirmed overlap as a warning. |
| Multiple errors | For each distinct pair e, f, can `P(x) and G_e(x) and G_f(x)` hold? | Report a witness for each confirmed overlap as a warning. |

Bind diagnostics to the candidate revision, contract role and hash, resolved
signature, language semantics, check and relevant rule identities. For an
overlap, replay the input and both permitted outcomes against the typed rules.
For a gap, confirm the input passes the preconditions, every error is excluded
and **no** typed result satisfies the postconditions. One unsuccessful result
cannot establish a gap. Report an empty domain without inventing a witness.
An inconclusive query, timeout or unconfirmed witness yields `UNKNOWN`.
Neither sampling nor a failed witness search proves coverage.

Use the same checks in `verify_workspace` and `commit_workspace`. Failure,
missing evidence, `UNKNOWN` or `UNSUPPORTED` for a required check prevents
publication. Report inconclusive advisory checks separately. Intentional
alternatives remain legal without a waiver. Never rewrite a rule, narrow a
precondition or impose error priority to clear a warning. These checks do
not establish agreement with user intent, uniqueness of a successful value,
termination, body conformance or refinement. This design adds no stored
rule, hash input or historical admission requirement. Support for the
additional checks requires verifier integration.

#### Verification and publication

The implementation pins its **provided** contract. An interface pins its
**public** contract. A direct call pins both the callee implementation and
the **required** contract its caller assumes. All three roles can refer to
the same contract.

1. For every admitted input, the body must produce an outcome allowed by its
   provided contract.
2. For each selected export and exact call dependency, the public or required
   input domain must imply the provider's precondition. On that domain,
   every outcome admitted by the provided contract must satisfy the public
   or required contract.
3. At each call, the actual arguments must satisfy its pinned required
   precondition. The caller may assume the guarantees of that contract for
   the call's outcome.
4. The verifier must establish that each checked input domain is inhabited.
   An empty domain rejects verification.

`apply_change_set` checks and resolves candidate rules before advancing the
revision. The native VCG and direct SMT adapters check the resulting obligations under [ADR-018](018-formal-verification-backends.md#native-verification-ir-and-condition-generation). The server
independently replays candidate counterexamples. A timeout,
unsupported check, or missing proof has insufficient evidence for
publication. `verify_workspace` previews the exact revision, and
`commit_workspace` runs the same verification again before publication.

```mermaid
flowchart LR
    A["Signature and rules in SPG"] --> B["Resolve names and check types"]
    M["Owning package manifest language_version"] --> B
    B --> C["Typed Contract IR"]
    C --> Q["Contract quality in the adopting profile"]
    Q --> R["Revision-bound report"]
    Q --> D["Typed obligations and verification route"]
    P["Function bodies and exact call pins"] --> D
    D --> R
    D --> E["Replay candidate counterexamples"]
    P --> E
    E --> R
    R --> G["Commit decision for the verified revision"]
```

The diagram follows one revision through the adopting verifier. Earlier
profiles proceed from typed IR directly to their proof obligations.
Each contract reference resolves to its exact SPG rules. Confirmed failures
identify the function and violated contract so an agent can revise either.

### Implementation validation

The MCP integration test checks type errors at edit time, typed IR for
comparison chains, checked arithmetic outcomes, and exact callee pins.
It exercises body conformance, provider refinement, call precondition
failures, and independent counterexample replay at commit time. The
language reference and server guide document the authoring syntax and
report shape. [MCP test](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/mcp_e2e.py) ·
[Language reference](../docs/lang.md#contract-rules) · [Server guide](../docs/server.md)

To validate the signature encoding, verify that function and
contract signatures round-trip without a profile prefix, that dependency
signatures use their owning manifest, and that unknown language versions
are rejected before interpreting signatures. Check migrated graph references
and recovered types against the original packages.

For the adopting quality checks, run the following cases through verification
and commit on the same candidate revision.

- Remove `right != 0` from the example postcondition. The input `(1, 0)`
  permits both success with zero and `DivisionByZero`. Expect a warning
  with a valid witness. Restoring the clause excludes success on zero.
  Reject a mutated body that returns zero on that path under the strict
  contract. Keep `(7, -2)` successful with result `-3`.
- Check a contradictory precondition, an unguarded declared error and two
  simultaneously allowed labels. Reject the empty domain and keep overlaps
  advisory. An error-only contract with `ensures False` and one unguarded
  error has full coverage.
- Apply `ensures result == 256` without errors to otherwise identical
  signatures returning `U8` and `U16` in an edition admitting both. Only
  the first has a gap. Check that evidence for the second cannot mask it.
- Force a timeout and an unsupported query separately. Verify that neither
  can satisfy a required check and that an advisory timeout alone cannot
  block an otherwise valid publication. Preserve the previous snapshot on
  rejection.

## Unified compilation and verification

### Decision

#### One language definition and one compiler pipeline

Resolve the owning package's `language_version` and
`language_component_registry_digest` before interpreting its code or
contracts. Read the kind of contract from `contract_kind`. Remove the
semantic `profile` field from contract records and from package creation.
The repository format identifier continues to identify the encoding.

Validate and lower function source and contract rules under that definition
to typed representations in the SPG. The canonical body remains a source
string. The compiler and verifier consume the same resolved function
semantics, including checked operations, control flow, exact call pins, and
observable outcomes. This decision preserves canonical signatures and their
manifest-scoped interpretation.

Use a single package compilation path. It selects the public roots and
reachable functions, resolves target-specific providers through bindings,
and emits the target artifact. Target selection supplies the architecture
and OS to that pipeline. It does not change how contract predicates are
interpreted. The first implementation can retain the Rust emitter. LLMLang
arithmetic, errors, and effects must follow the resolved language
semantics through that emitter.

```mermaid
flowchart LR
    M["Manifest language version"] --> S["Resolve and type-check the SPG"]
    B["Source bodies and contracts"] --> S
    S --> C["Compile reachable bodies"]
    S --> V["Prove body and call obligations"]
    T["Target and exact bindings"] --> C
    T -->|"Target-dependent obligations"| V
    C --> A["Build artifact"]
    V --> R["Evidence for the exact revision"]
```

The graph is common to both operations. The exact target, resolved binding,
and provider identify target-specific binding and conformance checks.
They are not automatically premises of the caller's body proof.

#### Body conformance

For each function, prove that executions from admitted inputs produce
outcomes allowed by its provided contract. At a call through an interface, prove the public contract's preconditions
for the actual arguments, and use only its public guarantees in the
caller's body proof. Separately, check that the provider selected by
the binding conforms to its provided contract and refines the public
contract, including that it requires no stronger preconditions. Check
public refinement at exports and applicable invariants at their declared
state boundaries. An exact direct call retains its implementation pin
and applicable required contract.

A different eligible provider of the same interface does not invalidate
the caller proof when its callable signature, contract, and other proof
inputs and consumed premises are unchanged. Require applicable evidence
for the replacement provider before admission. Treat `arch` and `os`
as selection constraints, not as evidence that a proof is platform
dependent. Include platform facts in proof identity only when the
obligation relies on them, for example on a foreign ABI. A function-body
obligation can consume a platform fact only if every registered target
permitted by the function's declared `arch` and `os` guarantees it.
An empty scope supplies no platform premises. A partial scope suffices
when it guarantees the particular fact. For example, `os = linux` does
not establish the Linux x86-64 System V ABI. Refuse the obligation with a
diagnostic when the fact cannot be established from the declared scope
and the supported semantics. Build targets, binding versions, and
selected bindings cannot narrow the scope for that proof. Continue to
check binding compatibility and provider conformance in the selected
target context. A portable caller can use the public contract of a
bound `Read` without inheriting the provider's syscall ABI.
A conservative cache miss does not imply the old proof depended on the
target, and an existing target-scoped receipt does not become portable
without validating its premises.

Determine verification support from the typed constructs and available
evidence. A system-facing primitive needs a model or evidence expressing
the guarantees available to callers. Record assumptions at that boundary
and propagate them to the result. Report an unproved obligation with its
source and contract references. Missing support results in `UNSUPPORTED`,
and an unresolved proof results in `UNKNOWN`. Confirmed counterexamples
reject the relevant obligation.

Validate the complete candidate SPG during `apply_change_set`. Evaluate
verification for the exact revision in `verify_workspace` and
`commit_workspace`. Obtain current obligations for the candidate from
the local generation cache only when all inputs to the versioned generator
match the current resolved inputs. Otherwise generate the obligations
again. Resolve relevant contracts, types, semantics, modes, direct pins,
and binding premises against the same candidate and dependencies used for
publication. A portable caller entry uses a binding's callable signature
and public contract. The selected provider still needs its own applicable
conformance and refinement evidence.

For mandatory fresh verification, regenerate the selected obligations and
execute the applicable checks anew. Prior evidence cannot discharge those
checks. The following reuse rules apply outside that scope.

Look up proofs using a separate key for the exact canonical query.
Validate current premise evidence, including the declared scope for each
platform fact the obligation needs. Validate the applicable toolchain
path or recheck the certificate against that query. A change in the proof
toolchain can invalidate a verdict while preserving generated obligations.
Use a matching run from `verification_runs` as a proof candidate.
Check an attached certificate against the current exact query with the
admitted checker before calling the solver. A verdict-only run requires
owner-private confirmation of the exact row, query, and applicable
toolchain. Missing or inapplicable evidence leaves the obligation on its
ordinary proof route. Generation entries and verdict provenance stay
outside the package.
[Proof cache rules](029-caller-scoped-verification-obligations.md#proof-cache-admission)
Run proof search for unresolved obligations and evaluate process
cases under their execution policy. Publication requires evidence for
every required obligation under the applicable policy. Preserve the
prior snapshot and dump when that check fails.

#### Storage and migration

The `CONTRACTS` row has `contract_hash` (digest and primary key),
`contract_kind` (required string, one of `function`, `structure`, or
`domain`), `state_signature` (typed state signature, present only for a
structure or domain), `user_request_texts` (list of strings), and
`review_records` (list of records). Rule ownership and the
`CONTRACT_RULES` composite key `(contract_hash, rule_hash)` stay the same.
The contract identity covers its kind, state signature when applicable,
sorted rule identities, and language definition. Request texts and review
records remain package metadata.

For function contracts, use the checked function's signature to type-check
its provided contract, the applicable public contract, and any required
contract at a call. A rule may refer to a subset of the parameters and to
`result` in a postcondition. A contract can apply to multiple signatures
when its rules type-check in each context. Report typed Contract IR by
`ImplHash` and `ContractHash`. Verification evidence applies to the exact
implementation and obligation.

The `INTERFACES` row has `interface_hash` (digest and primary key), `name`
(required string), and `public_contract_hash` (required foreign key to a
function contract). Its identity covers the name and public contract hash.
A binding selects the implementation and supplies its callable signature.
Bindings of the same interface can have different signatures. Applying a
binding type-checks public rules against the selected implementation for
supported signatures. Verification checks refinement in that same context
before publication. Through MCP, `put_contract` takes rules and
`put_interface` takes a name and public contract reference.

### Alternatives and consequences

A package-level switch would retain two independent definitions of how
bodies reach compilation and verification. Using the same typed bodies
instead makes compiler and verification coverage explicit and allows
effect-free code and platform-bound calls to coexist in one package.
Extending proof support for mutable state and external effects requires
semantic models at those boundaries.

### Validation before claiming support

- Create one source-backed package whose exact revision can be verified,
  committed, reloaded, and built through MCP. Check that the executable
  observes the proved return and error semantics.
- Introduce a body that violates its provided contract and check that the
  verifier identifies the function and contract before any package write.
- Put a provable function and an external call in the same package. Check
  the supported obligation and report the exact external obligation when
  its evidence is missing.
- Use the balance transfer example to check nonnegative balances, journal
  reconciliation, conservation, and unchanged state on refusal. Include a
  mutation that publishes an inconsistent state and require a counterexample.
- Count obligation generation and proof search through `verify_workspace`
  and `commit_workspace`. Outside forced scope an unchanged admissible verdict can skip both.
  A proof-tool change can require new proof search with the same generated
  obligations. An unrelated edit need not invalidate independent obligations.
- Refuse a record layout obligation with empty scope or `os = linux`
  alone and accept it under a scope that guarantees the exact layout.
  Reuse portable proof results for matching queries on different scopes.
- Select two providers for the same public interface on different targets.
  Preserve a portable caller proof under unchanged premises, check both
  providers separately, and refuse a replacement that does not refine
  the public contract.
- Verify migrated package references and compare previous and migrated
  executable behavior on the same target.

The v9 draft removes the labels and supports a shared checked body for
fixed-width integers and `Bool` code. The balance transfer proves the private
function used to compute both resulting balances. The entry point checks
journal reconciliation at runtime. Proof support for the full entry point,
mutable state, and external effects remains open.

Verification of mixed packages records unresolved native boundaries and
checks independent scalar obligations. The native trust policy and the
distinction between formal evidence and finite process observations are
specified in [ADR-040](040-native-primitive-contracts.md) and
[ADR-032](032-program-package-main.md#executable-process-cases).

### Static initialization under ADR-062

Resolve the selected pure nullary call and verify its exact result, refinement, construction, termination and infallibility before installing any value. Track only consumed premises for reuse.

## Typed exit projections and pure result matching

### Decision

Keep existing scalar operators, mathematical arithmetic, type checks and
boundary ranges. Resolve every expression against the exact signature at
each use. Recognize projection names in call position. This decision defines
no new table, wire tag, error label or permission.

#### Slice observations

`len(s)` is the immutable entry extent of a named synchronous borrowed slice,
including in `requires` and `ensures`. It observes no element. Initially admit
only initialized `&[U8]` and `&mut [U8]` with fixed extent in the closed
memory domain of ADR-037. Keep its provenance, disjointness, loan and
ownership requirements. An empty slice still needs a valid binding.

`post_at(s, i)` denotes the element at mathematical integer index `i` in
the completed value exit, before the synchronous loan ends. Resolve `s` to
its entry binding. Compute `i` from pure entry terms and the permitted
result, independently of exit memory. Use a typed indexed observation in
the verification IR with state `Entry | Exit`, binding, index and resolved
element type. Only `Exit` has this surface form. Reserve entry element
projection and other element types for separate decisions. A `U8` observation
embeds in mathematical integers with range 0 through 255.

On every path demanding the element, prove the binding still denotes live
storage, `0 <= i < len(s)`, representable address calculations and definite
initialization at exit. Establish these independently of the observed value.
A logical observation performs no program access, creates no permission and
discharges no source read or write obligation. Never supply a default value
for an undefined observation.

Type-check both operands even on unreachable paths. Demand the left operand
of `and` and `or` first. Demand the right operand only when the left is true
for `and` or false for `or`. Other operators demand their operands, with
comparison chains expanded in source order into adjacent comparisons joined
by `and`. Preserve order and demand conditions through normalization and
lowering. Separate rules have no evaluation order.

#### Pure result matching

Use the existing constructor patterns in a pure expression. For example,
the following condition bounds a returned index. Establishing that it is the
first occurrence requires additional evidence.

```text
ensures match result { Some(i) => i < len(bytes), None => True }
```

Initially allow `match result { pattern => expression, pattern => expression }`
in value postconditions and value effect guards. Require exactly one arm per
constructor, `Some(x)` and `None` for `Option<T>` or `Ok(x)` and `Err(e)` for
`Result<T,E>`, in either order. A payload pattern is a fresh identifier or
`_`. Reject missing, duplicate, overlapping or mismatched constructors.
A binding has its constructor's exact payload type and exists only inside
that arm. Check all arms against one common result sort. Demand only the
selected arm. Initially allow Boolean and integer arm results and scalar
payload bindings. Use `_` for unit or opaque payloads only when their exact
typed domains and validity are established independently. Otherwise report
`UNSUPPORTED`. No nested matches, moves, calls, cleanup or resource acquisition
occur in these expressions.

`Some`, `None`, `Ok` and `Err` are values. For example,
`match result { Ok(_) => True, Err(_) => False }` selects a value case.
Only a separately declared language error has an error label and no result.
A constructor scan of a body cannot determine the contract's outcome domain.

### Separate outcomes from exit constraints

1. Classify each `ensures` before simplification. A clause without an exit
   observation is a pure value constraint. Initially accept an exit clause
   only as `post_at(s, i) == v` or `g or post_at(s, i) == v` with pure
   Boolean `g` and pure integer `v`. Every use of `post_at` requires explicit
   `outcome_effect` rules, even if a guard makes the observation unreachable.
   Reject exit observations in entry rules, error guards, effect guards and
   bounds. Report other mixed forms as `UNSUPPORTED` without dropping or
   reordering operands.
2. Build `P` from typed entry validity and preconditions. Build `A` from
   pure value postconditions over entry and typed result, or the conjoined
   guards of the selected declared error. Include all permitted constructor
   payloads. Keep entire exit clauses and effect guards outside `A`.
   Preserve unguarded errors and overlap diagnostics. Prove that `P` is
   inhabited and every entry satisfying `P` admits some `A`.
3. If any `outcome_effect` rule is present, require exactly one matching
   block for each entry and outcome satisfying `P` and `A`. Otherwise skip
   block coverage. A pure `match` postcondition still constrains the result
   and adds no frame guarantee. An explicit block with no clauses has empty
   read and write sets.
4. For each permitted pair prove definedness on demanded paths and existence
   of **at least one common exit state** satisfying all applicable equalities,
   frame, initialization, type and resource constraints together. Multiple
   states may qualify. Separate witnesses for individual constraints do not
   suffice. If a pair has no such state, reject the contract even when another
   result or error remains possible.
5. At a call, establish entry rights for every possible branch before relying
   on return facts. Verify each feasible source trace and its actual exit.
   Check every access, including a write later restored. Clients reason over
   all permitted exits. Refinement must preserve the required inputs, access
   bounds and guarantees. Unresolved obligations cannot establish conformance.

### Worked example and equivalence criterion

For `(dst: &mut [U8], prefix: USize, byte: U8) -> USize` use

```text
ensures (prefix >= len(dst) or result == prefix + 1)
ensures (prefix < len(dst) or result == prefix)
ensures (prefix >= len(dst) or post_at(dst, prefix) == byte)

outcome_effect value when prefix < len(dst) {
    writes dst[prefix..prefix + 1)
    initializes dst[prefix..prefix + 1)
}
outcome_effect value when prefix >= len(dst) {}
```

Let `p` be the entry prefix, `n` the entry extent and `D` the initialized
entry sequence. Prove both implications between these exit guarantees and
the [existing relation](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/src/server/sequence_proof.rs) on the full domain.

| Condition | Result | Exit sequence |
| --- | --- | --- |
| `p < n` | `p + 1` | `D` with only element `p` replaced by `byte` |
| `p >= n` | `p` | `D` |

In the first case the endpoint fits because `p + 1 <= n`. The equality fixes
the selected element and the frame preserves every other element. In the
second case the frame is empty of writes and no element or increment is
demanded. Include empty storage, one byte, exact end, oversized prefixes
and maximum `USize`. Adding `requires prefix <= len(dst)` would lose inputs.
Prove physical address representability, entry permissions and actual access
traces separately from the sequence equations. A byte may already equal
the requested value. Neither equality nor `writes` proves an actual store.

### Identity, review and adoption

Preserve existing predicate spelling in rule identity and the existing
function contract envelope with kind, null state signature, edition, registry
digest and sorted distinct rule hashes. Preserve ordered operands and arms.
Use deterministic typed IR with resolved binding identities, observation
state, constructor, scoped payload type and demand conditions. Bind the exact
signature and semantic versions to proof evidence. Never reinterpret existing
bytes or reuse a proof across changed premises.

[ADR-038](038-composite-language-version.md) fixes the meaning of each
component revision. The [language definitions](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/src/library/language_version.rs)
include `2.5.8.1.1` for callable effects and `2.5.9.1.1` for exact layouts.
The isolated `2.5.8.2.1` fixture changes only effects for ADR-037 tests.
It does not define these expressions.

| Component in registry order | Existing or test revision | Allocation for a future combined definition |
| --- | --- | --- |
| `syntax` | 2 | Allocate a fresh revision for projection and match grammar. |
| `core_semantics` | 5 | Allocate a fresh revision for conditional definedness and arm selection. |
| `type_system` | 8 and 9 | Allocate a fresh revision distinct from both for element typing and scoped payloads. Specify inherited layout rules explicitly. |
| `effects_execution` | 1, with 2 used only by the fixture | Allocate a fresh revision distinct from both for conditional effects and exit observations together. |
| `modules_packages` | 1 | Retain revision 1 while module and package semantics remain unchanged. |

Allocation of the four immutable revisions remains open. Before activating
an edition, specify which layout rules it inherits, review the exact
combination and adopt the definition. This decision assigns no numbers,
registers no edition and changes no existing admission decision.

Require independent implementation review and all existing edition
checks before enabling these forms. Keep `append_initialized_byte` until
bidirectional equivalence, source traces, caller and refinement checks and
migration of affected identities and references have been verified in that
edition. Keep existing refusals for unsupported cases.

### Acceptance tests

- Check the worked example and a different function with renamed and reordered
  parameters. Reject a wrong slot, wrong value, overrun, unauthorized read,
  uninitialized observation and write followed by restoration outside the frame.
- Check a pure `match` without effects and verify that it adds no frame.
  Reject `post_at` without explicit effects. With effects, reject missing
  or overlapping blocks for a permitted outcome.
- In the worked example, replace the exit clause with
  `prefix >= len(dst) or post_at(dst, prefix + 1) == byte`. This form fits
  the grammar. At the last valid prefix of a nonempty slice, the demanded
  index equals the length. Reject the undefined observation.
- Report `post_at(dst, prefix) == byte or prefix >= len(dst)` as
  `UNSUPPORTED` at the language boundary. Only a lower-level definedness
  check should construct the reversed expression directly. On an empty
  slice its left operand demands an undefined element before the guard.
- For a writable initialized one-byte slice and a `USize` return, use
  `ensures result <= 1` and `outcome_effect value when True { writes dst[0..1) }`.
  Add two separate rules, `ensures result != 1 or post_at(dst, 0) == 0`
  and `ensures result != 1 or post_at(dst, 0) == 1`. Each is feasible alone.
  Reject the combined contract because result 1 has no common exit.
  Result 0 still allows multiple exit bytes.
- Exercise both constructors of each sum and a returned `Err` alongside an
  independent language error. Preserve overlapping language errors. Reject
  out-of-scope bindings, swapped payload types and ill-typed unreachable
  arms. Keep unmodeled nominal payload semantics unsupported.
- Round-trip the new expressions and verify identity changes for changed
  operands, guards or constructors. Replay old byte and hash vectors and
  confirm that existing editions still reject the new expressions.

## Conditional effects

### Decision

Allow a function contract to specify, for each permitted return, which caller-visible bytes may change, which become initialized, and what happens to each existing affine authority. Apply the same relation to a checked source body and to a separately authorized external assumption.

### Existing rules remain in force

* The [architecture RFC](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/RFC.md) and ADR-061 place external guarantees in package functions. A scoped external guarantee is an explicit `ASSUMED` premise. Universal primitives stay independent of platform details.
* ADR-037 lines 69–76, 138–156 and 278–284 retain scalar outcome semantics and require a separate decision for memory and effects. In `draft/src/server/changes.rs`, `check_foreign_scalar_predicates` compiles four scalar rule kinds for supported signatures. This does not check footprints or grant assumptions.
* ADR-052 governs access and lifetimes. ADR-065 governs authority and cleanup. ADR-040 keeps provider evidence separate. No dependency on proposed ADR-085 composition. Existing state contracts, scheduling rules, `abi_result_range`, and the target restrictions on `foreign_effect` and `foreign_abi` in `draft/src/library/c_abi.rs` stay intact.

### Rule

Reuse `requires`, `ensures`, `error_declaration` and `error_guard`. Add one structured function rule kind, `outcome_effect`, only in a newly adopted language definition. The following compact notation describes the accepted semantics. It does not define a new MCP wire format or change an existing language version. No author-supplied trust switch is introduced.

```text
outcome_effect <value | error Label> when <guard> {
    reads <region>
    writes <region>
    initializes <region>
    retain <authority>
    consume <authority>
    quarantine <authority>
}
```

A block contains zero or more clauses. Repeated reads, writes and initialization clauses form unions. Empty sets are the default within a block. A region is `parameter[lo..hi)` within a synchronous borrowed U8 slice. Bounds and guards use mathematical scalar expressions over entry values, with the additional pure projection `len(parameter)` from the immutable entry extent. Only a value branch may mention `result`. An authority is a resolved existing owned parameter or owned field of an admitted resource kind. A zero-length footprint never grants validity to an invalid pointer. The authority's acquisition identity comes from the caller. No integer denotes authority. Other layouts, escaping loans, new acquisition, authority transfer to a new location, changing extents and concurrent mutation are outside this fragment.

A declaration using this rule must have a closed, typed set of all visible borrowed regions and owned resources. Derive it from the signature, ownership context and applicable profile. An unaccounted ambient effect, callback or alias makes this fragment inapplicable. Without this rule there is no new frame guarantee. Existing specialized contracts retain exactly their existing meaning.

### Meaning for one completed call

1. Before the call, prove all preconditions on the actual arguments. Establish provenance, extent, lifetimes, permissions, ownership and absence of conflicting loans. Prove the entry permissions required by **every possible branch** before using any return fact. Reject possible mutable overlap unless disjointness is proved. The call cannot justify its own preconditions.
2. For every applicable branch prove `0 <= lo <= hi <= len(parameter)` in mathematics and representability of the corresponding address calculations. Empty ranges access nothing. Read sets bound possible observations of entry bytes and require initialization. Write sets bound possible writes and require exclusive access. Reading newly written bytes requires a separate definite-initialization proof. A write set by itself promises neither a write nor initialization.
3. Within the declared memory domain, bytes and initialization bits outside the write union equal their entry values, including through aliases. Within it, forget contents absent a proved postcondition. Require the initialization set to be a subset of the write union. Its bytes must be initialized on return. An initialized slice must still satisfy its full type invariant. Do not silently treat raw, potentially uninitialized memory as such a slice. No frame over the kernel, file position or other unmodeled state follows.
4. Require exactly one disposition per exposed owner per feasible case. Retain leaves the same live authority in its original owned location with its obligations. Consume requires an admitted release and removes that authority once. Quarantine forbids use, recovery and retry except through existing admitted reconciliation. It cannot prove cleanup. Unaffected disjoint owners stay unchanged. Join by preserving each branch's disposition. End synchronous loans at return. No claim about progress, trap, process death or unwinding follows.

### What must be checked

Let P be entry validity and the preconditions. Let A be the existing allowed outcome relation, including typed value postconditions or the conjoined guards of the chosen declared error. An unguarded declared error remains permitted throughout P. Distinct error labels and value outcomes may overlap on inputs under ADR-037. Preserve its diagnostics.

* Prove P inhabited and every P admits some A. For **each** (entry, outcome) satisfying P and A, require exactly one matching effect block for that outcome. Coverage is over all permitted results, not one witness per input. Reject a missing case or overlapping same-outcome blocks. An effect guard may never narrow A. Reject ill-typed clauses even in unreachable cases.
* For each such pair require a well-formed possible exit state satisfying all postconditions, frames, initialization and ownership together. Check this against the independent scalar outcome domain before assuming the effects. Contradiction must not eliminate an outcome. A result-dependent permission whose universal entry check cannot be established is unusable.
* For a source implementation verify every feasible trace's actual reads, writes and release operations as well as its exit relation. A write followed by restoration still counts. For a client reason universally over all admitted exits. For provider refinement prove the public precondition suffices, permitted accesses do not expand and resulting guarantees imply the required ones, including resource disposition. Reject confirmed violations. Report `UNSUPPORTED` for an effect outside the checked fragment. Neither unsupported semantics nor unresolved obligations can yield a proof.

### Examples and limits

**Existing source.** `draft/src/server/byte_update.rs` and `draft/docs/lang.md` around line 431 already cover `append_initialized_byte(dst, prefix, byte)` for `(&mut [U8], USize, U8) -> USize`. Keep that predicate. Its precise result and byte equality are stronger than the following footprint projection for a body that does not read entry bytes.

```text
outcome_effect value when prefix < len(dst) {
    writes dst[prefix..prefix + 1)
    initializes dst[prefix..prefix + 1)
}
outcome_effect value when prefix >= len(dst) {}
```

The first guard implies the endpoint is representable. The second branch evaluates no increment, even at the word maximum. The old predicate still establishes the assigned byte and exact return on each branch. Its final-state equality alone cannot establish the trace restriction.

**Conditional prefix.** For a function with an exclusive initialized byte slice dst, USize count and a USize return, use the entry projection in `requires count <= len(dst)` and retain `ensures result <= count`. With a declared error E, the following specifies a provider that may change only the returned prefix on success and nothing on E.

```text
outcome_effect value when True {
    writes dst[0..result)
    initializes dst[0..result)
}
outcome_effect error E when True {}
```

A provider permitting partial writes on error needs an explicit error footprint, for example `writes dst[0..count)`. It cannot satisfy the stronger empty frame. This example grants no foreign buffer permission.

**Resources.** For a release with an owned parameter owner, an admitted consuming-on-both-outcomes profile can use `outcome_effect value when True { consume owner }` and `outcome_effect error E when True { consume owner }` if E is a declared error. A retaining profile must instead name the retained authority and expose a usable recovery channel. ADR-065's selected Linux rule is scoped to its protected owners. It does not follow from a numeric result.

In particular, [`libc::close`](../packages/libc/README.md#descriptor-operations) (`465535529e0074e5b041e5f10527172ca8c8218c07da89f880c9dfc70b38f837`) has `close_with_errno(fd)` and a scalar fd. Its 0 and −1 are both **value** returns. They cannot be relabeled as language errors. The current errno slot is ambient and the raw fd does not identify an owner. Keep `draft/src/server/errno_adapter.rs` and its separate requirements. This rule cannot derive slot exclusivity, descriptor consumption or successful kernel closure from that function. The package blobs under `draft/packages/libc/` are `6229a2ef5d3fd0214f59a342aabe8ee75706e547` (functions.dump) and `5880734eb8f6079e9e70ea89951e4753901cef5e` (contract_rules.dump).

### Identity and evidence

Use the unified function contract envelope in the [verification plan](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/plan-verification.md). Preserve kind, null state signature, language version, registry digest and sorted distinct rule hashes. Encode the outcome tag and label, canonical parsed guard, resolved parameter names and field paths, effect kind and interval expressions in each rule. Use deterministic structural encoding, reject duplicate clauses and sort unordered sets. Preserve operand order. Resolve types against each exact signature separately. No self ImplHash, selected version, run ID or review verdict enters the contract. No reinterpretation of existing bytes.

Use [ADR-018](018-formal-verification-backends.md#native-verification-ir-and-condition-generation) for typed obligations and [ADR-018](018-formal-verification-backends.md#self-hosted-solver-and-certified-checker) for evidence. Bind the exact query, polarity, assumptions and semantic versions to the checked result.

At each use independently check the exact declaring package/version, signature, rule and contract IDs, selected implementation, binding, target/profile, layouts, symbol or operation, applicable artifact and environment provenance. Bind these and actual argument and authority substitutions to the obligation and checker context. Rebinding invalidates stale evidence even if the contract is unchanged. A package declaration alone cannot authorize an axiom. Record the external premise and its provenance transitively as ASSUMED. Source consequences remain conditional. External conformance and execution qualification remain separate.

### Implementation boundary

At adoption, the test-only prototype generates counterexample queries for a fixed initialized byte-slice update. It checks guard partitions, interval bounds, initialization containment and final contents outside the write union under that model. It assumes the update relation and exclusive initialized storage. It does not inspect execution traces, establish physical address safety or resolve live ownership. A structural fingerprint grants no proof, provider qualification or execution permission.

### Acceptance criteria in Memory

Check unchanged legacy scalar overlaps and byte-update answers. Exercise zero, one, exact end and maximum prefix, short successful writes, declared errors, consuming and retaining outcomes and alias-visible frames. Reject a one-byte overrun, reading an uninitialized byte, write then restore outside the footprint, missing error case, overlapping value guards, impossible initialization, contradictory postconditions, use after consume, stale loans, forged numeric ownership, and retry after quarantine. Change only guard or bounds and require a different contract identity. Reorder set members and require the same identity. Rebind unchanged syntax to another provider and require fresh applicability evidence. Missing scope or premise must fail closed. No test may convert an assumed ABI into an implementation proof.

## Concrete function cases

### Decision

Authors may include zero or more `function_case` rules in a provided,
public or caller-required contract. Each example states an independently
chosen expectation for one tuple of arguments. Contracts without examples
retain their existing meaning. Prefer applying an existing theorem
over duplicating its coverage with tests.
The verifier must neither launch the subject nor interpret it for this
check, including on failure or timeout. A separate `process_case` retains
its own execution policy. No existing verification gate changes.

Start with deterministic, pure, loop-free functions over Boolean and
fixed-width integer scalars with checked operations and acyclic calls
within this fragment. Reject unsupported subjects, including external
effects, recursion and composed contracts. Resolve each use
against its actual signature. One contract may serve several roles.

| Role | Meaning of a declared case |
| --- | --- |
| Provided | Prove the outcome for each implementation providing the contract. |
| Public | Establish the guarantee for each provider bound to the interface. Interface callers can use it through that public contract. |
| Caller-required | Establish the guarantee for the callee selected by the pinned call. The caller can rely on it through that requirement. |

A declaration introduces a claim. A caller proof that uses the claim
remains conditional until the matching provider evidence is checked.
No case can justify itself, directly or through a dependency cycle.

#### Logical records

These example rules for signed 64-bit division assume a separate
declaration of DivisionByZero.

```json
[
  {"kind":"function_case","predicate":{"args":[-7,2],"expect":{"ok":-3}}},
  {"kind":"function_case","predicate":{"args":[1,0],"expect":{"error":"DivisionByZero"}}}
]
```

Use the existing tables. All hashes below are SHA-256 digests expressed
as 64 lowercase hexadecimal digits. The complete logical rows for this
kind follow. Absent fields must carry no value.

| Table | Fields and constraints |
| --- | --- |
| CONTRACT_RULES | Composite primary key (`contract_hash`, `rule_hash`). Both hashes required. The first references CONTRACTS and must identify a function contract. Required text `kind` is `function_case`. Required object `predicate` has the shape below. Optional text `error_label` and `check_boundary` are absent. |
| VERIFICATION_OBLIGATIONS | Required primary key `obligation_hash`. Required text `kind` is `function_case`. Required `verification_context_hash` identifies the retained inputs, including the role. Required `caller_impl_hash` and conditional references follow below. Optional `struct_impl_hash` is absent. |

Implementation hashes reference FUNCTIONS and contract hashes reference
CONTRACTS. Use the following fields for each role. Omit all other
conditional references. Keep ordinary compatibility and refinement
obligations separate.

| Role | `caller_impl_hash` | Additional references |
| --- | --- | --- |
| Provided | Provider | Read the provided contract from the provider row. |
| Public | Bound provider | `public_contract_hash` identifies the interface contract. Verify the interface and binding retained in context. |
| Caller-required | Actual caller | `callee_impl_hash` identifies the provider and `caller_required_contract_hash` identifies the requirement. Verify both against the resolved call edge. |

The predicate has exactly two required fields. `args` is an ordered array
of literals, one per parameter, including an empty array for zero parameters.
`expect` is an object with exactly one field, either `ok` with a result
literal or `error` with the nonempty text label of a declared error.
Accept JSON Booleans and exact decimal integers in the resolved type's
range. Reject floating-point syntax, coercions, duplicate keys, unknown
fields and duplicate input tuples within a contract. Preserve full integer
precision. An error carries no value.

Dispatch by rule kind. Hash the kind and canonical predicate including
argument order, literal kinds, outcome tag and payload. Include the rule
hash in the contract's sorted rule identities. An edit can therefore change
contract and implementation pins. Register the versioned grammar, dedicated
predicate wire variant, canonical codec and hash domains before enabling import or authoring.
Existing profiles reject this kind. This decision allocates no wire tags.

#### Claim and diagnostics

For arguments a and expected tagged outcome e, prove

```text
P_role(a) AND P_provider(a) AND wp_total(provider_body, outcome = e)(a)
```

P_role and P_provider conjoin the ordinary preconditions of the contract
in use and the provider's own contract respectively. Establish both
without assuming the case. The total weakest precondition requires every
path from that input to terminate safely with exactly e. A declared error
is a terminating outcome. A trap, divergence or different error violates
the claim. Cases leave ordinary input domains unchanged. Retain universal
body, refinement and call compatibility checks independently of cases.

Also report whether the ordinary rules of the contract in use
determine e. Let A(a) contain all representable successes satisfying
every postcondition and every
declared error whose guards hold. Check both membership of e and absence
of alternatives. An empty set or excluded expectation conflicts with the
case. If e and another outcome are allowed, report ambiguity and continue
with the body proof. A model of an alternative permitted by a weak contract
alone cannot refute the implementation.

For instance, a zero-divisor guard permits DivisionByZero. A postcondition
that allows success with zero on that input leaves two alternatives.
Requiring a nonzero divisor for success removes that ambiguity when no
other error is permitted. A proved case remains valid under an ambiguous
specification if the body proof and all other required checks succeed.

#### Modular proof construction

1. Reuse a checked theorem for the same provider, arguments and outcome
   when its premises hold. Alternatively, instantiate a total conformance
   proof with A(a) = {e}, using refinement or compatibility to transfer
   the provider guarantee to the role in use. Both routes require input
   admission. Neither requires reopening the provider body.
2. Otherwise specialize the subject's typed Verification IR at a. Generate
   conditions for every path, including checked arithmetic and error
   propagation. At each call prove the pinned required precondition under
   the path condition. Introduce a fresh outcome and prove the continuation
   for every outcome allowed by that requirement. A case visible through
   the pinned contract fixes the outcome only where the path proves that
   the actual arguments equal the case tuple. Otherwise retain all
   alternatives or split the proof on equality.
3. Discharge each call premise using the exact provider's checked body
   conformance, termination and compatibility with the pinned requirement.
   For interface dispatch also check the binding and public refinement.
   Check each consumed case theorem against that provider. Ordinary
   compatibility alone cannot establish a case. Resolve dependencies
   transitively. A weak requirement may need a
   stronger proved lemma exposed through a revised call contract. Never
   silently assume private provider facts or use cyclic justification.

For example, let `twice(x) = inc(inc(x))` propagate errors. Suppose the
required contract guarantees success with x + 1 for x below I64_MAX and
the provider has a checked total proof. The same proof supports both calls.

```mermaid
flowchart TD
    L["Checked inc theorem and compatibility"] --> A["40 below maximum gives Ok 41"]
    L --> B["41 below maximum gives Ok 42"]
    A --> B
    B --> T["twice at 40 gives Ok 42"]
```

Each use has its own range check. If the contract promises only an increase,
42 no longer follows from that inequality alone. Two public cases for
40 and 41 guaranteeing Ok(41) and Ok(42) respectively would suffice
through the verified interface. They imply no exact value at 43.

#### Evidence and reuse

Derive one obligation per resolved contract use and rule. Hash the kind,
applicable references and context for its identity. Bind the context to
the role, contract and rule hashes, provider contract, applicable binding
or call edge, resolved signature, language and target semantics, generator version
and consumed premises. Report by obligation hash so cases cannot overwrite
one another. Record attempts in the existing verification run history.
Keep the source, typed IR, generated goals, exact solver queries, polarity,
assumptions, dependency proofs and checker versions traceable.

Check premise consistency and independently verify each proof.
A solver verdict or historical success row alone cannot prove a case. Confirm a refutation against formal source semantics without
running the subject. Distinguish excluded inputs, proved mismatches and
unresolved goals. Missing, conditional, unsupported, stale or inconclusive
required evidence blocks admission. A timeout gives no counterexample.

Revalidate the dependency closure on reuse. A changed provider behind a
stable interface needs applicable provider and binding proofs. Reuse a
caller derivation only if its subject, context and consumed premises still
match. A changed direct pin can change the caller itself. The claim covers
one source call and conveys no executable or operating system guarantee.

### Adoption checks

Before activation, independently check generated obligations against source
semantics. Round-trip both outcome tags and integer limits. Reject malformed
records, conflicting tuples and old-profile imports. Check two cases on one
body, an excluded input, a wrong rounding result, a permitted extra error,
a missing termination premise and a reused callee with two argument checks.
Check a contract with no cases and one shared across all three roles.
Replace a public provider with one that violates the case. Reject a proof
that assumes a case on unequal arguments or relies on itself transitively.
Remove one call check, swap a rule or provider, replay a stale certificate
and force a timeout. None may yield an unsupported success. Verify that no
case path invokes a process runner or subject interpreter.
