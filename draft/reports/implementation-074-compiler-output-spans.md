# Compiler output reservation and initialized spans

This isolated U150 change starts from
`bdeed26b3d8c55d3646f8b846c426259d05ef3a1`. The replay uses the published
binary packages from wave6 `5e35ab9b9db305417198a07f1ad69ccdbc43894c`
as external inputs. Neither the catalog nor the public interfaces change.

## Checked callers

The Linux X86-64 compiler selection is
`316b7414f7158e8aa24baf338015e2122d25689f54409987a2faf3f59c1a6e8d`.
Its direct stdlib selection is
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.
The existing source and inverse Rust checks require the actual validator,
renderer, append implementation, call order, selected provider inputs,
runtime allocation operations, ownership exits and target. The additional
[composition check](../src/server/startup_frame/output_spans.rs) runs after
these checks in both workspace verification and native builds. It consumes
fresh linked evidence and binds each solver query to the exact publication
inputs, consumer and renderer digests, target, source hash, implementation,
contract, body and formula. The solver check or its matching local receipt
must succeed. The extra report is separate from the immutable linked subject.

- `project_helper` takes an exclusive caller allocation. The
  [span conditions](../src/server/startup_frame/output_spans/helper.smt2)
  use the checked renderer maximum of 164931 bytes. With the required
  13-byte prefix and nonempty suffix, preflight succeeds exactly when
  11 fixed bytes, the two supplied names and the suffix fit together.
  The five ordered append intervals lie inside capacity, preserve each
  arbitrary prior initialized byte and concatenate the replacement,
  implementation, underscore, contract and original suffix. The bounded
  append provider cannot fail after this preflight. Invalid input, scratch
  denial, renderer failure, bad prefix and insufficient room precede all
  destination changes. A granted scratch owner has one release path.
  The existing launcher uses two checked additions to 164942 under
  `i64::MAX`. Its empty successful reservation suffices even at the
  maximum render length. The launcher propagates nonzero status before
  conversion or stdout.
- `run_frame() -> U8` validates first. On the
  [single and paired paths](../src/server/startup_frame/output_spans/frame.smt2)
  a single reservation covers one or two worst-case outputs. The second
  render has at least one full bound left. It preserves the first prefix.
  Only the initialized concatenation reaches the stdout write. Denial
  returns 2, renderer errors pass through, empty output returns 1 and
  failed stdout acquisition or write returns 2. Each acquired owner
  has one release through a failing renderer or the converted vector.

These are closed conditional checks under the established allocation,
append, renderer and File premises. A write error can follow a partial
external write. No write-loop termination, allocator availability,
foreign loan release or Linux File read_exact guarantee follows.
The native status remains `unchecked`.

## API decisions left open

The following bindings have an unconditional result. Returning an empty
vector on allocation failure would conflate existing application outcomes
with denial. The selected `convert_reserved_output(owner: Allocation<U8>) -> ByteVec`
moves already initialized storage and needs no fresh allocation. The
separate `reserve_output(bytes: USize, allocation_error: U8)` returns
`{"result":["Allocation<U8>","U8"]}`. Its caller can select the denial byte.
The checked launcher uses the allocation intrinsics directly.

### `bootstrap_rust_compiller`

| Selected functions | Shared exact signature |
| --- | --- |
| `command_leaf`, `emit_offset`, `emit_read`, `project_call`, `rewrite_launcher`, `rewrite_renderer` | `(input: ByteSlice) -> ByteVec` |
| `command_full`, `guard_dispatch` | `(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec` |
| `command_dispatch` | `(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec` |
| `row_projector` | `(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, source_mode: U8, links: ByteSlice) -> ByteVec` |
| `authenticated_source`, `emit_join`, `emit_validator` | `(input: ByteSlice, links: ByteSlice) -> ByteVec` |
| `guard_rewrite` | `(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec` |
| `command_multi` | `(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec` |
| `rewrite_prefix` | `(source: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec` |

### `bootstrap_spg_framing`

| Selected functions | Shared exact signature |
| --- | --- |
| `helper_987d` | `(directory: ByteSlice, suffix: ByteSlice) -> ByteVec` |
| `helper_ac88` | `(domain: ByteSlice, material: ByteSlice) -> ByteVec` |
| `helper_445c` | `(input: ByteSlice) -> ByteVec` |
| `helper_0fbb`, `helper_511e`, `helper_6ec7`, `helper_8004`, `helper_8506`, `helper_877d`, `helper_9702`, `helper_a81e`, `helper_c1d6`, `helper_e2c7`, `helper_f3e6`, `helper_f899` | `(input: ByteSlice, prefix: ByteSlice) -> ByteVec` |
| `helper_c9fc` | `(input: ByteSlice, strings: Bool, prefix: ByteSlice) -> ByteVec` |
| `helper_fec6` | `(input: ByteSlice, type_hash: ByteSlice) -> ByteVec` |
| `helper_2746` | `(key: ByteSlice, content: ByteSlice) -> ByteVec` |
| `helper_3043` | `(members: ByteSlice, expected_type: ByteSlice) -> ByteVec` |
| `helper_4e81`, `helper_af52` | `(payload: ByteSlice) -> ByteVec` |
| `helper_b8c5` | `(record: ByteSlice) -> ByteVec` |
| `helper_dcba` | `(record: ByteSlice, declaration: Bool) -> ByteVec` |
| `helper_5afd` | `(record: ByteSlice, fields: ByteSlice, count: U8) -> ByteVec` |
| `helper_b287` | `(record: ByteSlice, fields: ByteSlice, stdlib_enum: Bool) -> ByteVec` |
| `helper_df1b` | `(record: ByteSlice, mode: U8, fields: ByteSlice, omit_key: Bool) -> ByteVec` |
| `helper_4c2f` | `(value: U64, signed: Bool, prefix: ByteSlice) -> ByteVec` |

The framing selection is
`f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`.
Its `write_bytes(bytes: ByteSlice) -> I32` already borrows initialized
bytes and propagates stdout failure as 2. It reserves no output.
The command root owns vector builders via `to_vec` and
`extend_from_slice`. Its exit code alone supplies no fallible allocation
contract for those operations. No framing binding accepts an Allocation.

**Options requiring a decision.** For `rewrite_prefix`, validate the prefix
and preflight the exact sum of 11, both name lengths and the remaining
source length. A caller could then pass an exclusively borrowed reserved
owner to a status-returning writer. For framing `helper_987d` at
`74abb4e6bd87b3a8915192be89c2a47bb4bcb716bacc0ac8b99d1ab18d54de93`,
the corresponding exact sum is directory length plus suffix length.
Preallocating elsewhere while leaving these bodies unchanged cannot
redirect their internal vector allocations. Alternatively adopt explicit
fallible results and propagate denial through callers, separately from
parse rejection. Multi-stage emitters also need checked size passes or
bounds for intermediate vectors. Both options require reviewed interfaces,
contracts and new dependency pins. Neither is enabled here.

## Focused reproduction

Use the conformance server and a clean extraction of the external
publication. The test creates a new store in each work directory.
The additional direct test replaces only the executable entry in a copy
of the captured compiler unit. It exercises the exact emitted helper,
reservation and conversion symbols with a nonempty destination prefix.
Separate executions use the unmodified MCP artifact and the existing
allocator observer.

```sh
work=$(mktemp -d)
wave=5e35ab9b9db305417198a07f1ad69ccdbc43894c
git archive "$wave" draft/packages/profiles/linux-framing draft/packages/bootstrap_rust_compiller \
  draft/build/server/tests/fixtures/compiler_publication.json | tar -x -C "$work"
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  startup_frame::output_spans:: startup_frame::ordinary_launcher:: --include-ignored
for store in file sqlite
do
  python3 -B draft/build/server/tests/bootstrap_output_spans_e2e.py \
    "$server" "$work/draft" "$work/$store" --store "$store"
done
```

## Evidence from this selection

Four focused Rust tests passed, including the existing launcher inverse
and the ordinary frame mutation test. For the latter, the captured
package wrapper was reversed and its ordinary source SHA-256 checked
before replay. The span tests obtained two unsatisfiability results and
13 countermodels for modified formulas, including accepting a one-byte
shortfall, rejecting exact fit, skipping the first dynamic addition,
shifting the suffix, losing the old prefix, missing a release and
suppressing denial, renderer or write failures.

The File and SQLite workspace reports were both `PARTIALLY_VERIFIED`.
The two additional checks were `VERIFIED`. Both stores restored all 35
named functions and independently reproduced their semantic BodyHash
and implementation identities. The selected build had 49 bindings.
The ordinary Rust digest was
`9127d1614fb3bf6f6fc5a246bea9fa05eadeca9c6dc106446e9f80c3baf516d4`.
The attached package entry compiled from bytes with SHA-256
`dc6902de7a1fce462d07ba67b311550f9342d3c9aee82478d81b0ae7fcf94b99`,
matching the wave6 seed.

| Checked consumer | Query on the restored selection |
| --- | --- |
| `project_helper` | `47df12c14bb797dc84e780b525101d33c7c4e157627e2bbc6d879c6a255b6118` |
| `run_frame` | `340f9d609db8ae569657fd239a0e362bd497ea67fb1ed39dc24490524e30ea38` |

The archived wave6 launcher report hash begins `23071095`. The local
O0 launcher report hash begins `380d3163`. The separate unchanged-base
build using the same archive and build inputs produced `76b6204b` when
the renderer append check invoked Z3. The local restored build reused
its exact receipt. The existing renderer subject includes that
`solver_check` observation and its derived digests propagate to the
consumers and launcher. Preserve these identities separately. The
new check never treats a matching Rust seed as matching proof evidence.

At the production checkpoint both stores rejected stale version and
import pins. Both ran the stock O0 artifact through 23 process cases
and nine further allocation traces, including scratch denial after
destination acquisition, failed stdout and a clean process retry.
The direct O0 test on both stores and a direct O3 test on the captured
File unit checked 16 destination cases each with a nonempty prefix,
invalid input before valid retry, short, exact and spare capacity,
and four caller-selected errors on an impossible request.
These observations do not establish behavior for all inputs.
The extended replay also checks reopening, stale generated-source
rejection, exact build inputs and optimized MCP artifacts.

### Completed replay

Both stores reopened after increasing the test harness startup deadline
to accommodate catalog revalidation. Each rejected the changed source
digest, reproduced the exact O0 build inputs, then built O3. The only
input difference for O3 was the requested optimization. The independently
built unchanged base at `bdeed26b` produced the identical `380d3163`
launcher report on warm replay. All four pre-existing linked report
sets (helper, renderer, frame and launcher) matched that warm baseline
across both workspace checks and all six successful builds after excluding
the two new sibling span reports. The separate archived `23071095` hash
was not reproduced. Its difference from the base remains unresolved.

For each of File O0, File O3, SQLite O0 and SQLite O3 the unmodified
MCP executable passed 23 stock cases and nine allocation traces.
That gives 128 process cases across the four combinations. The direct
test of the captured symbols passed 64 destination cases and 16 impossible
requests in total. The allocation trace checks one acquisition and
release without observed resizing, including on stdout failure.
Retry here starts a fresh process. No catalog edits or full matrix ran.
