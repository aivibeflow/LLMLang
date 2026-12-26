# Reserving the selected compiler and framing byte outputs

## Decision requested

All 16 compiler and 27 framing builders in the [selected rows](implementation-074-bytevec-rows.md)
return an unconditional owned `ByteVec`. All reference `stdlib.to_vec`.
None accepts an owned destination with a capacity premise. A borrowed
prefix can be empty, shared or exactly full. Even a constant 24-byte
return can fail to acquire storage. Returning empty on denial would
confuse resource failure with existing parse rejection or empty output.

Approve either or both of these interface changes before migrating the
selected graph. My recommendation is to start with the result form for
`helper_987d` and propagate through `command` and `main`.

* **Fallible result.** Return the existing result type with `ByteVec` success
  and a caller-selected `U8` failure. Check the exact size before the
  reservation. Return failure on unrepresentable size or denied storage,
  preserve existing empty results as successes and release all live
  temporary owners once on exit. Callers must decide how to surface the
  error before publishing output. No new process status is presumed.
* **Preallocated writer.** Take an exclusive `Allocation<U8>` destination,
  verify the required remaining space and return an explicit status.
  Preflight validation and all scratch storage before writing. Preserve the
  caller's initialized prefix on rejection. If parse rejection must be
  distinguishable from insufficient capacity, keep separate outcomes.
  Replace prefix copying with sequential writes into one owner only where
  aliases are excluded. Do not borrow the same destination as input.

| Option in selected rows | Count | Smallest change to consider |
| --- | ---: | --- |
| fixed | 8 | Reserve the constant envelope in the caller and pass a writer. Include any intermediate builders. |
| concat | 3 | Check the exact sum and reserve once inside a fallible result. |
| rewrite | 6 | Count accepted replacements with the same scanner, then reserve and emit. |
| forward | 4 | Propagate the selected child's result and handle own output branches with the same result type. |
| prefix | 14 | Pass one preflighted writer through each nested encoder. Keep the old prefix as separate input if callers can share it. |
| measure | 2 | Validate and sum the actual spans, then reserve once with failure propagation. |
| scratch | 6 | Make scratch acquisition fallible as well as the final result, including nested hashes and declarations. |

The rows give direct and transitive local callers for every proposed
change. A dash excludes only selected local calls. Entry points can also
be invoked externally. Rebind and verify every affected signature,
contract, implementation, dependency and receipt before publication.
The stdout `write_bytes(bytes: ByteSlice) -> I32` result cannot report a
failure inside an earlier unconditional producer. Both framing entry
paths also have builders of their own.

No public contract, package, selected implementation or label changed.
The 602 labels remain untouched. The selected `to_vec` uses
`allocation::values(slice::len(value))` and traps on a failed bounded
push. The selected `extend_from_slice` reserves the source length and
`push_value` reserves one. None exposes denial to these callers.
The already-reserved conversion and [compiler output spans](implementation-074-compiler-output-spans.md)
remain separate.

## Basis for the review bounds

Each expression bounds returned logical bytes on a normal return, including
early empty results. Arithmetic here is over natural numbers. Use checked
target arithmetic before allocation. An overflowing conservative estimate
alone cannot justify rejecting an otherwise representable exact answer.
Measure it first. A finite bound neither guarantees a grant nor accounts
for simultaneous scratch buffers. Input-dependent formulas with no cap
need runtime lengths. In the rows, n is the input, record or payload byte
length, p is prefix length, m is min(n, 4294967295), count is the U8 value
and other named terms are slice lengths.

These are body reviews with executable identity and arithmetic checks.
Only the local copy below has new ordinary server proof evidence.
The generator checks the pinned versions, selected manifests, imports,
signature links, semantic hashes, implementation hashes and referenced
stdlib contracts. Local edges come from typed body references so strings
containing generated code do not create edges. The scalar-only reference
view omits some calls. Each row includes the SHA-256 of regenerated named
text to identify the precise body alongside its semantic identities.

### Compiler

* `project_call` uses 9 + 10 + 5 + 4 + 10 + 5 + 5 + 5 bytes.
  `emit_offset` uses 14 + 5×10 + 3×5 and `emit_read` uses 14 + 5 + 5.
  `emit_join` uses 214 + 147 + 127 + 53 + 3×136. Allow also two
  136-byte temporary pinned names (7 + 64 + 1 + 64 each).
* `emit_validator` has 64 + 178 + 100 + 4×136 + 56 bytes around
  the 4442-byte shape. Same-width replacements, one-byte markers and
  one separating space per token including the final token cost at most
  4443 bytes. `row_projector` takes the maximum over these branches,
  its own 14 + 5×5 bytes and the two rewrite branches.
* `rewrite_prefix` validates the 13-byte prefix before retaining the
  suffix and adding 10 literal bytes, implementation, one separator and
  contract. A malformed prefix can return empty.
* The six scanners copy unchanged spans and consume disjoint matched
  tokens. Quoted skips do not increase the expansion. The script reads
  literal tables, checks both sides and computes the maximum ceiling of
  replacement length divided by consumed length, including unchanged
  bytes. The separate 11-byte same-width case fits rate one.
  `authenticated_source`, `guard_rewrite`, `rewrite_launcher`,
  `rewrite_renderer`, `command_leaf` and `command_multi` respectively
  have rates 2, 2, 5, 1, 5, 5. Their fixed allowances are 272,
  124 + 26 + 13, 201, 129, 198 + 63 + 87 + 44 and 129 + 63 + 87 + 44.
  `command_full`, `command_dispatch` and `guard_dispatch` forward
  results with child input lengths at most n.

### Framing

Helper names below use the four-digit suffix in the selected rows.

* 987d concatenates two entire slices. 2746 adds 44 literal bytes to
  key and content. 445c emits up to six bytes for a quoted scalar or
  18 + 64 + 2 for a hash. 4c2f appends at most 20 decimal bytes,
  including a possible sign for the signed magnitude.
* af52 uses 26 + 3 + 11 + 1 + 20 + 2. 4e81 has 54 fixed bytes and at
  most 16 variants of 1 + 9 + 2048 + 13 + 5 + 2 each. b287 wraps a
  declaration of at most 33302 bytes with at most n name bytes and
  119 others. Account separately for the identity (5 + name +
  declaration) and material with 20 additional bytes.
* ac88 returns 64 hex bytes but assembles domain + 11 + material.
  3043 also returns at most 64, assembling 11 + members then
  70 + members and invoking ac88 with domains of length 26 or 25.
  5afd emits four bytes plus the validated U32 span per field.
  Sum each span even if the same record bytes occur more than once.
* 8506 quotes with two delimiters and at most six bytes per input
  byte. c9fc adds quoted key, colon and quoted value or up to 20
  numeric bytes. c1d6 adds 10 + 2 + 12 + 2 plus escaping and four
  bytes per three-byte group rounded up on at most 1048576 bytes.
* Ten schema helpers copy the prefix, reject inputs above 32768 and
  scan once per distinct tag. 4999 reads a varint starting after the
  tag. Each accepted field advances to the same end on every scan,
  fits the packed cursor's low 16 bits and consumes at least two
  bytes besides its b payload bytes. Charge each match only to its
  own tag. For braces, commas, quoted names, colons, optional delimiters
  and defaults up to ten bytes use C = 2 + 16×tag count + 6×last name
  offset. The script checks distinct tags and monotone offsets. Charge
  one separator plus at most 2 + 6b, 20, 2 + 21b for packed numbers,
  23 + 12b or a child C + Rb. Starting at rate 24, take the maximum
  with 1 + max(child rate, ceil(child C / 2)) over children. Z3 checks
  each charge against parent rate × (b + 2) and finds a counterexample
  for a reduced packed rate. This checks the inequalities given the
  reviewed scanner premises.
* df1b uses 46 bytes for braces and trailer and up to six fields
  with 726 name bytes plus four delimiters each. Payloads are at most
  m. The maximum in the rows covers quoting, c1d6 (26 + 10m) and
  f3e6 with its schema cap.
* b8c5 caps n at 8192, uses at most 61 + 7n body bytes and 164
  additional bytes including pins. Include the 7836 to 2746 scratch
  path. fec6 uses at most 2 + 32×(20 + n + 84) for parts and
  131 + 2n outside. Members cost up to 2 + 32×85 before 3043.
  dcba caps n at 8192 and adds at most 213 including two 64-byte
  pins to the larger of fec6 and the member list. Include material
  of 5 + 64 + body and the nested 3043 and ac88 allocations.

## What runs today

**Existing hosted compiler.** The v6 seed `checked_bootstrap_prefix`
lowering in `native.rs` already checks the exact sum, reserves once
with `try_reserve_exact` and appends the five spans. The host propagates
`ArithmeticOverflow` or `InvalidInput` to the launcher. Its error path is
outside the public LLMLang return type. The self-emitted runtime in
`bootstrap_vector_runtime.rs` reserves separately for copy and append.
The hosted observation cannot be generalized to those operations.

Reusing the two retained MCP builds per store from the previous span
checks, the focused test checks the generated source digest, receipt
inputs and selected members. It feeds the actual layout frame through
`project-span-helper`. All four store and optimization combinations
produced 1075 bytes with SHA-256
`27a46362f4a5a79ac3b693119504acff3b6f7b2e19ae06a2b10fc0861cec58e4`.
Truncation gave status 1 without the watched allocation, injected denial
gave status 2 and both produced empty stdout. Fresh process retry gave
the identical output and one observed reservation and release. These
16 process checks leave the compiler partially verified and native
execution unchecked. The earlier archived launcher report discrepancy
remains open.

**Local two-slice result.** The selected 987d body copies directory then
extends by suffix. The test exercises a separate compatible algorithm
with a new result interface in a temporary package only.

```text
(directory: ByteSlice, suffix: ByteSlice, failure: U8) -> {"result":["ByteVec","U8"]}
```

The typed form requires the exact guard a ≤ USize maximum − b before
requesting b + a, a fresh successful option payload, two sequential
exclusive loans to the same pinned synchronous bounded append and a
single final transfer. The two shared inputs may coincide. The second
append sees `a` initialized bytes and `b` remaining slots. At arbitrary
index i below a + b the byte comes from directory at i if i < a and
suffix at i − a otherwise. Z3 checks this composition, range, arbitrary
grant, failure byte, initialized length and move/drop accounting on the
64-bit target. The provider has its own verification requirement.
Overflow is checked symbolically without constructing invalid slices.

| Local test identity | Hash |
| --- | --- |
| Version | `c05348bb508f79ac1bb5f415a0032156e2915155a63c6463f8aee92e9458d220` |
| Implementation | `94406d21556d601e07de42a127b3396db0910d2e3282c3bf00c9b5d15c2094ab` |
| Body | `fc169d632fa2f557e4b97bc36679af132f510679e5174672fb8cc9f37e05068d` |
| Target-independent local append | `c7d2343012155cd5789a531748e5c513912a42068be185b0635d62ad9e63ca9a` |

The same writer body placed for Linux reproduces the selected
`c9272f77` implementation in the rows. The local direct call rejects that
pin because it needs an actual platform binding. No provider receipt
is transferred between them. No active framing publication is claimed.

Two library and two server unit tests passed, including changed ASTs,
solver counterexamples and missing or stale receipts. File and SQLite
both authored, verified and committed the single and paired forms.
Independent projections and hashes matched. Renaming and trivia reused
the implementation. Wrong size, changed order, partial inputs, different
writer or contract, invalid transfer and a constant-byte provider were
rejected at authoring or verification. Clean cross-store import, reopen,
stale build refusal and replay passed. Eight Linux native builds covered
both forms at O0 and O3. The four paired builds exercised 80 successful
copies, 16 injected denials and 16 successful retries. Nonempty results
showed one allocation and one release at the recipient. Denial preserved
the requested byte including zero. These observations supplement the
proof and do not authorize growth, foreign memory or new ownership roles.

## Reproduction

Use a conformance build, Z3 and the exact external wave6 snapshot. The
File response retained from the earlier import and the fresh SQLite
capture produced identical rows. To regenerate both from scratch run

```sh
work=$(mktemp -d)
wave=5e35ab9b9db305417198a07f1ad69ccdbc43894c
git archive "$wave" draft/packages/profiles/linux-framing draft/packages/bootstrap_rust_compiller \
  draft/packages/bootstrap_spg_framing | tar -x -C "$work"
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib fallible_copy
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- fallible_copy:: --include-ignored
python3 -B draft/build/server/tests/unified_fallible_copy_e2e.py "$server"
for store in file sqlite
do
  python3 -B draft/build/server/tests/bootstrap_bytevec_decisions.py "$work/raw-$store" \
    --server "$server" --packages "$work/draft/packages" --store "$store" > "$work/$store.md"
  cmp draft/reports/implementation-074-bytevec-rows.md "$work/$store.md"
done
```

Pass the two retained output directories from the
[span reproduction](implementation-074-compiler-output-spans.md#focused-reproduction)
to the prefix probe while their optimized artifacts are still available.

```sh
python3 -B draft/build/server/tests/bootstrap_prefix_reservation_e2e.py "$file_output" "$sqlite_output"
```
