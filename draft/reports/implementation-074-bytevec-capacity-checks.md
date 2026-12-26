# Capacity evidence and migration order for 43 selected builders

The [exact inventory](implementation-074-bytevec-rows.md) and
[decision options](implementation-074-bytevec-decisions.md) remain unchanged.
This follow-up uses the isolated base
`4b395e1ad637b78d244766f484114f3112795130`. No public interface,
binding, catalog label or proof status changed. **No current builder
gains an allocation failure channel from these calculations.**

## Evidence by scope

| Evidence | Result | Limit |
| --- | --- | --- |
| [Bound checker](../build/server/tests/bootstrap_bytevec_bounds.py) | Both store captures agree for 43 builders, 16 temporary buffers, 125 implications and 26 satisfiable controls per capture | Conditional arithmetic, including some manually transcribed path summaries |
| [Scanner replay](../build/server/tests/bootstrap_bytevec_scanners.py) | 31 outputs and 31 malformed inputs per captured seed and optimization, 248 checks in total | Native observations with the test entry substituted |
| [Local bounded append](../build/server/tests/unified_stdlib_bounded_append_e2e.py) | Four cold native oracles with 1166 checks each, matching build inputs on cross-store recovery | Target-independent local provider `c7d23430` only |
| [Local guarded copy](../build/server/tests/unified_fallible_copy_e2e.py) | Both typed forms verified and committed on File and SQLite, recovered in opposite stores and executed at O0 and O3 | Exact approved local one- and two-append shapes |
| [Hosted prefix](../build/server/tests/bootstrap_prefix_reservation_e2e.py) | 16 process checks, including a denied reservation and retry | The existing hosted path alone |

The bound checker recomputes the inventory from the captured MCP tables,
requires byte equality with the checked-in rows, then parses the displayed
bounds as integer expressions. It checks the premises for satisfiability
before each implication. Changed named text and a damaged body hash are
negative controls. Counts exclude the inventory generator's own schema
queries. No new proof receipt is written by either Python checker.

### What the arithmetic checks establish

For an ordered list of nonnegative lengths, each prefix fits its envelope.
If that envelope fits USize, each next span fits the remaining space and
the updated length is representable. Scaled spans use the equivalent test
`amount <= (capacity - used) / rate` after proving `used <= capacity`.
For groups of three, quotient plus a nonzero-remainder indicator avoids
overflowing `size + 2`. A loose size estimate can overflow even when the
actual escaped output fits. The actual amount must then be measured.

The abstract frame check uses an arbitrary index and the append update
rule. The proposed two-acquisition model releases scratch on second
denial, releases both on later invalidation, and transfers only the final
owner on success. The checker also finds witnesses for omitted releases,
incorrect fits using total capacity, premature header writes, dropped
escape bytes, bad offsets, overlapping record spans, malformed quote
steps without guards and duplicate interval charges. These are controls
on the model. They do not demonstrate bugs or prove cleanup in the 43
existing functions.

The ordinary MCP proof covers the local exact syntax with a freshly
reserved owner. The paired run repeated 80 successful copies, 16 denied
grants and 16 successful retries. Only the initialized prefix crosses the
success boundary. The platform-specific `c9272f77` binding remains
inadmissible as a local direct callee. Tests retain that refusal.

### Source links and open premises

* **Straight-line spans.** The checker consumes the entire builder tail
  of `project_call`, `emit_read`, `emit_offset`, `emit_join`,
  `rewrite_prefix`, `helper_987d`, `helper_2746` and the local branch
  of `row_projector`. Literal lengths, byte-array arities, guarded suffix,
  links ranges and intermediate owners determine the ordered lengths.
  Seven successful tails equal their listed bounds. The eighth emits 39
  bytes inside a larger dispatch envelope. The result assumes a valid
  path reaching the tail and successful providers. Front-end recognition,
  all preceding indices and exceptional exits are outside this calculation.
  The four dispatchers use actual selected child edges and assume child
  input length at most the parent's.
* **Remaining fixed shapes.** Validator heads, tails and shape lengths
  come from the literal tables. Each token must preserve its width,
  including replacement markers, with one space charged per token.
  The framing cases 445c, af52 and 4e81 require the successful hash
  guard to imply 64 bytes, mutually exclusive value branches, at most
  20 digit iterations and at most 16 variants within the 2048-byte cap.
  The arithmetic accounts for optional fields at their maxima.
* **Prefix.** For 4c2f the unsigned magnitude vanishes after 20 decimal
  divisions. Signed magnitude needs at most 19 digits and a sign.
  For 8506 all 256 values are charged from the selected escape arms.
  For c9fc the key and value are validated subslices and the number
  branch uses the decimal bound. For c1d6 each entered payload block
  adds four bytes and the payload guard caps it at 1048576. The format
  prefix may already have been copied when this guard fails. A writer
  must move this validation ahead of visible writes.
* **Ten schemas.** The checker verifies the packed length and cursor
  arithmetic within 32768 bytes, per-match charges, checked scaling and
  the packed-number step. It requires the selected distinct-tag tables
  and accounting guards. Remaining premises are scan progress on every
  accepted field, the same partition on rescans, charging each occurrence
  once, defaults and delimiters once per tag, and propagating nested
  rejection before publication. The final accounted-length test alone
  cannot establish the intermediate bound on malformed input.
* **Measured output.** For 5afd the checked invariant after i accepted
  fields is `used <= i × (4 + min(n, U32_MAX))`. The source-order
  check and step include the four-byte header **before** the record
  range test. A concrete failure is one complete descriptor with start
  equal to record length and length one. A writer cannot expose those
  four bytes on this rejection. Prevalidate the entire descriptor list,
  including duplicates. For df1b the checker reads each base and width
  and the offsets table, computes the largest contiguous name charge
  and checks six maximum payloads. The argument assumes complete
  descriptors, validated subslices and one encoding per selected item.
  Omitting the key can only reduce this bound.
* **Scratch.** The table below accounts for temporary logical capacities
  separately. It assumes bounded field/member counts, validated labels,
  selected declaration branches, the 32 digest-byte loop and successful
  child lengths. The actual concurrent live set, intermediate prefix
  clones, all failure exits and release order still need provider and
  caller proofs. The figures do not bound peak allocator demand.

| Temporary owners | Capacity per owner, in acquisition or construction order |
| --- | --- |
| emit_join names | 136 each for offset and read |
| ac88 input | domain + 11 + material |
| 3043 shape material, hash input, type material, hash input | 11 + members, 48 + members, 70 + members, 106 + members |
| b287 identity and material | 5 + n + 33302, 25 + n + 33302 |
| b8c5 body and 7836 material | 61 + 7t, 127 + 7t |
| fec6 member and field buffers | 2722, 2 + 32 × (104 + n) |
| dcba member buffer or declaration material and hash input | 2722 or 3530 + 34t and 3573 + 34t |

Here t is min(n, 8192). Each owner still needs its own checked arithmetic
and fallible grant or a proved caller-supplied region.

### Scanner evidence

The independent scanner splits retained ranges, skips quoted text where
required and applies the first matching replacement. It reads literal
inputs, headers and ordered tables from the selected named bodies.
It compares the concatenated bytes against the exact emitted symbols
in the retained v6 unit at both optimization levels. The test checks
the unit digest, implementation and named-text pins. It truncates each
literal input or leaves the final quote unterminated for the variable
source. All such cases returned empty.

| Function | Successful test cases | Largest observed result in bytes |
| --- | ---: | ---: |
| command_leaf | 20 | 14059 |
| command_multi | 5 | 91374 |
| guard_rewrite | 1 | 2334 |
| rewrite_launcher | 1 | 2343 |
| rewrite_renderer | 1 | 10698 |
| authenticated_source | 3 | 392 |

The first five have explicit input equality guards. The 20 leaf arms
include the main omissions [510,653) and [2003,2484) and the scanner
override. The four multi arms include a fifth case for the permitted
non-full guard, skipping [1634,2188) after starting at 2. Guard rewrite
also stops at 2979. The launcher scans raw bytes. Renderer respects
quotes. These maxima are test results. The authenticated source accepts
arbitrary input for three link choices and has no such finite literal
enumeration. Its sample maximum is especially unsuitable as a capacity.

For all six the general implication assumes disjoint consumed intervals,
an unchanged cursor that never overtakes the scan cursor, positive
operand widths, guarded escape increments, no token crossing a skip
boundary, and a single final tail copy. The checked table ratios and
accumulation step depend on those premises. A full source proof would
also have to cover partial output on malformed quotes and tie rejection
and cleanup to the selected caller. No new invariant syntax is assumed.

## Caller migration order for either decision

The checker computes reverse caller closure and removes acyclic leaf
layers using selected implementation edges. Each row can be prepared
together. Rebind and verify the complete closure before publishing it.
The helper prefix is omitted below. Package order is independent.

| Layer | Compiler | Framing |
| ---: | --- | --- |
| 1 | authenticated_source, command_leaf, command_multi, emit_join, emit_offset, emit_read, emit_validator, guard_rewrite, project_call, rewrite_launcher, rewrite_prefix, rewrite_renderer | 2746, 445c, 4c2f, 4e81, 5afd, 8506, 987d, ac88, af52 |
| 2 | command_full, guard_dispatch, row_projector | 3043, 7836, b287, c1d6, c9fc |
| 3 | command_dispatch | 877d, a81e, b8c5, fec6 |
| 4 | main | 0fbb, dcba |
| 5 | | 6ec7 |
| 6 | | e2c7 |
| 7 | | 511e |
| 8 | | 9702 |
| 9 | | f899 |
| 10 | | 8004 |
| 11 | | f3e6 |
| 12 | | df1b |
| 13 | | command |
| 14 | | main |

* **Uniform fallible result.** Give each builder an explicit allocation
  outcome and propagate it along these layers. Keep successful empty
  results distinct. In particular 7836 must preserve the Boolean match
  outcome separately from failure to build 2746 material. Both entry
  paths need an approved mapping before the first external write.
* **Combined option.** Prepare exclusive writers for the eight fixed
  and fourteen prefix rows, with checked remaining space for the entire
  operation. Use fallible ownership for the other rows. Dispatchers and
  scratch builders that call writers acquire storage first. At a shared
  prefix boundary either continue one exclusive owner after the prior
  loan ends or provide a disjoint initialized input. Validate every
  downstream rejection condition and scratch acquisition before making
  destination changes visible. Preserve the same caller order and the
  separate Boolean outcome in 7836.

Neither option has been applied. Public API choice, error propagation,
exact staged rebindings and all-path proofs remain open.

## Reproduction

Use the raw File and SQLite directories from the
[inventory reproduction](implementation-074-bytevec-decisions.md#reproduction)
and the retained File and SQLite directories from the
[span reproduction](implementation-074-compiler-output-spans.md#focused-reproduction).
The arithmetic checks use Z3 and its Python bindings (tested with 4.13.3).
Run with Python assertions enabled.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
for store in file sqlite
do
  python3 -B draft/build/server/tests/bootstrap_bytevec_bounds.py "$work/raw-$store"
  python3 -B draft/build/server/tests/unified_stdlib_bounded_append_e2e.py "$server" --state-store "$store"
done
python3 -B draft/build/server/tests/unified_fallible_copy_e2e.py "$server"
python3 -B draft/build/server/tests/bootstrap_bytevec_scanners.py "$file_output" "$sqlite_output"
python3 -B draft/build/server/tests/bootstrap_prefix_reservation_e2e.py "$file_output" "$sqlite_output"
```

This pass reused the two inventory captures and retained native units.
It did not rebuild the launcher matrix or resolve the earlier archived
launcher discrepancy. It grants no foreign-memory, platform or hardware
authority.
