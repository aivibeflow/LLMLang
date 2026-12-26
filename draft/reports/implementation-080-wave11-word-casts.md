# U148 and U149 · Grouped scalar casts

Base `0b03b35ca5e5a3a597b4213791e5d4f41f8222a8`. This extends the
[wave 11 signature audit](implementation-080-wave11-type-spelling.md)
under [ADR-080](../adr/080-target-abi-word-integers.md).

## Reproduction and fix

On the base, with `v: U32`, ordinary unified authoring refused
`let x: UWord = ((v as UWord));` and accepted
`let x: U64 = (v as UWord);`. With `v: UWord`, grouping the cast in
`let x: USize = v as USize;` inserted a second conversion, changing
BodyHash and ImplHash. In `server/scalar_source.rs`, the statement parser
checked direct casts before the initializer stripped parentheses. The
initializer now checks the outer cast after removing plain grouping.
The active type check runs once and preserves the fixed-integer shorthand.
`library/named_function_text/ordinary_scalar.rs` renders both operations
of an actual nested proof conversion explicitly so reauthoring keeps
the inner target and the outer conversion, even for two identical targets.
The hash domains, backend tags and historical grammar are unchanged.

A focused scan of the last field of `archived_function_rows(DRAFT / path)`
for each `path` in `labeled_named_catalog_e2e.WAVE["unified"]` found 625
stored texts across 39 selections. 181 contain the token `USize`, zero
contain `IWord` or `UWord`, and zero match the affected printed form
`let (?:mut )?\w+: [UI]\w+ = \([^;]* as [UI]\w+\);`.
This checks stored text only. No catalog or historical identities changed.
Outside this inventory, formerly ambiguous nested local text may require
reauthoring with both conversions explicit. No automatic migration is assumed.

## Evidence

From the repository root with the existing solver, Rust musl target and QEMU installed

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cd draft/build/server
python3 -B tests/unified_word_casts_e2e.py target/debug/llmlang-server
python3 -B tests/unified_layout_eligibility.py target/debug/llmlang-server
python3 -B tests/unified_target_word_e2e.py target/debug/llmlang-server --qemu-i386 "$(command -v qemu-i386)"
python3 -B tests/unified_size_spelling_e2e.py target/debug/llmlang-server
```

* File and SQLite each exercise seven cast chains in fresh workspaces
  with zero, one and three groups and with regenerated named source.
  The suite compares full rows, recomputes both hashes from semantic
  fields, counts conversions, verifies, commits and restores through Git.
  Ten invalid inputs per store leave revision zero.
* A portable I32 provider uses a grouped UWord local and returns seven.
  Its public guarantee is `result >= 1`. The portable caller requiring
  zero as a lower bound verifies. Requiring two fails verification and
  commit. The checks reconcile exact candidate version, implementation
  and contract hashes. Linux x86-64 build replay refuses removal of
  bindings, dependency selections or refinement contexts independently.
* `server/word_verification.rs` derives inputs from word-using ASTs.
  The mixed test checks both signed and unsigned receipts per function
  in each batch. Three portable functions resolve at 32 and 64 bits.
  The x86-64-only maximum stays at 64 bits in both batches. The separate
  target suite checks scoped maxima, unsupported scopes, spelling and
  shadowing, overflow and stale receipts with x86-64 and emulated i686.
  Native observations are separate from solver results.

## Remaining boundaries

* `server/callable_source.rs` uses edition-aware body type parsing.
  `library/named_function_text/sum_call.rs::scalar` has a closed
  instantiation list excluding word and size arguments. Scalar casts
  reject parameterized targets. `server/contract_frontend.rs` handles
  USize as an integer and `server/scalar_backend.rs` maps the internal
  usize tag back to USize. Word proofs use ABI specialization. No new
  generic or contract forms were admitted.
* `server/dependency_upgrade/effects.rs::intermediates` still refuses
  usize in callback feature analysis with a misleading target-word
  diagnostic. This is a fixed 64-bit type. The refusal is regression
  tested and the message occurs in tracked `syscalls/function_features.pb`
  under both linux-descriptors and linux-framing. Coordinate diagnostic
  regeneration with the catalog writer. Any expansion of callback
  eligibility needs its own feature and lowering evidence. Direct
  verification and explicit binding do not imply discovery eligibility.
* Linux i686 still requires a closed scalar word package. No additional
  ABI, generic instantiation, target-specific public premise, Darwin
  execution or release matrix is claimed.
