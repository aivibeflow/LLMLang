# Preflight for framing spans and comparison material

This is a proof-only follow-up to the [capacity checks and migration order](implementation-074-bytevec-capacity-checks.md)
at `6c22436b6673ccb01d65922fd3ffeda40847776c`. The selected framing
version is `f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`.
The [MCP test](../build/server/tests/bytevec_preflight_e2e.py) checks
the [selected rows](implementation-074-bytevec-rows.md) against the two
retained store captures. The 43 signatures, Boolean helper, product
records, dependencies and proof gates are unchanged.

**Scope.** Five scalar functions have ordinary server proofs in an
isolated test package. The linked Linux harness calls those functions
and the existing reserve, bounded append and consuming conversion
providers. The outer loops, saved slice plan, single commit and comparison
continuation belong to the [Rust witness](../build/server/tests/fixtures/bytevec_preflight.rs).
The [independent implications](../build/server/tests/bytevec_preflight_lemmas.py)
check their arithmetic and frame assumptions. No product loop,
comparison provider or composite caller has acquired a new proof.

## Local proof receipt

| LLMLang function | Checked property |
| --- | --- |
| word | Four U8 inputs form the U32 little-endian value. The four scaled terms occupy disjoint byte positions. |
| descriptor | A U8 field index i can be read only when 8i + 8 fits the supplied extent. |
| measure | Reject an out-of-record span or unrepresentable cumulative length. Otherwise return used + 4 + length. |
| fits | Remaining space is tested by subtraction after checking the prefix. The result equals the mathematical sum test. |
| material | Return the checked sum of content, domain and 44 literal bytes. |

The two local length functions use zero as an internal failure signal
because a **single** accepted descriptor contributes at least four bytes
and comparison material is at least 44 bytes. This signal never represents
a whole batch result. A zero-count batch starts and ends with zero bytes
and succeeds. No caller-visible error convention is selected.

Both stores verified all five body and refinement pairs with inhabited
domains. They also checked the Linux append body and public refinement.
A changed byte multiplier, field stride, end comparison, remaining-space
guard and material threshold each gave a confirmed source counterexample
and refused commit on both stores. For example, testing total capacity
instead of remaining space accepted one extra byte with capacity and
prefix both one. Rejecting equality of end and extent ruled out a valid
zero-length span.

* Temporary package version `d2d5c0aa6be51f78d74e11080c0596a7bbbe7d76534ebe0cd7329a41b2cf2961`.
* Linux append `c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a`.
  The test reproduces this implementation with its target and bounded
  append rule in the temporary package. It links the exported symbol.
  It creates no new cross-package binding or portable direct-call grant.
* Generated source `884f251179d59a0e1980cea4eb5aad6922dbcc07460fbcb31c2de88fea9fd246`
  for both stores and levels.

Each Git export was imported into a fresh opposite-store state. Import
started unchecked. Reopen reproduced that export's entire table set,
including its own verification runs. Independent authoring agreed on
every table except verification runs. Workspace verification was
repeated, a stale version was refused, and O0 and O3 builds checked
all eight exported identities and the generated source.

## Selected helper_5afd

The selected body appends a four-byte header before validating the record
slice. A later bad span can return an empty vector after private work.
Writing this sequence directly into caller storage would expose partial
bytes. The witness uses the following conditional transition.

```text
immutable record and descriptors
    -> validate every field, retain exact header and payload references
    -> measure total, check remaining space
    -> request private scratch, append the retained spans in order
    -> consume the initialized bytes, make one bounded caller append
    -> advance the caller cursor only after that append succeeds
```

The header comes from bytes 4 through 7 of each eight-byte descriptor,
including a zero-length payload. Overlapping record spans are charged
separately. Descriptor decoding follows the selected 01cc word order.
The witness retains at most 255 pairs of immutable references in test
stack storage. A migration must prove that storage suitable or rewalk
the same immutable descriptors and prove identical decisions and order.
An equal second-pass total does not imply equal bytes.

After i accepted spans the mathematical total is the sum of the first i
header and payload lengths and is at most i × (4 + 4294967295).
The largest bound at 255 is 1095216661245 bytes. The arithmetic also
checks an arbitrary incoming total near USize maximum independently
of reachability from this loop. For replay, the remaining sum must
cover the next four bytes and its exact payload. At arbitrary byte
index the append rule preserves the prior prefix and selects the
saved header or record byte in its own interval.

## Selected helper_7836

The 64-byte expected-key width check runs first. A wrong width returns
false without material construction. The selected 2746 order is
34 literal bytes, content, eight literal bytes, domain and two final
bytes. Only after the checked total, storage grant and complete copy
can comparison run. The test extracts those literals from named text.
A denial carrying byte zero remains distinct from a successful false
comparison. Both true and false comparisons release the private owner
once. The witness uses a fixed independently computed expected digest
and checks the complete material against that fixture. It does not
execute or verify the selected 6a0f, 1d23 and b137 comparison chain.
In particular the existing b137 length guard of 6291968 bytes remains
a comparison constraint, separate from reservation arithmetic.

## Three distinct checks

1. The selected arithmetic uses a 64-bit USize. Overflow is rejected
   before requesting memory. The scalar proofs include exact maximum
   and the first overflowing sum.
2. The Linux x86_64 Rust backend refused a byte allocation of
   `isize::MAX + 1` without reaching the observed allocator. The logical
   sum fits USize. This limit belongs to that tested backend.
3. The existing allocator observer denied a layout-admissible 329862-byte
   request. Three different caller bytes survived denials before a
   successful retry on the same initialized destination. The comparison
   denial skipped the predicate. A denied grant produced no release.
   Each successful nonempty scratch operation showed one acquisition
   and one release, with no observed resizing.

The four native runs each exercised 1024 single-byte word placements,
512 descriptor thresholds, 2040 truncated descriptor lengths and 255
malformed-field positions, plus overlapping spans, empty success, exact
fit, one-byte shortage, range and arithmetic boundaries, allocation
failure, retry, cleanup and comparison outcomes. The external Z3 run
checked 11 implications and seven satisfiable controls, including a
changed replay length and a different slice with the same length. It
assumes the saved-plan invariant and existing append rule. The solver
does not derive loop induction or ownership from either product body.

## Migration prerequisites

* For an owned result, prevalidate 5afd and acquire the final owner once.
  On malformed input preserve the existing empty result. Keep acquisition
  failure distinct up through framing command and main.
* For a caller-owned write, validate the whole plan, remaining capacity,
  exclusive destination and any scratch or plan storage before mutation.
  Discharge all subsequent append and nonescape obligations. A staged
  single append is the tested fallback when atomic rejection matters.
* Prepare 2746 before 7836. Propagate material denial separately through
  7836, b8c5, command and main. Preserve ordinary comparison false for
  invalid expected width and comparison mismatch. A Boolean return alone
  cannot communicate the additional failure.
* Both options require owner selection, actual loop and cleanup proofs,
  approved propagation at the entry point, and full dependency and
  receipt rebinding. The private Rust test outcomes imply no new policy.

## Reproduction

Use the raw File and SQLite captures from the
[inventory steps](implementation-074-bytevec-decisions.md#reproduction),
Python Z3 bindings and the unified conformance server.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/bytevec_preflight_lemmas.py
python3 -B draft/build/server/tests/bytevec_preflight_e2e.py "$server" "$work/raw-file" "$work/raw-sqlite"
```

No launcher matrix, public migration or foreign-memory admission ran.
