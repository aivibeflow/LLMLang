# LLMLang syntax

This reference covers the syntax implemented in the current checkout. The scalar verifier accepts braced source bodies and structured bodies through MCP Change Sets. Native source uses Rust-shaped syntax with braced function bodies. The owning package's language version selects the available constructs and their meaning. A dialect defines their source spelling and lowers to the shared typed Semantic Program Graph (SPG). [Architecture RFC](../RFC.md) · [Syntax dialects](../adr/022-syntax-dialects-and-shared-semantics.md)

## Scalar MCP authoring

The Change Set operation `put_function` takes a `signature` string. Use `I8`, `I16`, `I32`, `I64`, `U8`, `U16`, `U32`, `U64`, and `Bool` with the spacing shown below. The server stores that canonical string and uses the owning package's manifest to select the language definition.

```text
(value: I64) -> Bool
```

A `canonical_body` is a braced source string. The server also accepts a nonempty array of structured statements as Change Set shorthand and renders it to source before storage. The notation below uses `EXPR`, `THEN`, `ELSE`, and `REF` as placeholders for the structured form.

| Kind | JSON shape |
| --- | --- |
| Integer or Boolean | `["i64", -7]` or `["bool", true]` |
| Variable | `["var", "value"]` |
| Binary expression | `["bin", "<", EXPR, EXPR]`. Uses the operators described below. |
| Call | `{"callee_impl_hash": REF, "required_contract_hash": REF, "arguments": [EXPR]}`. Use an empty array for zero arguments. |
| Local binding | `["let", "name", EXPR]` |
| Return | `["return", EXPR]` |
| Explicit error | `["fail", "DivisionByZero"]`. Represents `builtin__fail` and is allowed by the server only in `builtin`. Supported labels are `ArithmeticOverflow`, `DivisionByZero`, and `InvalidInput`. |
| Branch | `["if", EXPR, THEN, ELSE]`. Each branch is an array of statements. `THEN` is nonempty and `ELSE` may be empty. |

Use an existing server identity (64 lowercase hex digits with an optional `sha256:` prefix) or `{"local":"request-id"}` for an object created in the same Change Set. A call pins both the callee implementation and the contract the caller relies on. A function separately pins its provided contract. An exported interface names its public contract, and a version binding selects the implementation. Use the identities returned by the server for MCP calls and resource reads. Direct calls must form an acyclic graph. [Server schemas](../src/server/main.rs) · [Runnable MCP examples](server.md)

### Source bodies

Pass the body string to `put_function` and pass the signature string separately.
For a function with signature `(value: I64) -> I64`, this body returns
`value + 1` on the declared input domain `0 <= value <= 10`.

```rust
{
    let shifted = value + 1;
    if value == 0 { return 1; }
    return shifted;
}
```

The braced scalar dialect supports decimal integer literals with optional digit
separators. Unsuffixed literals use I64. Use lowercase suffixes such as `i16`, `u32`, and `u64` for
typed integer literals. The dialect also supports negative signed literals, Boolean literals `true` and `false`,
parentheses, names, binary operators, immutable `let` bindings, explicit `return`,
and `if` with optional `else` or `else if`. A `let` or `return` ends with a semicolon.
Direct calls use `call("implementation_hash", "required_contract_hash", args...)`,
where the two quoted values are existing lowercase SHA-256 identities.
Structured bodies additionally support local references in the same batch and
the explicit error statement for the `builtin` package. The server retains
source text in `canonical_body` and uses its typed lowering for validation,
verification, and dependency analysis. [MCP example](server.md#verify-a-scalar-workspace)

### Fixed-width integer conversions

An immutable binding converts its integer initializer to its annotated type.
If the target range contains the whole source range, the conversion always
preserves the value. Otherwise the verifier must prove that the value lies
within the target range on this path. For example, `let b: I8 = a;` for an
`I16` initializer must prove `-128 <= a <= 127`. Boogie uses the exact required contract of each
pinned callee and the conditions that hold on the path to the binding.
An unavailable or unsuccessful proof blocks both commit and native
compilation. The proven conversion emits a cast without a range check.

Use `narrow_<type>(value, mode)` for an explicit conversion, with the lowercase target type matching the binding. The mode selects one of two behaviors.

| Body | Behavior |
| --- | --- |
| `let b: I32 = narrow_i32(a, runtime);` | Check the range and return `ArithmeticOverflow` if the initializer is outside it. Declare this error in the provided contract. |
| `let b: I32 = narrow_i32(a, disable);` | Retain the low bits of the target width. Interpret them using the target's signedness. |

Each explicit conversion requires a matching rule in the function's
provided contract. Its binding name identifies exactly one explicit
conversion in that body.

```json
{"kind":"conversion_check","predicate":{"binding":"b","level":"runtime"}}
```

The author selects the same level in the body and the contract. Calls,
returns and arithmetic keep exact type matching. Assign a narrowed value to
a named binding before using it at those sites.
[Verification diagnostics](server.md#verify-a-scalar-workspace)

### Executable scalar semantics

For an input tuple of the declared types, a function evaluates to either
`Return(value)` of the declared result type or `Error(label)`. The executable
profile has no mutable state, loops, recursion, or foreign effects. Evaluation
of a supported typed body terminates because statement blocks are finite and
the direct-call graph is acyclic. Input values use `Bool` or one of the signed and unsigned fixed-width integers.
Arithmetic operands have the same type.

1. Evaluate expressions left to right. A local initializer binds an immutable
   value in the remainder of its block. A local name cannot shadow an existing
   binding. Branch-local bindings disappear when control leaves the branch.
2. Evaluate a binary expression's left operand and then its right operand.
   Propagate the first error. Integer `+`, `-`, `*`, and `/` compute their
   mathematical result and produce `ArithmeticOverflow` if it is out of range.
   Division by zero produces `DivisionByZero`. Nonzero division truncates toward
   zero, including the range check for `(-2^63) / -1`. Equality requires operands
   of the same type. Ordering comparisons require integers.
3. For a branch, evaluate its Boolean condition and then only the selected
   block. A return or error exits the function immediately. Fallthrough is
   allowed from a branch to the remainder of its function. A complete typed
   function must return or fail on every path.
4. A direct call evaluates arguments left to right, then runs the exact callee
   with those values in a fresh environment. Its outcome propagates through
   the caller's expression. Verification requires the arguments to satisfy
   the exact caller-required contract before the call.

The scalar reference evaluator replays reported counterexamples using these
outcomes and exact callee pins. [Reference evaluator](../build/server/scalar_verification/runtime.py)

### Contract rules

A `put_contract` operation takes an array of rules. The server takes the parameter and result types from each checked function, so a single contract can apply to different signatures when its rules type-check for each. `requires` and `ensures` have a `predicate`. `error_declaration` has an `error_label`. An `error_guard` has both and refers to a declared error. Multiple predicates for one outcome are conjoined. An error declaration with no guards admits that error anywhere in the contract's input domain. Optional `user_request_texts` records the request prose alongside the formal rules. Use parameter names in all predicates and `result` in `ensures`. The contract parser reserves `result` and `quotient` as parameter names.

```json
[
  {"kind":"requires","predicate":"left >= 0"},
  {"kind":"ensures","predicate":"result == quotient(left, right)"},
  {"kind":"error_declaration","error_label":"DivisionByZero"},
  {"kind":"error_guard","error_label":"DivisionByZero","predicate":"right == 0"}
]
```

Predicate values can be JSON Booleans or Boolean expression strings. The predicate language supports comparisons, including chains, `and`, `or`, `not`, and mathematical integer `+`, `-`, `*`, and unary minus. Use `quotient(a, b)` for the totalized quotient, which truncates toward zero and returns zero when `b` is zero. Program arithmetic can fail. The example rules apply to the `divide` signature with `left` and `right` as `I64`. The precondition excludes the signed division overflow case. [Historical Scalar Contract IR](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/CONTRACT-IR.md) · [Server rule adapter](../build/server/scalar.py)

### Process cases

An ordinary entry point can also have a provided or public `process_case`
rule. Its `predicate` is an object containing a case ID, the IDs of the
requirements it exercises, the exact argument vector, stdin, and the
expected process observation.

```json
{
  "kind": "process_case",
  "predicate": {
    "id": "T-0001-01",
    "requirements": ["R-0001-01", "R-0001-02", "R-0001-03", "R-0001-05"],
    "args": [],
    "stdin": "",
    "stdout_sink": "capture",
    "stdout": "48656c6c6f2c20776f726c64210a",
    "stderr": "",
    "exit": 0
  }
}
```

Each stream or argument value is lowercase hexadecimal bytes. Arguments
exclude the executable name and cannot contain NUL. An empty string
denotes zero bytes. The stdout sink is `capture`, `full` for `/dev/full`,
or `broken_pipe` for a pipe with no readers. Specify exact stdout for
`capture` and omit it for a failing sink. Specify stderr when its contents
are part of the expected result. A successful case must specify stderr.
Use a numeric exit code or `nonzero`; the latter admits SIGPIPE only with
the broken-pipe sink. IDs are unique within the selected entry point.
Process cases supply finite evidence and can be combined with formal
contracts for functions called by the entry point.
[Running process cases](server.md#verify-executable-contracts)

### Contract IR and verification

The server checks each rule against the function signature and produces
`llmlang-contract-ir/scalar-v1`. It contains ordered `parameters`, the
`returns` type, `requires` and `ensures` predicate lists, and an `errors` map
from declared labels to guard lists. Each list is a conjunction, including
the empty conjunction, which is true. A declared error admits just that
label when its guards hold. Preconditions and error guards may read only
inputs. Postconditions can also read `result` for a successful return.

Unsigned type names are `U8`, `U16`, `U32`, and `U64`.
Explicit unsigned literals use `u8`, `u16`, `u32`, or `u64`.
For example, `255u8` has type `U8`, and `U64` ranges from zero
through `18446744073709551615`.

Each expression has an `op` and a `type` of `Bool` or mathematical `Int`.
Literals carry `value` and integer literals use decimal strings. Variables
carry `name`. Other operators carry ordered `args`. I64 parameters and
results are range-bounded at the program boundary. Predicate arithmetic can
refer to mathematical integers outside that range. Comparison chains are
lowered to conjunctions of adjacent comparisons.

```mermaid
flowchart LR
    C["Typed signature and contract rules"] --> I["Checked Contract IR"]
    S["Source body or structured body"] --> P["Typed program and exact call pins"]
    I --> V["Boogie obligations and Z3"]
    P --> V
    V --> R["Revision-bound MCP verification report"]
    P --> E["Reference execution for counterexample replay"]
    E --> R
```

The verifier checks three properties. For every input admitted by the
provided contract, execution must return a value satisfying the success
clauses or produce a declared error whose guards hold. For refinement, the
public input domain must imply the provided input domain, and every outcome
admitted by the provided contract on public inputs must satisfy the public
contract. At each direct call, the checked argument values must satisfy the
caller-required precondition, with a refinement check for the selected callee.
The verifier checks that the public and provided domains are inhabited.

`verify_workspace` reports the Contract IR keyed by implementation hash and
then by SPG contract hash in `report.report.contract_ir`, alongside the verified revision and the exact
caller/callee pins. `VERIFIED` is a result for the exact revision, resolved
language definition and verification backend.
Timeout, unsupported constructs, and solver failures retain their respective
statuses. A fully verified source workspace can be committed and built.
[Verifier](../build/server/scalar_verification/verify.py) · [Verification architecture](../adr/018-formal-verification-backends.md)

## Structure declarations

LLMLang `1.5.8.0.0` defines structure declarations, their canonical references, and
version-selected structure catalogs. The owning package's manifest must use that
language edition; earlier editions reject structure rows and canonicalization.
[ADR-054](../adr/054-structure-operations-and-object-behavior.md) · [Structure layout](../adr/021-structures-and-data-layout.md) · [Relational projection](../adr/028-structure-relational-projection.md)

A canonical declaration payload is stored in the `structures` table under the
exact declaration identity (`struct_impl_hash`). It has exactly the fields
`name`, `fields`, `parents`, `field_access`, `copy_policy`, and `contract_hash`;
lists keep declaration order and are empty when a category has no entries.

| Field | Form |
| --- | --- |
| `name` | Qualified identifier with at least one dot, for example `geom.Point`. Unique among the structure names selected in its package version. |
| `fields` | Ordered entries `{"name": Identifier, "type": TypeDescriptor}`. Own names are unique and distinct from every parent alias. |
| `parents` | Ordered entries `{"name": Identifier, "struct_impl_hash": Hash}`. Aliases are unique. The by-value parent graph is acyclic. |
| `field_access` | `open` or `owner`. |
| `copy_policy` | `structural` or `forbidden`. Parent prohibitions propagate. |
| `contract_hash` | Optional exact reference to a `structure` contract; present exactly when the row column is set. |

A `TypeDescriptor` is either a registered scalar kind of the edition (`Bool`,
`Unit`, the fixed-width integers, the edition's floating-point kinds, and the
SIMD edition's fixed-shape types such as `Vector<U8,16>`) or an exact structure
reference object. The chosen hash-reference spelling is the canonical JSON
object `{"struct_impl_hash":"sha256:<64 lowercase hex digits>"}`. In canonical
signature text the same spelling appears as the compact JSON descriptor, for
example a receiver-shaped parameter
`(self: {"struct_impl_hash":"<64 hex digits>"}, amount: I64) -> I64` with no
spaces inside the descriptor. Authored names resolve
once against the version-selected catalog (`structure_bindings`) and are
canonicalized to exact references before staging; names that the catalog does
not select are rejected.

The declaration carries three identities. The structural identity hashes the
aggregate kind and the ordered member kinds (parent structural identities
followed by own field kinds) and is independent of names, contracts, and
representation. The type identity hashes the structural identity plus the
normalized representation requirements (`representation` `default` or `c`,
optional power-of-two `alignment`, optional `packed` requiring `c`). The
declaration identity hashes the type identity and the canonical payload
including its parent pins, nested references, and contract pin. Target layouts
are derived separately per build profile and do not change the language
declaration.

Round trip through the golden spelling: a declaration whose field type names a
catalog-selected structure stores the exact reference; a signature parameter
that receives the structure spells the same object; a child declaration pins
its parent by the same object; and a nested field repeats it through the
referenced declaration. Import validates every pin against the dependency
closure and recomputes all three identities from the stored rows.

### Records, field access, and ownership

LLMLang `1.5.8.0.0` adds the record surface for structure editions: record
literals, checked field projections, reads and writes, owned and borrowed
record values, and derived target layouts. Everything in this section is
edition-gated; packages on earlier editions reject the forms. The record
surface lives in the native source dialect, so a record function is any
function whose signature names a structure or a borrow of one.

#### Record literals

A record literal names the structure by its catalog spelling (`::` instead of
the declaration's dots) and initializes every member, parents first, in
declaration order:

```text
let pair = trace::Pair { left: a, right: left + 1 };
```

Valid literal members are exactly the declared members (parent aliases first,
then own fields), in declaration order, each initialized exactly once. The
value of a member may be any expression of that member's type, including
another literal, and consumes (moves or copies) its operand. Later
initializers can read earlier initialized members through their locals:

```text
let left = a;
let right = left + 1;              // reads the initialized left
trace::Pair { left: left, right: right }
```

Invalid literals:

```text
trace::Pair { right: a, left: a }              // out of declaration order
trace::Pair { left: a, left: a, right: a }     // duplicate initializer
trace::Pair { left: a }                        // missing initializer
trace::Pair { left: a, right: a, extra: a }    // unknown member
trace::Missing { }                             // name the catalog does not select
```

Construction from the fields is reserved to the declaring package when the
declaration carries `field_access: owner`; other packages hold, move, and
borrow such values, and only project them through the owner's operations.
An exact `{"struct_impl_hash":"…"}` reference in a signature grants no
additional access: every projection and construction is checked against the
declaring package of the pinned revision, in the project, dependency,
exact-call, and imported-dump paths alike.

#### Field access and writes

A projection `place.member` requires the member to exist and to be
initialized. Projections through several restricted declarations must
satisfy each restriction on the path. Writes take the form of an assignment
statement whose target is a member path rooted at a `let mut` local or an
exclusive-borrow parameter:

```text
let mut pair: trace.Pair;          // deferred (uninitialized) declaration
pair.left = 1;
pair.right = pair.left + 1;        // reads the initialized left
```

A read of an uninitialized member is rejected, and a record that is not
fully initialized cannot be exposed (returned, passed by value, or copied):

```text
let mut pair: trace.Pair;
pair.right                         // rejected: read of uninitialized member
let mut pair: trace.Pair;
pair.left = 1;
pair                               // rejected: not fully initialized
```

Only record types may defer initialization; scalar bindings require an
initializer.

#### Moves, copies, and borrows

An owned record value moves once. A record is Copy when its `copy_policy` is
`structural` and every parent and field is copyable; `forbidden` propagates
from the components. Copyable records stay usable after a by-value use;
non-copyable records reject any later use:

```text
let seal = trace::Seal { id: 1 };  // copy_policy forbidden
let moved = seal;
seal                               // rejected: use after move
```

Borrowed record values appear as parameter types and as direct call
arguments. The authored signature spelling is `&name` for a shared borrow
and `&mut name` for an exclusive borrow; the canonical text stores the
descriptors `{"borrow":"shared","type":{…}}` and
`{"borrow":"exclusive","type":{…}}`. Borrow arguments take `&place` or
`&mut place` rooted at a local, and the argument's borrow mode must match
the parameter exactly:

```text
fn read(p: &trace.Pair) -> I64 { p.left + p.right }     // shared: reads only
fn write(p: &mut trace.Pair) -> I64 {                    // exclusive: writes
    p.left = 1;
    p.left
}
read(&pair);                                             // shared argument
write(&mut pair);                                        // exclusive argument
write(&pair);                                            // rejected: borrow mode differs
```

A shared borrow authorizes reads only; a write through it is rejected. A
borrow is a temporary call argument and cannot escape its call: reference
forms outside call arguments, closures capturing record values, and moving
a borrowed place are rejected. Declaring a borrow as a result type is also
outside this slice. Borrows of records differ from the built-in
`ReadBlock`/`WriteBlock` borrows, which stay typed against fixed-size
arrays.

#### Receiver operations and bound methods

LLMLang `1.5.8.0.0` adds receiver operations and explicit bound method values
for structure editions. Everything in this section is edition-gated;
packages on earlier editions reject the forms. A method is an ordinary
LLMLang function with an explicit first parameter named `self`, and a
constructor is an ordinary factory with no receiver.
[ADR-054](../adr/054-structure-operations-and-object-behavior.md) · [Bound receiver study](../../research/semantic-representation/RT-05/RT-05-STATEFUL-BOUND-METHOD-2026-11-25.md)

The version-selected public spelling of an operation is the interface name
`<package>.<local-structure-name>.<operation>`: the declaring package of
the receiver's exact revision supplies the first two segments (the package
name and the last segment of the declared structure name), and the
operation spelling supplies the third. Package `probe` publishing an
operation for the structure `probe.Pair` binds the interface
`probe.Pair.sum`. The selected provider must name its first parameter
`self`, declare the exact receiver revision, and take it in a mode the call
can supply.

Both source forms lower to the same typed call, so they carry the same
resolved implementation hash, the same required contract, and the same
obligation rows:

```text
pair.sum()                     // dot form: receiver resolved from its type
probe::Pair::sum(&pair)        // qualified form: the borrow spelled by hand
probe::Pair::sum(p)            // a place that is already a borrow passes through
probe::Pair::make(1, 2)        // a factory is an ordinary qualified call
```

The receiver is evaluated exactly once, before the remaining arguments in
source order. The dot form supplies the checked borrow or move according to
the selected signature: a shared receiver borrows or reads, an exclusive
receiver needs an owned `let mut` place (or the whole place of an exclusive
borrow), and an owning receiver moves the value. The qualified form spells
the same borrows by hand under the ordinary borrow-argument rules. Local
names inside operation bodies may use `self`; the emitted translation unit
renames the receiver under the compiler-reserved `llmlang_` prefix, which
source names cannot use.

Invalid operation forms:

```text
pair.nothere()          // rejected: no selected operation for the receiver
pair.make(1, 2)         // rejected: a factory's first parameter is not self
pair.bump(1)            // rejected under `p: &probe.Pair`: the mode differs
pair.bump(1)            // rejected for an immutable local: needs let mut
s.consume()             // rejected under `s: &probe.Seal`: cannot move it
p.ghost()               // rejected: `probe.Pair.ghost` is bound for probe.Mate
```

The last case is the ambiguity diagnostic: the derived operation path does
not resolve uniquely for the receiver, because the selected provider's
`self` names another revision (a stale receiver after a rebind) or another
structure that shares the local name. There is no lookup through parent
methods, no argument overloading, and no field-to-method fallback: a
declared member always wins over an operation in member position.

An explicit bound method value combines the exact operation with a captured
receiver. The spelling is a member access on a whole local record place
whose member is not a declared member but names a selected operation:

```text
let read = pair.sum;               // shared capture: the value stays callable
let once = read();
let again = read();
let mut add = pair.bump;           // exclusive capture: `let mut` required
let step = add(1);                 // forwarded arguments follow the receiver
let moved = seal.consume;          // owning capture: the receiver moves here
let value = moved();               // an owning value is consumed by its call
```

The capture follows the ordinary ownership rules of the receiver mode. A
shared capture borrows the receiver for the bound value's scope: the
receiver cannot move (unless copyable) and cannot take exclusive receivers
while the value is live. An exclusive capture freezes the receiver
entirely until the bound value's scope ends. An owning capture moves the
receiver at binding time, and the value is consumed by its call. A bound
value cannot be moved away from its binding, and a capture of a temporary
receiver is rejected because the borrow would escape the temporary's
scope:

```text
let moved = pair;                  // rejected while a shared capture is live
let b = probe::Pair::make(1, 2).sum;
                                   // rejected: the temporary's capture escapes
```

Both forms are built with ordinary target bindings: the dot call lowers to
the qualified interface call, and a bound value lowers to a local closure
over the same qualified call. No new ABI mechanism exists.

Intentionally shared mutable backing state between two receivers is not
expressible in this edition: a record field is by-value (a borrow
descriptor is a parameter mode and cannot be stored), borrows are temporary
call arguments, and no interior-mutability abstraction is declared yet
(ADR-054 admits writes through a shared receiver only through such declared
abstractions). Two receivers over one mutable cell therefore require a
separate design decision.

#### Layout

The `c` representation derives the target layout: members occupy consecutive
slots in declaration order, each aligned to its natural alignment (or to one
byte when `packed` is required), the record alignment is the largest member
alignment raised to an explicit `alignment` requirement, and the size ends
on that alignment with the array stride equal to the size. The derivation
runs at build time, stages a `structure_layouts` row keyed by the type,
target profile, and descriptor, and emits static assertions so the emitted
translation unit cannot disagree with the descriptor. The `build_package`
result carries the descriptor of each `c`-representation structure it
defines; the default representation claims no descriptor because its
placement stays a compiler decision. `F80` fields and the SIMD vector kinds
are outside the supported C-layout slice in this stage.

State obligations and composition checks (plan-classes C05–C06), managed
regions with all-or-nothing publication (C07), and ordered parent subobjects
(C08) keep this reference spelling; the reserved region primitives
(`region_admit`, `region_lock`, `region_unlock`, `region_publish`) and the
update protocol they enforce are documented in the server source
(`draft/src/server/regions.rs`) and staged in TODO.md. [Class plan](../../plan-classes.md)

#### Parent subobjects and inherited members

LLMLang `1.5.8.0.0` composes inheritance from ordered parent subobjects.
A declaration lists `parents` entries `{name, struct_impl_hash}`: the alias
names the parent's subobject inside the child, and the exact pin fixes the
parent revision. Parent aliases and own fields are one member surface —
parent aliases come first, then own fields — and a record literal or a
deferred initialization must initialize every parent subobject explicitly,
in declaration order, before the own fields:

```text
let left = trace::Left { d: trace::Base { id: 1 }, m: trace::Mark { tag: 9, kind: true }, extra: 2 };
let right = trace::Right { d: trace::Base { id: 4 }, extra: 5 };
trace::Child { left: left, right: right, own: 3 }
```

Members are reached through their complete path, parent aliases included:

```text
child.left.d.id        // the left parent's base subobject, field id
child.right.d.id       // the right parent's own base subobject — a distinct slot
child.left.m.tag       // two alias levels down
```

The diamond keeps two base subobjects: the two paths to `D` address
different storage, and each parent subobject keeps its exact revision,
contract, and cleanup. A parent's copy prohibition propagates through every
inheritance level, and the derived C layout places the parent subobjects
first, in declaration order, at distinct offsets.

An inherited member name may be used without qualification when exactly one
path reaches it in the parent tree; a name that several paths reach (the
diamond's duplicated `id`, the shared alias `d`) is an ambiguity diagnostic
and must be spelled through its parent path. A name the tree does not carry
is unknown. Composition fields do not join the inherited surface: a nested
value's members stay behind their component path.

```text
child.tag              // accepted: only the left subtree carries `tag`
child.id               // rejected: matches left.d.id and right.d.id
child.d                // rejected: matches left.d and right.d
child.ghost            // rejected: no member of the tree
```

An own field or a parent alias may not redefine an inherited member name —
the declaration is rejected at staging, so every unqualified name is
unambiguous by construction. A child's attached contract names every
contracted subobject's leaves under their complete paths next to its own
leaves (`left.d.id`), and a write to one inherited path derives both the
base's obligations (the leaf owner) and the child's enclosing obligations;
an explicit parent borrow keeps those enclosing obligations as observations
at the borrow boundary.

Invalid forms:

```text
fn f(c: &trace.Child) -> I64 { c.look() }
                                    // rejected: no inherited method selection —
                                    // `trace.Child.look` is not selected; use
                                    // c.left.d.look() on the checked projection
fn g(b: &trace.Base) -> I64 { b.id }
fn h(c: trace.Child) -> I64 { g(c) }
                                    // rejected: no implicit parent conversion —
                                    // argument types match exactly
```

Teardown observes the reverse order: own fields in reverse declaration
order first, then the parents in reverse declaration order, each
subobject's parts recursively. A factory that fails partway through
construction destroys only the initialized parts, in reverse order. There
is no implicit upcast, no inherited method selection, no virtual base, and
no C++ class ABI anywhere in this edition.

### Protocols and exact implementations

LLMLang `1.5.8.0.0` persists dynamic protocols and their exact
implementations (ADR-054, *Explicit dynamic protocols*; plan-classes C09).
A protocol is a versioned set of named callable slots; a protocol
implementation selects exactly one provider function per slot for one exact
receiver revision. Conformance is explicit: the
`put_protocol_implementation` row is the only conformance evidence, and
nothing resolves an implementation by method shape, name, or link order.
Dynamic handles and dispatch build on these rows (see the next section).

#### Slot signatures and the Self placeholder

A protocol slot pins a canonical function signature and a function-kind
public contract. The slot signature carries the restricted `Self` receiver
placeholder as its first parameter, which must be named `self`, with one of
three receiver modes:

| Authored mode | Canonical descriptor | Meaning |
| --- | --- | --- |
| owning | `{"self":"owning"}` | the slot consumes the receiver by value |
| shared | `{"self":"shared"}` | the slot reads the receiver under its permission |
| exclusive | `{"self":"exclusive"}` | the slot may mutate the receiver |

`put_protocol` accepts canonical signature text only, so the canonical
spelling of a shared-receiver, one-argument slot is
`(self: {"self":"shared"}, amount: I64) -> I64`. `Self` is permitted only
in that receiver position; every other parameter and the result use
concrete types (registered scalar kinds, exact
`{"struct_impl_hash": …}` references, shared or exclusive borrow
descriptors of exact references, or arrays of those). Generic slot
signatures are outside the initial protocol subset. A protocol declares at
least one slot, slot names are unique, and the protocol identity hashes the
canonical name and the ordered slot pins under the edition's protocol
domain.

#### Implementations, callable compatibility, and refinement

`put_protocol_implementation` takes the protocol reference, the exact
receiver structure reference, and the total provider map keyed by slot
name. The server stores the provider list in protocol slot order, requires
every slot to occur exactly once, requires every provider to be a
platform-independent function (`arch` and `os` both empty; platform
adaptation happens through ordinary target-selected bindings called by the
portable provider), and checks callable compatibility: the provider
signature must equal the slot signature with the implementation's receiver
revision substituted for `Self`, so a provider is verified with its known
receiver revision. The implementation identity hashes the protocol, the
receiver revision, and the provider list; a new provider is a new
implementation identity and changes the matching evidence.

Verification proves each provider's provided contract refines the slot's
public contract — a provider that strengthens a public precondition
(`provider-precondition`) or weakens a public guarantee
(`provider-guarantee`) is rejected and cannot publish — over the scalar
projection of the provider signature, so slot contracts refer to concrete
arguments and results and never name the receiver's
implementation-specific representation (rules that do report unsupported,
fail-closed). Applicable receiver state obligations ride the concrete
revision's usual duties and are proved by the state verifier. Protocol and
implementation rows live in the `protocols` and `protocol_implementations`
tables of the current repository profile
(`llmlang.spg.tables.v11`); packages without protocol content keep the
published earlier profile, and a reader that only knows that profile
reports its format boundary for the current manifest.

### Dynamic handles and dispatch

LLMLang `1.5.8.0.0` lowers dynamic handles and dispatch (ADR-054, *Explicit
dynamic protocols*; plan-classes C10). A dynamic handle combines one
receiver and one exact admitted protocol implementation for that receiver,
which makes provider selection per value. Everything in this section is
edition-gated; packages on earlier editions reject the forms.

#### Handle construction

The reserved constructor
`protocol_handle("sha256:<protocol_impl_hash>", receiver)` builds a handle
from an exact implementation identity and a matching receiver. There is no
discovery by method shape, name, or link order: the pinned
`protocol_implementations` row is the only conformance the handle carries,
and the receiver's exact revision must equal the implementation's declared
`struct_impl_hash` (a mismatch is a construction error).

The ownership view follows the receiver spelling, under the ordinary rules
of the record fragment:

| Receiver spelling | View | Slot access |
| --- | --- | --- |
| `receiver` (owned local) | owning | shared, exclusive, and consuming slots; a consuming slot consumes the handle |
| `&receiver` | shared | shared slots only |
| `&mut receiver` | exclusive | shared and exclusive slots; the local must be `let mut` |

A plain spelling over an exclusive-borrow receiver (a `&mut` parameter)
passes the borrow's exclusivity through — it never moves the borrowed
place. An owning handle moves a non-copyable receiver at construction; the
receiver must be a whole owned local place, and a shared or exclusive
handle borrows it for the handle's scope: no move or mutation of the
receiver while a shared handle is live, no use at all while an exclusive
or owning handle is live. Handles are body-local: they stay in their
binding, cannot be returned, passed, or stored, and there is no
handle-typed signature slot — an exported C ABI view of a dynamic receiver
requires the separately checked opaque ABI adapter, which this edition
does not provide (the grammar admits no handle form in a signature slot,
so the boundary is closed by construction).

```text
let h = protocol_handle("sha256:<impl>", held);   // owning view
let s = protocol_handle("sha256:<impl>", &held);  // shared view
let x = protocol_handle("sha256:<impl>", &mut held);
                                    // exclusive view: held is let mut
```

Invalid forms:

```text
protocol_handle("sha256:<other-impl>", pair)
                                     // rejected: the receiver revision
                                     // does not match the implementation
protocol_handle("sha256:<impl>", pair.inner)
                                     // rejected: a whole local place only
let again = h;                       // rejected: a handle stays in its binding
```

#### Slot invocation and dispatch

A slot is invoked in method-call position on a handle local:
`h.slot(arguments…)`. The slot must exist in the pinned implementation,
and its `Self` receiver mode must be supplied by the handle's view. The
dispatch lowers to an exact direct call: the slot's provider code with the
handle's receiver spelled as the slot's mode demands (shared slots borrow
the receiver, exclusive slots reborrow it mutably, consuming slots move
it). Selection is per handle, so each dispatch site emits a direct call to
one provider; no slot table, function pointer, or vtable exists in source
or in the emitted form, and no native address or offset enters any
identity, obligation, or evidence key.

A consuming slot consumes an owning handle: the handle never dispatches
again, and every later use is a use-after-move error.

```text
let h = protocol_handle("sha256:<impl>", held);
let read = h.hold();      // shared slot
let turned = h.credit(3); // exclusive slot: reborrow
let used = h.use_up();    // consuming slot: the handle is consumed
h.hold()                  // rejected: use after move (consumed handle)
```

```text
let s = protocol_handle("sha256:<impl>", &held);
s.credit(3)               // rejected: an exclusive slot needs a view
                          // that supplies the receiver mode
```

#### Verification, obligations, and reachability

Calling a dynamic slot records the exact protocol, slot, implementation
identity, and required public slot contract in the verification context.
The derivation emits one existing call-compatibility obligation per
reachable exact provider: every implementation staged in the closure over
the same protocol and receiver revision is a candidate, and each
candidate's obligation is scoped by its own implementation identity, so
rebinding a provider changes that identity and invalidates exactly that
provider's evidence while untouched providers keep their cached runs.
The caller-side precondition of a dispatch is the slot contract's requires
clause, asserted at the dispatch site with the actual argument values in
the state contour; the provider's provided precondition is weaker by the
C09 refinement and follows from it.

The build retains the reachable metadata and callees: the build result
carries the dispatch calls of the emitted bodies and every protocol
implementation whose slot providers the artifact contains. An
implementation no handle selects is absent from the metadata and from the
artifact binary. Native addresses and offsets never enter SPG identities
(the lowering is hash-keyed end to end).

## Native source syntax

LLMLang `0.2.1.0.0` adds `F64` (IEEE 754 binary64) parameters, results,
and locals to the native compiler. LLMLang `0.3.2.0.0` also supports
`F32` (IEEE 754 binary32). Native source uses decimal float literals
such as `1.5`. The operations used by the math package include IEEE comparisons,
addition and subtraction, and `sqrt`. The native build uses round to
nearest, ties to even for these operations. Use `value.to_bits()` and
`F64::from_bits(bits)` to reinterpret `F64` and `U64` bit patterns
in either direction. For `F32`, use `value.to_bits()` and
`F32::from_bits(bits)` with `U32`.
The scalar Boogie proof backend supports fixed-width integers and `Bool`.
The native floating-point proof fragment uses Z3.
[Floating-point formats and standards](../adr/043-versioned-binary-floating-point-formats.md) · [Math library](../packages/libm/README.md)

### Native source operations

Ordinary functions use a resolved interface or an exact `call(...)` pin.
Native primitives use the typed interfaces of the `builtin` package.
The backend validates this source fragment before emitting Rust.
Qualified runtime values, host types, attributes, macros, nested
items, and indirect calls are outside the fragment.

Source operations use the `builtin::` namespace and resolve through an
interface binding. Pass the value that the operation acts on as its
first argument. Sequence and iterator operations are generic. For
example, the canonical signature of `builtin.len` is
`<T>(value: Sequence<T>) -> Usize`. The backend borrows the value when
the operation requires it. A mutating operation such as
`builtin::push(output, byte)` requires a mutable receiver.

| Receiver | Builtin interfaces and behavior |
| --- | --- |
| Array, slice, or vector | `len` and `is_empty` measure the element count. `iter` and `iter_mut` visit elements in order by shared or mutable reference. `to_vec` copies the elements into an owned vector. |
| Byte slice | `split` yields slices between bytes matching a predicate. Leading, trailing, and adjacent delimiters yield empty slices. |
| Iterator | `zip` pairs elements until either iterator ends. `filter` yields matching elements. `next` advances by one element or returns `None`. `position` advances through the first match and returns its relative index, or `None`. |
| Launch arguments | `join` concatenates byte arguments with a byte separator between each pair. |
| Vector | `extend_from_slice` appends copies of elements. `push` appends a byte to a byte vector. |
| UTF-8 text | `to_owned` copies text into an owned string. `push` and `push_str` append a Unicode scalar or text. |
| Integer | `checked_add`, `checked_sub`, and `checked_mul` yield `Some(result)` if it fits, or `None`. `unsigned_abs` returns the magnitude of an `I64` as `U64`. `to_string` formats a `U64` in decimal. `is_ascii_digit` tests a `U8` for bytes `0` through `9`. |
| Option or result | `and_then` invokes the function on the contents of `Some` or yields `None`. `ok` maps `Ok(value)` to `Some(value)` and errors to `None`. |
| Float | `from_bits_*` and `to_bits_*` reinterpret the bit word. `abs_*` computes the absolute value. `is_finite_*` and `is_nan_*` classify `F32` and `F64`. Small formats have `to_f32_*`, `to_f64_*`, `from_f32_*`, and `from_f64_*` with a suffix naming the small format. |

The sum-type constructors are `Some(value)`, `Ok(value)`, and
`Err(error)`. Use `libm` for integral rounding, sign copying, and
square roots.

### Small floating-point formats

LLMLang `0.4.4.0.0` supports the following software-implemented native
types. Packages using `0.4.3.0.0` use the FP8 type names `E4M3FN` and
`E5M2`. The draft uses IEEE 754-2019 binary16 and OCP OFP8 revision 1.1
E4M3 and E5M2. It selects non-saturating conversions for both FP8 types.

| Type | Sign / exponent / fraction bits | Exponent bias | Smallest positive subnormal | Largest positive finite value | Bit representation |
| --- | --- | --- | --- | --- | --- |
| `F16` (IEEE 754 binary16) | 1 / 5 / 10 | 15 | 2⁻²⁴ | 65504 | `U16` |
| `F8E4M3FN` | 1 / 4 / 3 | 7 | 2⁻⁹ | 448 | `U8` |
| `F8E5M2` | 1 / 5 / 2 | 15 | 2⁻¹⁶ | 57344 | `U8` |

All three have signed zero, subnormals and NaN. `F16` and `F8E5M2` use
the all-ones exponent for infinities and NaNs. In `F8E4M3FN`, the two
encodings with an all-ones exponent and fraction are NaNs. Its other
encodings are finite.

For exact bit reinterpretation, including NaN and signed-zero encodings,
use functions such as `builtin::from_bits_f16(bits)` and
`builtin::to_bits_f16(value)`. Narrowing rounds to nearest, ties to even.
For example, write `let half: F16 = builtin::from_f32_f16(0.5);`.
Widening through `builtin::to_f32_f16(half)` or
`builtin::to_f64_f16(half)` preserves finite values exactly.

The types support same-type `+`, `-`, `*`, and `/`, unary negation and
IEEE comparisons. NaNs are unordered and signed zeros compare equal.
Arithmetic and narrowing conversions round to nearest, ties to even.
Overflow rounds to signed infinity for `F16` and `F8E5M2` at magnitudes
65520 and 61440, respectively. For `F8E4M3FN`, magnitudes above 464
produce NaN, and an exact magnitude of 464 rounds to signed 448.
Arithmetic and numeric conversions that produce NaN in these formats
return the positive quiet NaN encodings `0x7e00`, `0x7f`, and `0x7e`,
respectively for `F16`, `F8E4M3FN`, and `F8E5M2`. Bit operations and unary
negation preserve payload bits. `libm` rounds square roots directly in
the destination format and documents the behavior of its other
operations. [Math library](../packages/libm/README.md)

### Fixed-width SIMD

LLMLang `1.5.7.0.0` supports `Vector<U8,16>`, `Vector<I16,8>`, and
`Vector<I32,4>`. Write the types without spaces in stored signatures.
`ReadBlock<T,N>` and `WriteBlock<T,N>` accept shared and exclusive
borrows of `[T; N]`. Use `stdlib::simd_load_u8x16(&input)` to load an
exact block, `stdlib::simd_add_sat_u8x16(a, b)` to add it with unsigned
saturation, and `stdlib::simd_store_u8x16(&mut output, result)` to write
exactly one block. Calls through `builtin::simd_*` use the same semantics.
The Linux x86-64 backend handles optional CPU features within the
artifact. [SIMD semantics](../adr/049-simd-through-builtin.md)

### Extended floating point

The draft Linux x86-64 compiler supports `F80` in LLMLang `0.5.5.0.0`.
This is the x87 extended format with 64 bits of precision and a 15-bit
exponent. Use an explicit `f80` suffix. Each arithmetic operation and
decimal literal rounds directly to `F80` to nearest, ties to even.

```text
(x: F80) -> F80
```

```text
{
    let offset: F80 = 1.0e-19f80;
    x + offset
}
```

The checked floating-point fragment supports `F80` numeric predicates
and reports its canonical 80-bit encoding in counterexamples. The
`bits(x)` predicate is available for formats with an unsigned word type.
Use `builtin::from_f64_f80(x)` to widen or `builtin::to_f64_f80(x)`
to round to `F64`. The same naming pattern works for `f32`, `f16`,
`e4m3fn`, and `e5m2`. Narrowing rounds once in the destination format.
The math package exposes `F80` operations such as `libm::sqrt_f80(x)`
and its alias `libm::sqrtl(x)`.
For fixed-width integers, `builtin::from_i32_f80(x)` and its other
integer-width variants widen exactly. To convert in the other direction,
write the truncation explicitly. For example,
`builtin::to_i32_f80(libm::trunc_f80(-1.75f80))` produces `-1`.
The verifier must prove that the result of truncation is in range.
For an explicit runtime check, use
`builtin::try_to_i32_f80(libm::trunc_f80(x))`, which returns
`Some(value)` when conversion succeeds and `None` otherwise.
[F80 semantics](../adr/047-x87-extended-floating-point.md)

### Floating-point contracts

A native signature with at least one floating-point parameter or result
can use floating-point `requires` and `ensures` rules. The other supported
types in that signature are `Bool` and the fixed-width integers.
Preconditions read the parameter names. Postconditions can also read
`result`.

| Predicate expression | Meaning |
| --- | --- |
| `bits(x)` | The exact unsigned word for `F16`, `F32`, `F64`, or an FP8 value. |
| `is_finite(x)`, `is_nan(x)` | Classification according to the operand's format. |
| `abs(x)` | Clear the sign bit. |
| `exact(x, y)` | Both operands are finite and have the same numeric value and sign, even across formats. |
| `sqrt(x)` | Same-format square root rounded to nearest, ties to even. |

The predicate grammar supports Boolean expressions, same-type
comparisons and floating-point `+`, `-`, `*`, and `/`, and
fixed-width integer `&`, `|`, and `^`. Numeric literals use the other
operand's integer, `F32`, `F64`, or `F80` type. A direct bit comparison
can specify any small-format value, including a NaN payload. For
`F32` and `F64`, use classification or a numeric comparison on
arithmetic expressions in predicates. Use `bits(result)` to check the
bit pattern of a value returned by the function.

For `(x: F64) -> F8E4M3FN` with body `{ builtin::from_f64_e4m3fn(x) }`,
the following rules prove that the explicit narrowing returns a finite
value, including at magnitude 464.

```json
[
  {"kind": "requires", "predicate": "is_finite(x) and abs(x) <= 464"},
  {"kind": "ensures", "predicate": "is_finite(result)"}
]
```

Use `exact(x, result)` when the contract must preserve the value. The
finite-result contract alone admits values that round, such as 464 to
448. For a bit contract, `bits(result) == (bits(value) & 0x7fff)` checks
that a function on `F16` clears only the sign bit.

The proof fragment accepts immutable bindings, `if/else` expressions,
and guards of the form `if condition { return value; }`. It uses the
condition to prove obligations on each path. In this body, the
`is_finite(result)` postcondition holds without a precondition.

```text
{
    if builtin::is_finite_f64(x) && builtin::abs_f64(x) <= 464.0 {
        builtin::from_f64_e4m3fn(x)
    } else {
        builtin::from_bits_e4m3fn(0u8)
    }
}
```

Each arithmetic operation rounds separately to nearest, ties to even.
A postcondition such as `is_finite(x * x)` can require a finite
intermediate even when the final result is finite on all paths.
Registered builtin models cover bit reinterpretation, absolute value,
wide-float classification, and small-format numeric conversions. Use typed unsigned literals and decimal `F32`/`F64`
literals with a suffix or a type supplied by their context.

Use a typed function such as `libm::sqrt_f64(x)` in a body and
`sqrt(x)` in a predicate. Square root preserves signed zero.
Negative nonzero inputs yield NaN.
The verifier follows direct calls and resolved interface bindings,
including dependencies such as `libm::sqrt_f64(x)`, when the callee
body and signature fit this fragment or have a registered primitive
model. It checks the call's actual
arguments against the callee preconditions on the path that reaches
the call. Recursive calls remain outside the fragment. Contracts do
not insert runtime checks. [Verification reports](server.md#verify-floating-point-contracts)

Place imports before function declarations. In an import, the last dot separates the package name from the function name. For example, write `import builtin.write` and call `builtin::write(...)`, or write `import linux.syscalls.write` and call `write(...)` in the function body. [Hello World](../examples/0001-hello-world/functions.json) · [Syscall Hello World](../examples/0009-syscall-hello-world/functions.json)

Function declarations use `fn`, parameter types follow their names, and a return type follows `->`. The public entry point is `pub fn main() -> ExitStatus` or `pub fn main(args: LaunchArgs) -> ExitStatus`. The function body is enclosed in braces. [Entry point](../adr/032-program-package-main.md) · [Copy example](../examples/0005-syscall-copy/functions.json)

Built-in function names start with `builtin__`. Only code in the `builtin` package can reference them directly. Native calls such as `builtin::syscall` resolve through exact package bindings. [Built-in names and visibility](../adr/034-built-in-function-prefix.md)

Target-dependent primitives have toolchain contracts for the selected
native target. They appear as scoped assumptions in the verification
report. The language version still determines how source and contract
expressions are interpreted. [Read native primitive assumptions](server.md#read-native-primitive-assumptions)
