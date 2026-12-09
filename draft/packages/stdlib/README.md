# Standard library

The LLMLang standard library is cross-platform. Its public interfaces
define the same operations, types, and behavioral contracts for every
platform. A target-specific backend implements those contracts for its
platform.

## Source helpers

- `stdlib::is_ascii_digit` tests whether a byte is in the ASCII digit range.
- `stdlib::is_empty` borrows an array, slice, or vector and checks its length.
- `stdlib::ok` consumes a result and returns its success value as an option.
- `stdlib::and_then` invokes its callback once on `Some` and skips it on `None`.

## Synchronous file and standard-stream I/O

Call `stdlib::io::open`, `read`, `write`, `seek`, `close`,
`read_exact`, `write_all`, `stdin`, `stdout`, and `stderr` through the
`stdlib::io` namespace. The
[public contract](../../RFC.md#synchronous-file-io) covers access modes,
progress, EOF, seek, and portable errors.
The compound operations report the completed prefix when a transfer fails.
`stdin()`, `stdout()`, and `stderr()` return owned duplicates of standard
input, standard output, and standard error. Use `read` on the input handle
and `write` or `write_all` on the output and error handles. The same calls
work with redirected pipes.
Closing a duplicate preserves the corresponding process descriptor.

`stdlib.File` is a target-selected move-only record. A successful kernel
open yields the resource needed to construct it. Moving it transfers
ownership. Explicit `close` consumes it on either outcome. Destruction
invokes the package's cleanup through the same single-attempt release
protocol.

The public types `FileAccess`, `FileCreation`, `IoError`, `ReadOutcome`,
and `SeekFrom` are enum declarations in `constants`. Construct or match
variants with paths such as `constant::stdlib::ReadOutcome::Bytes(count)`.
Construct options with `record::stdlib::OpenOptions { ... }`.
`TransferError` carries a package `IoError` and the transferred count.

### Available backends

`stdlib::checked_add`, `stdlib::checked_sub`, and `stdlib::checked_mul` accept
the same fixed-width integer type for both operands and return an option.
They share a borrowed first operand for the duration of a call. The
verified contract gives `Some(result)` for a representable result and
`None` for overflow.

`stdlib::unsigned_abs(value)` returns the unsigned magnitude of any `I64`.
The verified `U64` result includes the magnitude of the minimum `I64`.

Binding version `0.9.42` supplies synchronous file and standard-stream I/O
for Linux x86-64 and Apple Silicon macOS. Import `builtin` `0.4.32`,
`syscalls` `39`, and `darwin_io` `0.3.0` before importing the
[`0.9.42` package](0.9.42/manifest.json). Both targets use the same public
interfaces and contracts. The build target selects the `stdlib.io`
implementation in `bindings` and the `stdlib.File` record in
`structure_bindings`.

The Linux backend uses [syscalls](../syscalls/README.md). The macOS backend
uses [direct libSystem imports](../darwin_io/imports.json) through
`darwin_io`. Both accept byte paths and translate native results to the
portable I/O types. The macOS backend uses close-on-exec for owned file and
stream descriptors. Its read-prefix proof depends on the admitted Darwin
`read` boundary. [Publication and integration checks](../../build/server/README.md#apple-silicon-file-and-stream-io)

## Sequence traversal

`stdlib::iter(values)` borrows an array, slice, or vector and yields
shared references in order. It replaces `builtin::iter`. The
`enumerates_slice` contract verifies the cursor's initial state,
its exact element and advance at each step, and stable exhaustion.

`stdlib::iter_mut(values)` exclusively borrows a mutable sequence and
yields its elements in order. Each step transfers the remaining suffix
to the cursor and returns an exclusive borrow of the head. References
to different yielded elements can be live together. Use this function
when migrating calls to `builtin::iter_mut`.

`stdlib::split(values, predicate)` yields the segments between matching
elements, excluding those separators. Leading, trailing, and consecutive
separators produce empty segments. It calls the predicate lazily in input
order and replaces `builtin::split`.

`stdlib::zip(left, right)` yields pairs in order and stops each pull when
either input returns `None`. It only pulls the right input after the left
input yields a value. `stdlib::filter(values, predicate)` calls its predicate
on each candidate in input order and yields only the matching items.
Both wrappers preserve the behavior of inputs that can yield again after
returning `None`.

## Sequence search

`stdlib::position(values, predicate)` accepts a shared sequence and a
predicate that receives a shared reference to each element. It returns
the index of the first matching element, or `None` when all calls return
false. It invokes the predicate once per visited element, in slice order,
and stops immediately after a match. Its checked `first_observation`
contract records the actual observations of a potentially stateful predicate.

`stdlib::position_iter(iterator, predicate)` advances the supplied
iterator through the first match or until its first `None` event. The
predicate receives each yielded element and the returned index is
relative to the iterator state at the call. Use this interface when
migrating calls to `builtin::position`.

`stdlib::next(iterator)` advances the supplied iterator once. It returns
the yielded item in `Some` or returns `None` with the iterator state
left by that empty step. It replaces `builtin::next`.

The [earlier source publisher](../../build/server/stdlib_io_packages.py)
records the authoring workflow for binding version `0.9.21`. The package
at this directory's root is the frozen `0.9.41` Linux input used in
bootstrap evidence. The current publisher uses that input to add the
macOS bindings for `0.9.42`. Publication metadata records the actual
verification run, so regenerating a package can change its snapshot ID.

### Iterator filtering

`stdlib::filter(value, predicate)` owns its input iterator and predicate.
Creating it performs no pulls. Each pull gives the predicate a shared
reference to each item it encounters, in source order, and yields the
first item accepted by the predicate. The pull stops at the first
`None` from the source. A later pull can observe an item if the source
resumes after `None`.

The `filters_in_order(value, predicate)` contract checks the ordered
observations of each pull, including which items invoke the predicate
and where the output iterator stops. The checked body preserves each
effect of a stateful predicate by calling it once per inspected item.

`stdlib::cstring_from_bytes(bytes)` copies arbitrary bytes and appends the C
terminator, or returns the owned input copy with the index of the first
embedded NUL. The wrapper proof composes the checked byte search and prefix
copy with the validated native representation conversion.

Use `stdlib::to_owned`, `stdlib::push_str`, and `stdlib::push_char` for
owned UTF-8 text. `stdlib::to_string` formats a `U64` in decimal. The
`decimal_digits`, `write_decimal_digits`, and `write_decimal` helpers
provide checked decimal digits and copying into a mutable byte slice.
