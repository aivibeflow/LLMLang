# Standard library

Import [builtin](../builtin/README.md), [syscalls](../syscalls/README.md)
and then `stdlib` through MCP. Use the
[current catalog](../../build/server/tests/fixtures/maintained_feature_profiles.json)
to check the returned version hashes.

## Available backends

The package contains 45 implementations for 43 interface names. Of these
implementations, 21 are portable and 24 target Linux x86-64. Both
`append_bytes` and `push_value` have portable and Linux x86-64 bindings
with the same signature and contract. The file and standard-stream
bindings select the Linux implementation of `stdlib.File`. The package
has no published macOS file backend.

The public prototypes of `io.open`, `io.stdin`, `io.stdout`, `io.stderr`,
`io.read`, `io.write`, `io.write_all`, `io.seek`, `io.close` and
`File.dispose` use `StructureByName<stdlib.File>`. A caller retains that
public prototype. The selected publication resolves its `stdlib.File`
binding for the target ABI to the exact type, layout and owning
declaration used by the implementation. The ownership and borrow modes
remain part of the signature. `OpenOptions` and `TransferError` retain
their exact declaration hashes.

## Source helpers

- `stdlib::checked_add`, `checked_sub` and `checked_mul` take operands of
  the same fixed-width integer type. They return `Some(result)` when the
  result fits and `None` on overflow.
- `stdlib::unsigned_abs` returns the magnitude of any `I64` as a `U64`,
  including the magnitude of the minimum `I64`.
- `stdlib::is_ascii_digit` tests whether a byte is in the ASCII digit range.
- `stdlib::is_empty` tests whether a sequence has zero elements.
- `stdlib::ok` and `stdlib::result_ok` consume a result and return its
  success value as an option. `stdlib::and_then` invokes its callback once
  on `Some` and skips it on `None`.

## Synchronous file and standard-stream I/O

Use `stdlib::io::open(path, options)` with a byte path and a
`record::stdlib::OpenOptions` value. The `FileAccess` and `FileCreation`
enums describe access and creation modes. The returned `File` owns its
descriptor. Explicit `close` consumes the file even if release fails.
An owned file that goes out of scope uses `File.dispose` to release the
descriptor once.

The stored `open` definition pins the local `cstring_from_bytes`
conversion and its contract. It requires the `openat`, `stat` and
`fstat` interfaces from the pinned [syscalls](../syscalls/README.md)
package. An embedded NUL in the path returns `InvalidInput` before
`openat` runs.

`stdin()`, `stdout()` and `stderr()` return owned close-on-exec duplicates
of the standard descriptors. Closing a duplicate preserves the original
descriptor. The same API works with redirected pipes.

- `read` distinguishes `ReadOutcome::EmptyRequest`, `ReadOutcome::Eof`
  and `ReadOutcome::Bytes(count)`. Only the reported prefix contains
  newly read bytes.
- `write` returns the number of bytes written. `write_all` retries
  interrupted writes and reports the completed prefix and cause in
  `TransferError` on failure.
- `seek` accepts a `SeekFrom` value relative to the start, current
  position or end. It returns the new absolute position.

The [I/O specification](../../RFC.md#synchronous-file-io) describes
`IoError` and the transfer rules. The
[descriptor tests](../../../tools/bootstrap/check_linux_descriptor_transfer.py)
check ownership, duplication and cleanup against the pinned Linux providers.

## Sequence traversal

`stdlib::iter(values)` borrows a sequence and yields shared references
in order. `iter_mut` exclusively borrows a mutable sequence. Each step
transfers the remaining suffix to the cursor and yields an exclusive
borrow of the head. References to distinct yielded elements can coexist.

`stdlib::split(values, predicate)` lazily yields segments between matching
elements, excluding the separators. Leading, trailing and consecutive
separators produce empty segments. `zip(left, right)` pulls the right
input only after the left yields an item. A pull ends at the first
`None` from either input.

### Iterator filtering

`stdlib::filter(value, predicate)` owns the iterator and predicate.
Construction performs no pulls. Each pull calls the predicate once
per inspected item, in order, and returns the first accepted item.
After a `None`, a later pull can still observe an item if the source
resumes.

## Sequence search

`stdlib::position(values, predicate)` visits elements by shared reference
and returns the index of the first match. `position_iter(iterator, predicate)`
consumes items through the first match or the first `None`. Its index is
relative to the iterator state at the start of the call. `next(iterator)`
advances the iterator once. `first_byte(bytes, needle)` returns the first
matching byte index as an `Option<USize>`.

## Buffers, text and decimal formatting

- `push_value` appends one item to a vector. `extend_from_slice` appends
  cloned items, and `to_vec` builds an owned vector.
- `append_byte(dst, prefix, byte)` returns the new prefix length or the
  original length if there is no room. `append_bytes(output, input)`
  checks the available allocation capacity before copying.
- `join(values, separator, spare)` returns a byte allocation with room for
  the requested spare bytes or an error code. `join_owned(values, separator)`
  returns a byte vector and traps on capacity overflow.
- `cstring_from_bytes` copies bytes and appends a C terminator. An embedded
  NUL returns the owned copy and the index of the first NUL.
- `to_owned`, `push_str` and `push_char` construct or extend owned UTF-8
  text. `to_string` formats a `U64` in decimal.
- `decimal_digits` produces the 20 digits of a zero-padded `U64`.
  `write_decimal_digits` and `write_decimal` write the significant digits
  at the end of a byte slice and return their starting index. A slice
  shorter than 20 bytes stays unchanged and its length is returned.
