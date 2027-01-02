# LLMLang syntax

This reference covers the syntax implemented in the current checkout. The scalar verifier accepts braced source bodies and structured bodies through MCP Change Sets. Native source uses Rust-shaped syntax with braced function bodies. The owning package's language version selects the available constructs and their meaning. A dialect defines their source spelling and lowers to the shared typed Semantic Program Graph (SPG). [Architecture RFC](../RFC.md) · [Syntax dialects](../adr/022-syntax-dialects-and-shared-semantics.md)

## Scalar MCP authoring

The Change Set operation `put_function` takes a `signature` string. Use `I8`, `I16`, `I32`, `I64`, `U8`, `U16`, `U32`, `U64`, and `Bool` with the spacing shown below. The server stores that canonical string and uses the owning package's manifest to select the language definition.

```text
(value: I64) -> Bool
```

For historical scalar workspaces, `canonical_body` is a braced source string.
The server also accepts a nonempty array of structured statements as
Change Set shorthand and renders it to source before storage. The separate
[unified conformance workflow](server.md#author-a-unified-profile-package)
lowers supported source to a canonical AST envelope in the
[unified functions table](../build/library/README.md#unified-profile-candidate).
The notation below uses `EXPR`, `THEN`, `ELSE`, and `REF` as placeholders
for the structured form.

| Kind | JSON shape |
| --- | --- |
| Integer or Boolean | `["i64", -7]` or `["bool", true]` |
| Variable | `["var", "value"]` |
| Binary expression | `["bin", "<", EXPR, EXPR]`. Uses the operators described below. |
| Call | `{"callee_impl_hash": REF, "required_contract_hash": REF, "arguments": [EXPR]}`. Use an empty array for zero arguments. |
| Local binding | `["let", "name", EXPR]` |
| Return | `["return", EXPR]` |
| Explicit error | `["fail", "DivisionByZero"]`. Represents `builtin__fail` and requires the operator-authorized primitive provider. Supported labels are `ArithmeticOverflow`, `DivisionByZero`, and `InvalidInput`. |
| Branch | `["if", EXPR, THEN, ELSE]`. Each branch is an array of statements. `THEN` is nonempty and `ELSE` may be empty. |

Use an existing server identity (64 lowercase hex digits without a prefix) or `{"local":"request-id"}` for an object created in the same Change Set. A call pins both the callee implementation and the contract the caller relies on. A function separately pins its provided contract. An exported interface names its public contract. Within a package and binding version, a function binding selects the exact implementation by hash. Use the identities returned by the server for MCP calls and resource reads. Direct calls must form an acyclic graph. [Server schemas](../src/server/main.rs) · [Runnable MCP examples](server.md)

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
the explicit error statement for the `builtin` package. The historical profile retains
source text in `canonical_body` and uses its typed lowering for validation,
verification, and dependency analysis. [MCP example](server.md#verify-a-scalar-workspace)

### Checked callback types

In the [unified conformance build](server.md#author-a-unified-profile-package)
for `2.5.8.1.1`, a function can take a value and a checked unary callback.
For example, use the following signature with the body `{ cb(x) }`.

```text
(x: I32, cb: Callable<(value: I32) -> I32, "required_contract_hash">) -> I32
```

Replace `required_contract_hash` with the 64 lowercase hexadecimal digits of
a function contract in the workspace or the same change set. Both
`put_interface` and `put_function` stage the inner and outer signatures
from this spelling. The canonical prototype returned by `inspect_spg`
contains the inner signature hash. Reusing that prototype requires the
referenced signature row. To start from an empty workspace, supply the
inline signature above and the exact required contract.

Binding checks the callback against the signature and that contract.
The call `cb(x)` uses the contract from the type. See
[the forwarding example](../build/server/tests/unified_named_writers_e2e.py)
and [ADR-077](../adr/077-checked-callback-contract-syntax.md).

The builtin `Callable<T,U>` keeps its two type arguments. A native function
pointer such as `CFunction<I32,I32>` uses the target's
[C calling convention](server.md#author-a-unified-profile-package).

### Total scalar functions

In LLMLang `2.5.8.1.1`, put a scalar statement block in `total_scalar`
as the sole expression of the body to export a result with its declared
scalar type. A function declared `(value: I64) -> U64` then returns `U64`
directly to a native package caller.

```text
{
    total_scalar({
        if value < 0 {
            return 0u64;
        }
        let nonnegative: U64 = value;
        return nonnegative;
    })
}
```

This example must establish a valid range for the conversion to compile.
The verifier checks that each total scalar body succeeds over its full
input domain and satisfies the provided contract. Provided and public
contracts accept success postconditions. The build rechecks the proof
for each reachable total scalar function, including functions from
imported packages. Use an ordinary native package binding for calls.
### Checked arithmetic returning an option

In LLMLang `2.5.8.1.1`, a function returning `Option<I64>` can convert
checked arithmetic overflow into `None` with this body.

```text
{
    return try_arithmetic(left + right);
}
```

The same form works with each supported fixed-width signed and unsigned
integer type. It evaluates integer parameters and literals with `+`, `-`,
and `*` in expression order. Every operand and the option payload use the
same integer type. An out-of-range intermediate result returns `None`,
including when the complete mathematical expression would fit. A successful
calculation returns `Some(value)`.

Use `ensures` with `result` as the payload for a successful calculation.
Declare `ArithmeticOverflow` and use its `error_guard` for the `None` case.
The scalar verifier checks both outcomes. The native package interface
returns the declared `Option` directly. This source form accepts a complete
return statement, and scalar callers cannot consume an option.

The generic arithmetic prototype accepts this package function signature
and body.

```text
<T>(value: FixedInteger<T>, other: T) -> Option<T>
{
    return try_arithmetic(value + other);
}
```

A native package call shares the first operand for the duration of the
call. The accepted receiver shapes are a fixed-width integer or a mutable
borrow of another accepted shape. The provider reads the integer through
the shared borrow. The second operand is a value of the same integer type.

The prototype driver checks the selected canonical body independently at
all eight concrete integer widths and signedness combinations. Its
aggregate JSON includes the exact generic implementation, specialized
implementations, contracts, and outcomes. Run
`draft/build/server/tests/generic_checked_arithmetic.py` with the server
executable and `--evidence-out` to produce the evidence for the fixture.
Pass `--provider` to independently check an existing stdlib snapshot.

Generic arithmetic contracts can use `integer_min` and `integer_max`
for the mathematical bounds of `T`. Verification instantiates the
provided and public contracts over all eight integer types. The
portable proof records one body outcome and one refinement outcome
per interface binding, each with the complete set of type cases.
Building a reachable provider requires those proofs even when
the snapshot was imported without verification evidence.

### Fixed-width integer conversions

An immutable binding converts its integer initializer to its annotated type.
If the target range contains the whole source range, the conversion always
preserves the value. Otherwise the verifier must prove that the value lies
within the target range on this path. For example, `let b: I8 = a;` for an
`I16` initializer must prove `-128 <= a <= 127`. Boogie uses the exact required contract of each
pinned callee and the conditions that hold on the path to the binding.
An unavailable or unsuccessful proof blocks both commit and native
compilation. The proven conversion emits a cast without a range check.

Use `let b: U8 = narrow_u8(a);` to check that the value lies in `0..=255`.
An out-of-range value returns `ArithmeticOverflow`, which the provided
contract must declare. This conversion takes one argument and always checks
the range.

Other explicit conversions use `narrow_<type>(value, mode)`, with the lowercase target type matching the binding. The mode selects one of two behaviors.

| Body | Behavior |
| --- | --- |
| `let b: I32 = narrow_i32(a, runtime);` | Check the range and return `ArithmeticOverflow` if the initializer is outside it. Declare this error in the provided contract. |
| `let b: I32 = narrow_i32(a, disable);` | Retain the low bits of the target width. Interpret them using the target's signedness. |

Each explicit conversion with a mode requires a matching rule in the function's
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

The server replays reported counterexamples using these outcomes and exact
callee pins.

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

Predicate values can be JSON Booleans or Boolean expression strings. The predicate language supports comparisons, including chains, `and`, `or`, `not`, and mathematical integer `+`, `-`, `*`, and unary minus. Use `quotient(a, b)` for the totalized quotient, which truncates toward zero and returns zero when `b` is zero. Program arithmetic can fail. The example rules apply to the `divide` signature with `left` and `right` as `I64`. The precondition excludes the signed division overflow case. [Historical Scalar Contract IR](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/CONTRACT-IR.md) · [Scalar verification](server.md#verify-a-scalar-workspace)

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
    P --> E["Counterexample replay"]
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
[Scalar verification](server.md#verify-a-scalar-workspace) · [Verification architecture](../adr/018-formal-verification-backends.md)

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
items, and unrestricted indirect calls are outside the fragment. A unary
`Callable<T,U>` parameter of a generic function in `builtin` or `stdlib` can be called
by its parameter name. Generic `Sequence<T>` parameters borrow the input as
a slice. In the unified profile of LLMLang `2.5.8.1.1`, use `USize` for
the fixed 64-bit unsigned size type in signatures, annotations and casts.
[`ISize` is reserved](../adr/080-target-abi-word-integers.md).
In the non-unified source profile, the
[sequence provider](../build/server/atomic_builtins.py) exposes
`builtin::len(value)` through a pinned interface. Its implementation
calls `builtin__len` on a shared `Sequence<T>` and returns `Usize`.
In a unified scalar body, `builtin__len(array)` returns the element
count of a local array as `USize` and requires no package import.

The native source path supports `slice::len(value)` for supported arrays,
slices, vectors and launch argument lists. An explicitly bound `slice.len`
interface retains call resolution priority.
`slice::split_at_mut(view, index)` takes an exclusive slice view and a
`USize` index. It returns `Some((left, right))` with the elements before
and from the index, or `None` if the index exceeds the length.
`slice::split_first_mut(view)` returns `Some((head, tail))` or `None` on
an empty slice. The returned views borrow through the original mutable
input. They can be used together. The original slice cannot be used to
create an overlapping borrow while those views are live.

A generic function with one `Sequence<T>` argument can return
`Iterator<Shared<T>>`. The iterator borrows the same sequence and its
elements can outlive an individual step. `iterator::from_fn(pull)` turns
a zero-argument mutable callable returning `Option<T>` into an iterator.
Each step calls `pull` exactly once. A pull callable can retain owned
state between steps and controls what later steps do after `None`.
For example, a closure can capture a shared sequence and the index of
its next element. An explicit `iterator.from_fn` binding keeps resolution priority.
The `enumerates_slice(value)` postcondition checks this counted cursor.
It establishes a zero starting index, one sequential element per successful
step, and repeated `None` with no state change after exhaustion.

The `appends_bytes_within_capacity(output, input)` postcondition
verifies a copy into an exclusive `Allocation<U8>` from a shared
`Sequence<U8>`. The function returns `false` before changing the
allocation if the complete input would exceed its remaining capacity.
If the input fits, it appends exactly the input bytes in order, preserves
the initialized prefix, and returns `true`. The proof checks an arbitrary
prefix index and the exact operand of every push. It uses the hosted
allocation primitives' initialized-prefix semantics.

The `joins_byte_sequences(values, separator)` postcondition verifies
that an owned byte result preserves input order and inserts a separator
between successive segments. Empty segments still count when placing
separators. The provider checks the total size before allocating. The
hosted `allocation::values(capacity)` operation reserves storage or
follows the target's allocation failure behavior.

The `owns_utf8_copy(value)` predicate describes an owning copy of the
bytes in an input `Utf8` borrow. The `appends_utf8(value, other)` predicate
describes extension of an owned `Text` by a borrowed `Utf8` suffix.
The proof checks the selected input bytes, result length, and preservation
of the old prefix through the verified byte append. The hosted text
boundary exposes bytes, transfers the backing allocation, and revalidates
UTF-8 before publishing the owning result.
The `appends_utf8_scalar(value, other)` predicate checks an exact
Unicode scalar append. `text::encode_scalar` borrows a four-byte scratch
array for the encoded view, which the verified text append consumes
before the scratch array leaves scope.

A generic function with one `MutSequence<T>` argument can return
`Iterator<Exclusive<T>>`. The argument exclusively borrows the slice
of an array, slice, or vector for the lifetime of the cursor and yielded
elements. The elements yielded at distinct indices can be live together.
`option::take(&mut slot)` moves the previous option value out and leaves
`None` in the same slot. A mutable pull cursor can use that operation
to transfer its retained suffix to `slice::split_first_mut`, store the
new suffix, and return the exclusive element reference. The
`enumerates_mut_slice(value)` postcondition checks this source fragment
for ordered yields, separation of the remaining suffix from earlier
outputs, and exhaustion.

A parameter of type `Iterator<T>` consumes an iterator as a value.
`IntoIterator<T>` consumes any iterable with elements of type `T`.
`iterator::into_iter(value)` converts it to its owning iterator, with
resolution priority for an explicit `iterator.into_iter` binding.
An ordinary generic function can return `Iterator<Pair<T,U>>`. A pull
closure may capture iterators passed by value, including iterators that
borrow their input. The output retains those input borrows.
`pairs_in_order(left, right)` checks that the provider converts the right
input once during construction. Each pull then advances the left iterator
first and advances the right one only when the left yields. It returns a
pair in left-to-right order when both steps yield. A pull that encounters
`None` returns `None`. A later pull still observes the original inputs.

For a shared sequence and a mutable Boolean predicate over its elements,
a generic function can return `Iterator<Sequence<T>>`. Each yielded
segment borrows the original sequence. The iterator retains the predicate
and shares the caller's borrow lifetime for the input and captured values.
The `splits_slice(value, predicate)` postcondition checks a lazy splitting
cursor. A step calls the predicate once per scanned element, in input
order, through the first separator it observes. The checked trace
records the actual outcomes of normally returning calls. It yields the preceding
segment, leaving out the separator. Exhaustion produces the final
segment exactly once, including an empty segment when the input ends
with a separator or starts empty. Leading and consecutive separators
likewise produce empty segments.

A generic function with an owned `Iterator<T>` and a
`CallableMut<Shared<T>,Bool>` can return an `Iterator<T>` that retains
both values. The `filters_in_order(value, predicate)` postcondition
checks that the closure advances in input order, calls the predicate
once on each candidate, and yields the first accepted item. A pull
returns `None` if its input stops before any acceptance. The next pull
can resume from the retained input position.

For an ordinary function with signature
`(dst: "&mut [U8]", prefix: USize, byte: U8) -> USize`, the sequence
verifier recognizes the postcondition `append_initialized_byte(dst, prefix, byte)`.
If `prefix < slice::len(dst)`, a conforming body writes `byte` at
`dst[prefix]`, preserves every other byte, and returns `prefix + 1`.
For a full or invalid prefix, the body leaves the slice unchanged and
returns the input prefix. This profile checks source branches with
one optional indexed assignment and a return expression per branch.
It models an initialized prefix in an existing writable slice.
Allocating storage and tracking which bytes may safely be read through
a future owned buffer require separate contracts.

For `(bytes: ByteSlice, needle: U8) -> Option<USize>`,
`first_byte(bytes, needle)` checks that the result is the index of the
first matching byte or `None` if no element matches. This profile uses
the same bounds and traversal checks as `first_observation` and checks
the comparison against the supplied byte. A C-string builder can use
the verified function with a zero needle to obtain the first NUL index.

In the hosted byte allocation profile, `allocation::try_bytes(capacity)`
returns `Some(ByteAllocation)` with exactly that many zeroed bytes, or
`None` if the capacity is unrepresentable or the host allocator refuses
it. `allocation::bytes_mut(&mut owner)` borrows the entire fixed-length
storage as a mutable byte slice. Use `slice::len` to read its length.
The owner cannot be copied or used after it is moved. Its storage is
released when the owner leaves scope, including on an ordinary error exit.
A package can expose a consuming release function to end the lifetime
explicitly. Release is rejected while a borrow of the owner remains live.
The package can track a logical prefix with `append_initialized_byte`.
The hosted owner exposes physically initialized bytes and obtains them
from the process allocator.

The hosted profile also supports an affine `Allocation<T>`. Use
`allocation::try_values(capacity)` where the result type is known to
obtain an empty owner. It returns `None` if reservation fails.
`allocation::capacity(&owner)` reports the fixed element limit.
`allocation::len(&owner)` and `allocation::prefix(&owner)` expose the
length and shared slice of initialized elements.
`allocation::push(&mut owner, value)` moves the value into the next slot
and returns `Ok(())`. At capacity it returns `Err(value)` to return
ownership to the caller. `allocation::pop(&mut owner)` moves the last
initialized value out and returns it as `Some(value)` or returns `None`
when empty. A live prefix borrow prevents mutation or release of the
owner. Dropping the owner releases the remaining initialized values
and the reserved storage.

The generic parameters `CopySequence<T>` and `CloneSequence<T>` take
shared slices and require `T: Copy` or `T: Clone`, respectively. A
caller may pass an array, a slice, or a vector. A `Vector<T>` result
owns its elements. The ordinary `stdlib::to_vec` reserves a fresh
vector and applies `value::clone` once per input element in order.
LLMLang derives ordinary cloning for native Copyable records. The
historical intrinsic uses Rust's slice specialization, which can omit
calls to a custom Rust `Clone` implementation on a `Copy` type when
consumed directly from a Rust host.

`stdlib::extend_from_slice` takes an exclusive `MutVector<T>` and a
shared `CloneSequence<T>`. It reserves room for the entire input before
calling `Clone` and appends the results in order while preserving
the existing prefix. Rust's historical slice extension has the same
specialization caveat as the historical conversion when called directly
with a custom Rust `Copy` type.

`stdlib::push_value(output, value)` reserves one additional slot and
moves the supplied value to the tail of the vector. This operation
works with affine elements and does not require `Clone`.

The callable-effects profile supports `slice::as_c_str(bytes)` on a shared
byte slice. It returns `Some` with a borrowed C-string view when the slice
ends in one NUL byte and contains no earlier NUL. Otherwise it returns
`None`. This check does not allocate or require UTF-8. A native syscall
with a C-string operand can borrow the view for the duration of the call.
The view keeps its source storage borrowed through the last use.

Hosted packages preserving the legacy `CStringResult` can prepare an
`Allocation<U8>` and transfer it with `c_string::from_terminated(owner)`.
This operation verifies the terminal NUL and consumes the buffer. A package
that finds an embedded NUL can return
`c_string::nul_error(owner, first_nul)` with the original input bytes.
The latter checks the index and preserves the byte sequence in the Rust ABI
error. Invalid buffers or indices violate the conversion requirements and
cause a panic. `allocation::values(capacity)` uses the host's default
allocation failure behavior for callers retaining legacy fatal OOM semantics.

The postcondition `owns_c_string(input)` checks the ordinary wrapper.
It composes verified first-byte and append providers with the checked
native conversions. After successful reservation, the error preserves the
input bytes and records the first NUL index. A successful result owns
the input followed by a single NUL. The allocator keeps its hosted
failure policy.

`allocation::into_utf8(owner)` consumes an `Allocation<U8>` and
validates its initialized prefix with the hosted UTF-8 validator.
Success yields owned `Text` with the same bytes and backing reservation.
Failure returns the original owner in `Err`, preserving its prefix and
capacity. The borrow checker prevents either outcome from being reached
while a borrow of the input is still live.

The native source fragment
evaluates `&&` and `||` with short-circuit semantics.

For an unsigned field in a `record_result` contract, a source cast
between fixed-width unsigned types is checked against the destination
range. The source width comes from a parameter, a suffixed literal,
or an explicit cast in the operand. The checked arithmetic of the
operand uses that source width. The contract still specifies the
field's mathematical value.

The [standard library](../packages/stdlib/README.md#buffers-text-and-decimal-formatting)
uses this proof in `stdlib::decimal_digits` for the 20 positional ASCII
bytes of a `U64`, including leading zeroes. As shown in the
[authoring example](../build/server/tests/unified_decimal_suffix_e2e.py),
`stdlib::write_decimal` passes the checked digit record to
`stdlib::write_decimal_digits`. This helper uses the contract
`writes_trimmed_record_suffix(dst, digits, 48)`.
For a fixed record with one to twenty byte fields, the contract skips
leading padding in declaration order, always keeping the last field.
It writes the remaining fields right-aligned into the destination and
returns the starting index as `USize`. With insufficient space for the full
record, the helper preserves the destination and returns its length.
The verifier interprets the source guards, indexed writes, and bounded
loops to check the suffix, destination frame, termination, and
arithmetic and indexing bounds. For decimal zero this keeps one
ASCII zero byte.

The package constructs owned `Text` by copying the significant suffix
into an allocation and transferring it with `allocation::into_utf8`.
Native regression tests exercise this assembly and the hosted
validator checks the UTF-8 at runtime.

Compiler source operations use the `builtin::` namespace and resolve through an
interface binding. Pass the value that the operation acts on as its
first argument. The backend borrows the value when the operation
requires it. Ordinary package operations such as
`stdlib::push_value(output, byte)` take a mutable reference.

| Receiver | Builtin interfaces and behavior |
| --- | --- |
| Float | Small formats have `to_f64_*` and `from_f64_*`. FP8 widens through `libm::to_f64_e4m3fn` and `libm::to_f64_e5m2`. The bit reinterpretation interfaces and the `to_f32_*` and `from_f32_*` conversions are in `libm`. |

For an exact C record type, `size_of::<record::package::Type>()` returns its
size in bytes as `U64` on Linux x86-64. The compiler and verifier use the
record revision's target layout, including internal and trailing padding.
Native code asserts the emitted type's size, alignment, and member offsets
against that layout.

A synchronous function returning an exact integer record can use one
`record_result` postcondition as its sole `ensures` predicate. The existing
flat spelling `record_result(first = input + 1, second = 0)` also accepts
signed fields. Qualify nested results and inputs explicitly. For example,

```
record_result(left.x = input.left.x + 1, right.x = input.right.x)
```

The left side starts at the result. Each right-side path starts at a named
parameter. Address every result leaf exactly once. Two occurrences of one
parent declaration denote different fields. The second equation explicitly
promises preservation of the right component. An implementation detail
cannot supply an omitted public promise.

Terms use mathematical integers, parentheses, integer literals, named
operands and `+`, `-`, `*`, `/`. Division truncates toward zero and returns
zero for a zero denominator in the postcondition. For typed paths each
operand resolves to a fixed-width integer with the destination's width and
signedness. Program operations must independently satisfy all intermediate
range and definedness checks. Earlier flat unsigned cast rules still apply.
The public and required contract in this fragment must equal the exact
provided contract. See [ADR-054](../adr/054-structure-operations-and-object-behavior.md)
for the component and invariant boundaries.

The sum-type constructors are `Some(value)`, `Ok(value)`, and
`Err(error)`. Use `stdlib::and_then` and `stdlib::ok` for option and
result conversions, and `stdlib::is_empty` and `stdlib::is_ascii_digit`
for sequence and byte tests. Use `stdlib::unsigned_abs` for the
unsigned magnitude of any `I64`. It returns a `U64`, including for the
minimum `I64`.

The ordinary functions `stdlib::checked_add`, `stdlib::checked_sub`, and
`stdlib::checked_mul` return `Some(result)` when the result fits the operand
type and `None` on overflow.

Use `libm` for absolute value, float
classification, integral rounding, sign copying, and square roots.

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
use functions such as `libm::from_bits_f16(bits)` and
`libm::to_bits_f16(value)`. Narrowing rounds to nearest, ties to even.
For example, write `let half: F16 = libm::from_f32_f16(0.5);`.
Widening through `libm::to_f32_f16(half)` or
`libm::to_f64_f16(half)` preserves finite values exactly.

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

### Register assembly insertions

On Linux x86-64, SIMD editions support `cpu_supports(feature) -> Bool`.
Use a case-sensitive string literal: `"sse2"`, `"sse3"`, `"ssse3"`,
`"sse4.1"`, `"sse4.2"`, `"sse4a"`, or `"f16c"`. The result reflects the
current process at runtime. SSE2 is a target baseline, and optional
extensions use cached CPUID results. F16C also requires XMM and YMM
state enabled by the operating system.

The form `asm_xmm_u64(template, dst, src) -> U64` puts its operands
in the low halves of XMM registers and returns the low half of the
destination. The literal template must be `"pxor {dst}, {src}"` or
`"extrq {dst}, {src}"`. It executes the instruction directly. Callers
must establish SSE4a availability and encode a valid control before
executing `EXTRQ`. `libm::simd_extrq_u64` handles both conditions.

For packed addition, use `asm_xmm_v128(template, dst, src)`. The
template selects the vector type of both inputs and the returned vector.
The admitted instructions are `paddb` and `paddusb` for `Vector<U8,16>`,
`paddw` and `paddsw` for `Vector<I16,8>`, and `paddd` for `Vector<I32,4>`.
Use a literal such as `"paddusb {dst}, {src}"` with that operand order.
The vector form also accepts `"pshufb {dst}, {src}"` for
`Vector<U8,16>` and `"pmulld {dst}, {src}"` for `Vector<I32,4>`.
Use `asm_reg_u32("crc32 {dst:e}, {src:e}", accumulator, word)` for the
32-bit CRC-32C update. Callers must establish SSSE3, SSE4.1, or SSE4.2
support, respectively. All three forms execute directly.

For `Vector<I32,4>` carrying two binary64 bit patterns, the vector form
also accepts `"unpcklpd {dst}, {src}"`, `"unpckhpd {dst}, {src}"`,
`"addpd {dst}, {src}"`, and `"haddpd {dst}, {src}"`. The two addition
templates operate with gradual underflow, masked exceptions, and
nearest-even rounding. Each addition restores the caller's MXCSR.
Callers must establish SSE3 before executing `HADDPD`.

See [register assembly semantics](../adr/049-simd-through-builtin.md#sse-intrinsic-coverage).

### Fixed-width SIMD

LLMLang `1.5.7.0.0` supports `Vector<U8,16>`, `Vector<I16,8>`, and
`Vector<I32,4>`. Write the types without spaces in stored signatures.
`ReadBlock<T,N>` and `WriteBlock<T,N>` accept shared and exclusive
borrows of `[T; N]`. Use `libm::simd_load_u8x16(&input)` to load an
exact block, `libm::simd_add_sat_u8x16(a, b)` to add it with unsigned
saturation, and `libm::simd_store_u8x16(&mut output, result)` to write
exactly one block. The library implements these transfers by copying typed arrays.
`vector_from_array(array)` and `vector_to_array(vector)` preserve all
lane values and their order. The allowed array types are `[U8; 16]`,
`[I16; 8]`, and `[I32; 4]`.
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
In LLMLang `1.5.6.0.0` and later, use `f80::sign_exponent(x)` for the
sign and exponent word (`U16`) and `f80::significand(x)` for the full
significand (`U64`), including its explicit leading integer bit.
Predicates use `sign_exponent(x)` and `significand(x)`.

`f80::from_words(head, significand)` preserves canonical words, including
the sign of zero and NaN payloads. The leading integer bit must be clear
exactly when the exponent is zero. A mismatch produces the positive
canonical quiet NaN. These operations specify numeric words independent
of native byte or C record layout.

Use `libm::from_f64_f80(x)` to widen or `libm::to_f64_f80(x)`
to round to `F64`. The same naming pattern works for `f32`, `f16`,
`e4m3fn`, and `e5m2`. Narrowing rounds once in the destination format.
The math package exposes `F80` operations such as `libm::sqrt_f80(x)`
and its alias `libm::sqrtl(x)`.
For fixed-width integers, `libm::from_i32_f80(x)` and its other
integer-width variants widen exactly. To convert in the other direction,
write the truncation explicitly. For example,
`libm::to_i32_f80(libm::trunc_f80(-1.75f80))` produces `-1`.
The verifier must prove that the result of truncation is in range.
For an explicit runtime check, use
`libm::try_to_i32_f80(libm::trunc_f80(x))`, which returns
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
| `canonical_bits(x)` | `F32` or `F64` bits, with each NaN mapped to the format’s positive canonical quiet NaN. |
| `f16_from_bits(x)`, `f32_from_bits(x)`, `f64_from_bits(x)` | Interpret the matching unsigned word as a floating-point encoding. |
| `f80_from_words(exponent, significand)` | Interpret the `U16` sign and exponent word and the `U64` significand as in `f80::from_words`. |
| `shift_left(x, n)`, `shift_right(x, n)` | Shift a fixed-width word by a nonnegative literal count smaller than the width. |
| `wrapping_add(x, y)` | Add matching unsigned words modulo their width. |
| `is_finite(x)`, `is_nan(x)` | Classification according to the operand's format. |
| `abs(x)` | Clear the sign bit. |
| `checked_integral_conversion(x, result)` | A fixed-width integer option contains the exact integer when the `F80` input fits. Other inputs produce `None`. |
| `exact(x, y)` | For two floating-point operands, both are finite and have the same numeric value and sign. For an `F80` and an integer of up to 64 bits, their numeric values are equal. Both `F80` zeros equal integer zero. |
| `rounds_to(x, y)` | An `F32` or `F64` source rounds directly to `F16` or either FP8 format. An `F80` source rounds directly to any narrower float format. The contract checks result bits, including the sign of zero and the destination's canonical NaN. |
| `sqrt(x)` | Same-format square root rounded to nearest, ties to even. |

The predicate grammar supports Boolean expressions, same-type
comparisons and floating-point `+`, `-`, `*`, and `/`, and
fixed-width integer `&`, `|`, and `^`. Numeric literals use the other
operand's integer, `F32`, `F64`, or `F80` type. A direct bit comparison
can specify any small-format value, including a NaN payload. For
`F32` and `F64`, use classification or a numeric comparison on
arithmetic expressions in predicates. Use `bits(result)` to check the
bit pattern of a value returned by the function.

For `(x: F64) -> F8E4M3FN` with body `{ libm::from_f64_e4m3fn(x) }`,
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
    if libm::is_finite_f64(x) && libm::abs_f64(x) <= 464.0 {
        libm::from_f64_e4m3fn(x)
    } else {
        libm::from_bits_e4m3fn(0u8)
    }
}
```

Each arithmetic operation rounds separately to nearest, ties to even.
A postcondition such as `is_finite(x * x)` can require a finite
intermediate even when the final result is finite on all paths.
Registered builtin models cover bit reinterpretation and small-format numeric
conversions. The verifier can follow the LLMLang bodies in `libm` for
absolute value and wide-float classification. Use typed unsigned literals and
decimal `F32`/`F64` literals with a suffix or a type supplied by their context.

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

Place imports before function declarations. In an import, the last dot separates the package name from the function name. For example, write `import syscalls.write` and call `write(...)` in the function body. The ordinary Hello World example uses `stdlib::io::stdout()` and `stdlib::io::write_all(...)`. [Hello World](../examples/0001-hello-world/functions.dump) · [Syscall Hello World](../examples/0009-syscall-hello-world/functions.dump)

Function declarations use `fn`, parameter types follow their names, and a return type follows `->`. The public entry point is `pub fn main() -> ExitStatus` or `pub fn main(args: LaunchArgs) -> ExitStatus`. The function body is enclosed in braces. [Entry point](../adr/032-program-package-main.md) · [Hello example](../examples/0001-hello-world/README.md)

Built-in function names start with `builtin__`. Only the provider selected by the operator can reference them directly. The reference distribution selects `builtin`. Native calls such as `builtin::syscall` resolve through exact package bindings. [Built-in names and visibility](../adr/034-built-in-function-prefix.md)

Target-dependent primitives have toolchain contracts for the selected
native target. They appear as scoped assumptions in the verification
report. The language version still determines how source and contract
expressions are interpreted. [Read native primitive assumptions](server.md#read-native-primitive-assumptions)
