# Denied reservation in the selected renderer append provider

The guarded renderer comparison exercises successful vector operations.
This experiment asks whether its selected `stdlib.extend_from_slice`
returns when Rust receives a null pointer for a reservation. In a
separate Linux x86-64 child, the test allocator refuses one tiny
allocation request. The experiment uses no host memory pressure.

The existing joint receipt binds owner `cdaa867f…`, stdlib `03601845…`
and append implementation `9293088e…`. The
[probe](../build/server/tests/renderer_append_reservation_e2e.py)
checks the exact identities, transitive package pins, required contract,
and native source digests. The provider is compiled at O0 and O3 from
the checked native source and the separate Rust
[driver](../build/server/tests/fixtures/renderer_append_reservation_driver.rs)
links its exported generic symbol at `u8`. The driver uses a full
32-byte vector. Its allocator delegates to `System` except when the
first reallocation of that exact pointer from a size of 32 bytes and
alignment of one to a size of 64 bytes is armed to fail.

```mermaid
flowchart LR
  Receipt["cdaa and 036 joint receipt"] --> Source["Authenticated ordinary Rust unit"]
  Source --> Native["Rust 1.85.1 library at O0 and O3"]
  Native --> Probe["Child calls selected append at U8"]
  Probe --> Alloc["Watch the 32 to 64-byte vector growth"]
  Alloc --> Returned["Inactive and empty controls return"]
  Alloc --> Aborted["Denied growth ends with SIGABRT"]
```

The receipt binds the whole Rust unit containing the original selected
provider. The separate driver isolates the provider from the renderer
and distinguishes a real request from the empty-source path. The
child does not write a core dump.

| Mode | Source length | Observed at O0 and O3 |
| --- | ---: | --- |
| Inactive hook | 3 bytes | Returns with the original 32-byte prefix and three ordered suffix bytes. One growth request matches the hook. |
| Armed hook with empty source | 0 bytes | Returns with length 32. The hook stays armed and matches zero growth requests. |
| Armed hook with nonempty source | 3 bytes | Terminates with SIGABRT and emits `memory allocation of 64 bytes failed`. |

The [machine-readable observations](implementation-073-075-renderer-append-reservation.json)
record the exact toolchain, source and linked artifacts from the fresh
capture. These six observations cover the tested provider calls on the pinned Rust
runtime and synthetic global allocator. They leave open the behavior of
the full renderer on allocation failure, universal allocator or runtime
behavior, and the contents of the vector after refusal. The experiment
does not establish a language guarantee or change publication policy.
A direct outcome table captures all observed cases without estimating
performance.

## Ordinary append publication and native replay

The [ordinary MCP replay](../build/server/tests/renderer_append_publication_e2e.py)
starts with the reviewed Linux I/O regeneration and uses
`apply_change_set`, `verify_workspace` and `commit_workspace` to reproduce
combined stdlib `03601845…`. It builds the selected library with
`build_package` and links the same private observer directly to that
library. A clean Git clone supplies the restored package bytes for each
empty File and SQLite catalog. The compiler, published append symbol and
native build inputs are checked at O0 and O3. The observer supplies the
synthetic allocator in its own child process.

| Case | Observed in all four cold builds |
| --- | --- |
| Growth delegated | Returns length 35 with the 32-byte prefix and ordered suffix `00 17 ff`. The observer matches one growth request. |
| Empty source while armed | Returns length 32 with the original prefix. The observer matches zero growth requests and stays armed. |
| Growth denied | The child terminates with SIGABRT and emits `memory allocation of 64 bytes failed`. |

The [ordinary observations](implementation-073-075-renderer-append-publication.json)
record all 12 child outcomes, the library digests, and the ordinary
proof checks, selected binding and build input digests. The daemon was built from
`4a83cbdf58e32f18866615a786c0e012a540cfd4` with
`unified-conformance`. The generated Rust checksum matches
across the cold builds. Each linked library has its own artifact
digest. The denied-reservation result agrees with the detached
provider receipt. The separate whole-renderer receipt still covers
the 49-to-98-byte growth in its private detached executable.

The independently encoded canonical AST has BodyHash
`c230c71d4fba914975b5acb4bb26846fbc57a3fa3356454c62d49796bf7851fb`.
A whitespace-only proposal reuses the committed implementation and
preserves the FUNCTIONS bytes. Renaming the loop binding conflicts
with the immutable named row. Changing the reservation count,
attempting an unchecked fallible reservation or replacing the
contract is refused without a workspace or table change. Both cold
catalogs initially refuse a restore with dependencies missing.

The contract `appends_clones_in_order(output, source)` constrains a
successful return. The
[sequence check](../src/server/sequence_proof.rs) proves prefix
preservation and ordered clones after successful reservation. Its loop
takes zero steps for empty input. The append's proof carries no
registered allocator failure effect. The renderer comparison separately
checks the registered `builtin.trap` in the clone provider. That
registration covers the explicit trap edge and is specific to that
edge.

At this checkpoint the reservation-failure outcome was still open.
The subsequent [caller capacity policy](#caller-provided-output-capacity)
requires verified capacity or explicit recoverable failure. Bounded
byte counts establish arithmetic bounds. The ordinary renderer still
needs whole-body verification and admission of its durable named text.

### Reproduce the ordinary replay

Build the conformance daemon from the checkout and run the reviewed
[Linux I/O regeneration](../../tools/bootstrap/regenerate_linux_io.py).
Use its output directory and the absolute path to the pinned Linux GNU
Rust 1.85.1 compiler. The replay prints the exact build inputs, proof
checks and child observations as JSON.

```sh
python3 -B tools/bootstrap/regenerate_linux_io.py "$daemon" "$linux_io"
python3 -B draft/build/server/tests/renderer_append_publication_e2e.py \
  "$daemon" "$linux_io" "$rustc" > ordinary-append.json
```

## Caller-provided output capacity

The selected policy allows a renderer to rely on preallocated output
when the ordinary caller proves writable reserved capacity before
entry. Where no sufficient capacity can be proved and growth is
required, a denied reservation returns an explicit error to the caller
and leaves no partial generated product available for publication.
The current Linux path has no caller-provided capacity. Its
signature is `(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec`.
Each of the three source call sites passes those three operands. The
working output is a new vector initialized by cloning a nonempty header.
The selected clone uses `allocation::values(slice::len(input))`, which
lowers to a fresh Rust `Vec::with_capacity` for that length. The exact
U8 append calls reserve the source length and push each cloned byte.
The registered trap is the clone's explicit failed-push edge. The
creation of the vector and a growing append are separate allocation
edges. The existing 49-to-98-byte growth receipt supplies a concrete
counterexample to allocation-free execution of the exact guarded path.

```mermaid
flowchart LR
  A["Frame, helper flag, arity"] --> B["Renderer creates its output"]
  B --> C["Renderer appends to its own vector"]
  C --> D["Caller receives an owned vector"]
  D --> E["Paired path appends the second output"]
  D --> F["Single path writes the output slice"]
  E --> G["Paired path writes the combined slice"]
```

The [ordinary guarded-source diagnostic](../src/server/startup_frame/renderer_source.rs)
replays the typed safety sites and exact clone and append providers
before deriving the following upper bounds for the guarded body. The
initial clone contributes at most 51 bytes. The checker charges all 96
append sites, conservatively summing even alternatives and multiplying
nested sites by their checked loop bounds. The append subtotal is
164,880 bytes. Prefix-preserving appends are nondecreasing in length,
so 164,931 bounds every successful prefix of a single rendered output.
Six early returns yield empty vectors. For a paired output, count the
first result's existing length and the entire second result, giving at
most `164931 + 164931 = 329862` bytes. Both sums fit Linux x86-64
`USize` and Rust's `isize::MAX` byte vector ceiling. The exact frame
sends the initialized output slice through `write_all`. It adds no NUL
terminator.

For a future writable destination with existing initialized length
`L` and reserved capacity `C`, the sufficient entry condition is
`L <= C <= isize::MAX` and `B <= C - L`, where `B` bounds the
additional bytes for the selected path. Subtraction after checking
`L <= C` avoids overflow. After using `k` bytes, maintaining
`k <= B` and `len = L + k` leaves room for the remaining `B - k`
bytes. A paired append into the first output uses its actual length as
`L` and needs room for the second result's length. This arithmetic
requires exclusive, writable storage on entry and all writes to use
that storage. It supplies neither a reservation nor evidence about a
reservation failure upstream.

The ordinary frame diagnostic reports the missing writable argument
and the unproved spare capacity of the helper's returned vector. A
capacity precondition on the current signature cannot establish either
fact. To use the capacity bound, the next renderer path needs a named
source and typed body that consume or borrow the checked output owner,
account for the header and every subsequent append in that owner, and
return the complete output only after successful rendering. The
ordinary frame and launcher still need to forward the explicit error
through their output and resource-cleanup paths. The renderer,
`run_frame`, and launcher publication gates remain closed.

### Ordinary fallible reservation and bounded append

An independently published Linux component uses the existing
`allocation::try_values` intrinsic. The closed named body returns the
new empty allocation on success and forwards the caller's error value
on denial. Its checking and lowering revalidate the exact source,
typed body, Linux binding and unshadowed intrinsic. The hosted
implementation calls Rust `try_reserve_exact` before any data is
written. Oversize requests return the same explicit error without an
allocator call. The component keeps this pre-entry allocation outcome
separate from the renderer's old growth behavior.

The MCP test authors, verifies, commits and cold-restores package
`1a82f14fbac3386c287e6b76917e5c4da9cdf1b03b699794ed84d2d19a9e87d4`
with reservation implementation
`d76e3e42bcb0518d5fa97510f27077ffafefca48a4af637a819123b3b6019f46`.
The controls replace the fallible operation, error value, capacity
operand or failure branch. Each refusal preserves the workspace and
tables. The fixture reuses the verified bounded append and owned
conversion. Its O0 and O3 callers on File and SQLite observe allocation
denial returning the supplied error with no output owner. On a returning
reservation, two appends fill the 329,862-byte output without any
allocation requests after reservation. A further append returns false
and preserves the complete initialized bytes. All four builds consume
generated Rust with SHA-256
`fb827580f5f1f5d8d453c568c0f372d453acba238ab1d0585f1fa7fafe0ee6ff`.
These are component cases at the ordinary native export and supply
no execution result for the selected renderer.

```sh
python3 -B draft/build/server/tests/bootstrap_fallible_output_e2e.py "$daemon"
```

### Named renderer with a caller-owned allocation

The reserved renderer takes ownership of an initialized allocation. Its
first check requires `capacity - len >= 164931`. The header and each
of the 96 subsequent write sites call the exact bounded byte append
provider. A capacity error returns an error value without returning the
owner. The old empty-output exits likewise return a frame error and
dispose of the private owner. The successful exit returns the owner
with its earlier initialized bytes and the rendered suffix.

The named source projects to a distinct typed body. Its checked
translation to the guarded reference preserves the byte operands, the
loop induction and the order of branches and writes. The source gate
replays the earlier bound and the selected append provider's
implementation and refinement proofs. On each successful path, the
sum of append extents visited so far plus the maximum remaining extent
is at most 164,931 bytes. Subtracting the current initialized length
from the allocation limit includes the caller's existing prefix and
avoids an overflowing length addition. The earlier proof that the
bounded append checks the available extent before writing applies at
each of the 97 typed call sites.

The frame source preflight checks one fallible reservation after the
single validator guard or after both paired validator guards.
Starting with an empty owner reserved for 329,862 bytes, the first
renderer can use at most 164,931 bytes. The second therefore still has
at least 164,931 bytes available on entry. Both renders move the same
owner in order. The source forwards a render error before conversion
or stdout and uses the existing resource-failure status on reservation
denial. Conversion takes place only after the last success. The
initialized output slice has no terminator. These source and capacity
checks leave actual caller bindings, native emission and the
end-to-end allocation-denial behavior open.

The source-only replay originally refused storage pending checked
emitted Rust for the owned entry, each bounded append, the two error
outcomes and the final move. Cold File and SQLite agreed on candidate implementation
`1b4ef29e82a580d1f096778decf430a9c8011187ef8543dcf5e7883bbd6e320a`,
BodyHash `4295f0bf14bbebb64ee9fef329dbab1a2842bf999cac707d015ed9af985e7f98`
and proof query
`de04287c7c795f6c13bb22cb314616e576c9310f8dcb68425a84e363864336fd`.
The append binding selects
`c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a`.
Eleven ordinary MCP proposals per catalog refuse atomically,
including controls for a smaller reservation, changed owner or
provider, ignored error, early partial success, changed bytes and
incorrect paired capacity or error forwarding. That replay ended
before ordinary emission.

### Ordinary linked Rust and named records

The Linux x86-64 path now generates a candidate in the ordinary
selected package. Before accepting it, the linked-output checker
compares the actual Rust function with the checked typed body. It
consumes the statements in order and checks the owned entry, borrowed
append arguments, byte operands, temporary assignments, two loops,
97 append guards and 105 return sites. It verifies the actual
selected append item and the allocation representation, capacity,
length, and write operations in the same Rust unit. The logical
allocation limit stays between initialized length and reserved
capacity. The renderer consumes its owner on error and returns it on
success. The checked renderer call graph contains the bounded append
and no growth provider.

The named record is reopened through the function record codec and
checked against the typed body. Apply checks the linked output before
replacing the workspace. Verify, commit, import and build replay the
selected output check. The build compares the SHA-256 of its Rust
input with the checked digest before compilation. Source identifiers
are preserved in the named record and the normalized projection
supplies identity hashes.

The renderer-only ordinary authoring check committed VersionHash
`1e04b213a20392a008ab25df9836d8f083e1bf60fba851fcfb14156b1981fc02`
with implementation
`1b4ef29e82a580d1f096778decf430a9c8011187ef8543dcf5e7883bbd6e320a`
and stdlib
`036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28`.
Independent File and SQLite restores recompute the original BodyHash
`4295f0bf14bbebb64ee9fef329dbab1a2842bf999cac707d015ed9af985e7f98`
from the restored named record. Both O0 and O3 builds in each catalog
consume renderer-only Rust with SHA-256
`95d5f8807f2f626435826e91cf3dd9318f1af400f2ba8e61586d90930bd1a7ae`.
Mutation checks on the captured compiler input reject changed owner
transfer, append symbol, loop guard, success and error returns,
missing append, provider checks after writes, and two violations of
the allocation invariant.

The combined replay keeps the published validator, adds the exact
fallible reservation and consuming byte conversion exports, and
commits VersionHash
`eb998e163b80b6225d7105c4356bbf00a9a40bef35bab3dacbe16b5af973187e`.
Its MCP verification receipt records 97 writes, two loops and 105
return sites in Rust with SHA-256
`8e1071c2a0764a9de04db272dbfe3ee5da93ab876afccf0b7cac417a67d22777`.
The MCP authoring controls omit `stdlib.append_bytes` or change its
retained contract. Each refusal preserves the workspace revision and
raw tables. The changed contract refuses on the exact append
interface pin.

The ordinary exports exercise 644 independently expected byte cases
at each optimization level. The caller test also moves one reserved
owner through two renders, checks both output segments and observes
zero allocator calls during rendering and conversion. A deterministic
denial of the 329,862-byte reservation returns the explicit status
to the test caller before either render and yields no output owner.
An undersized owner returns a capacity error. A malformed second
frame returns an error and consumes the owner holding the first
frame's output. Cold File and SQLite pass these checks at O0 and O3
with the same compiler input and named record.

The ordinary frame proposal reaches the linked validator and reserved
renderer bindings in both cold catalogs. Ordinary authoring still
refuses `run_frame` at verification of resource transfer and cleanup.
The ordered reservation and render error forwarding are checked at
source level. They still require whole-caller verification and
lowering with the File ownership and output operations. The launcher
proposal refuses the missing exact Linux `run_frame` binding. The
native observations above are from the published renderer and its
test caller.

### Reserved frame File ownership preflight

The reserved proposal uses its own terminal partition. The preflight
reopens the exact Linux validator and renderer from the same compiler
publication and requires the same checked Rust unit and stdlib pin.
The four I/O calls replay the selected acquisition, read, write-all
and cleanup evidence for one `File` declaration.

The File model checks that positive progress reaching capacity exits
after the receiver loan ends. Interruption ends the loan and preserves
the owner on the retry edge. EOF ends the loan before dispatch.
Read failure forwards status 2 and reaches the input cleanup sink.
The writer retains its transferred extent on interruption and can
report a cause with a transferred prefix on error. The source forwards status 2 on that
normal error return. Both normal write exits end the output loan and
attempt output cleanup before input cleanup.
Cleanup of a duplicate during a failed acquisition belongs to that
acquisition's receipt. The frame owns a File only after acquisition
returns an owner.

The reserved continuation checks one reservation per dispatch arm and
tracks the same allocation through the ordered render calls.
Reservation denial in either arm forwards status 2. A renderer error
forwards its status and consumes the allocation. Each of those paths
reaches the input cleanup sink after EOF, with no stdout acquisition,
write or conversion. Only successful renderer calls reach conversion
and the nonempty check. These are conditional source-level ownership
checks. The selected release operation consumes the descriptor in a
single attempt, and the proof leaves kernel close success and the
termination of interrupted I/O unproved.

Cold File and SQLite restore the combined compiler publication
`eb998e163b80b6225d7105c4356bbf00a9a40bef35bab3dacbe16b5af973187e`
and agree on the complete 21-path MCP ownership receipt
`fa790783dfeb26286da33d25780af202196cf81bd577480baa8fa5a0429fdf38`.
The receipt pins the checked frame source
`61e9aba70463b220fdfcd5caac5e066fa3fa3a48d2e9d1e39910f7d3dc4cba48`,
File cleanup
`d38325f79efe330b761c7b671a5abc4a77d6808db0c79a98d808f6b10524a276`,
and reserved dispatch query
`d20a6e56490cf83e93fefd469d16670be8608a13e41c5f322b4d6668e8131006`.
The atomic authoring request proposes the function and its Linux
binding together. Controls for early stdout acquisition, a dropped
interruption retry, lost write or renderer errors, and an undersized
paired reservation refuse without changing the workspace or tables.

This preflight ended before ordinary typed authoring. It established
the source obligations for the File sinks, early returns and ordered
output operation. The ordinary gate below applies these to the selected
translation unit and Linux binding.

### Ordinary typed frame and checked Rust

The ordinary frame record reconstructs the exact named Linux
`() -> U8` body. Its typed projection pins the four I/O interfaces and
implementations, the stdlib publication inputs, and the local
validator and renderer implementations. The dependency walk reaches
those references directly from the canonical body. The staged record
round-trips through the ordinary named function codec before emission.

The linked Rust check reverses only the six selected call veneers,
the three collection operations, the Rust integer type spellings, and
the checked result wrappers. It then compares the complete body with
the named source, including statement order, the two File locals, the
exclusive loans, the explicit early returns and the reservation
branch before stdout. It also checks the File destructor in the
emitted record-owner module and replays the ownership and window
queries against the actual selected providers. The compiler input
hash binds this receipt to the bytes used by the package build.

MCP applies the definition and Linux binding in one change set, then
verifies and commits compiler publication
`910c0d54de332f76d0a0682f11f4fe8ca14cbf0e5020b148b30bc3ec9e05f49c`.
The `run_frame` implementation hash is
`4ab921faa91f8dabbe591f36588318301fdde165505218b2084b84de51354bec`.
The semantic body hash is
`07a9b17448c552eed22831fb4e24e6ffaa02963f2fa3a3078e00cf4a2ccb43e5`,
and the separate named-record digest is
`4e57b3e4640df3befdcf60682ace9530b1aa1c2af7473026ee5935f54df2100d`.
The checked Rust receipt is
`297590cf32db9ba309ee72c4c07bf1e7af58fc88fe10695b64082bae8ab2dae3`
for compiler input SHA-256
`013af3c00075b1d9f57b4351d795bc318a4d1d5c6e82899986d9327b4dceb5c4`.

Clean File and SQLite restores preserve the entire named row and
recompute the body and implementation hashes. At O0 and O3, the normal
package build consumes the checked Rust and exports `run_frame`. A test
process calls the export directly. It matches 91 single-frame and 178
paired-frame output bytes from the independent renderer reference. A
deterministic allocator denial at either reservation size returns
status 2 with empty stdout. The allocator observes the denial even
with a read-only stdout descriptor, which tests that the denial
precedes stdout acquisition. Empty input and a full receive buffer
return status 1. A directory on stdin and `/dev/full` on stdout
independently test read and write errors returning status 2. Each
test process compares its open descriptors around the frame call.
This check observes descriptor retention and the proof checks lexical
cleanup attempts. Interrupted read retries are covered by the proof
and mutation controls. The native tests do not inject kernel `EINTR`.

Six mutations of the actual compiler input are rejected. They change
the exclusive input loan, the stdout receiver, a renderer error status,
the reservation-denial status, the interruption exit or the File
destructor. Both cold catalogs refuse the stock Linux `main` proposal
with `compiler launcher requires verified command continuation and run_frame`
after resolving the qualified `run_frame` edge. Its next unchecked part
starts after the shared `bytes` slice at the `no_callee`/`output`
continuation. The stock launcher does not build or execute in this replay.

The ordinary frame replay starts with the combined first-block catalog,
the reserved renderer Git archive and its `renderer.json` receipt.

```sh
python3 -B draft/build/server/tests/bootstrap_ordinary_run_frame_e2e.py \
  "$daemon" "$first_block" "$renderer_archive" "$renderer_receipt" \
  --capture-dir "$frame_capture"

LLMLANG_ORDINARY_FRAME_CAPTURE="$frame_capture" \
  cargo test --locked --features unified-conformance \
  --manifest-path draft/build/server/Cargo.toml --lib \
  ordinary_frame_rejects_mutated_compiler_input -- --ignored
```

For the reserved renderer's cold package checks, use the combined
first-block catalog and the guarded named body from the renderer test.
The fixture can import a prior exact validator publication with
`--validator-archive`.

```sh
python3 -B draft/build/server/tests/bootstrap_reserved_renderer_e2e.py \
  "$daemon" "$first_block" "$guarded_source" --capture-dir "$capture"

LLMLANG_RESERVED_RENDERER_CAPTURE="$capture" \
  cargo test --locked --features unified-conformance \
  --manifest-path draft/build/server/Cargo.toml --lib \
  reserved_renderer_rejects_mutated_compiler_input -- --ignored
```

To regenerate the guarded named source, use the absolute path to a
server test binary built with `unified-conformance` and the combined
Linux first-block catalog. The historical launcher replay consumes
the same source and builds the separately published validator at O0
and O3.

```sh
LLMLANG_ACTIVE_RENDERER_PACKAGES="$first_block/packages" \
LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$guarded_source" \
  "$server_test" --ignored --exact \
    startup_frame::renderer_identity::active_frame_renderer_vector_links_use_verified_current_publications
python3 -B draft/build/server/tests/bootstrap_current_launcher_receive_e2e.py \
  "$daemon" "$first_block" --guarded-renderer-source "$guarded_source"
```

### Stock launcher command continuation

The ordinary MCP proposal requests the exact selected Linux
`217293a4…` source, its `main` binding, and the process entry point.
The command checker extends the shared EOF prefix through the whole
ordered source shape. It checks the argument count at every fixed
operand, the rank of the link loop, and the length of the link bytes
after each successful append. The 64-byte guard precedes the append.
Modes 4 through 11 allow respectively 256, 256, 512, 128, 64, 128, 128
and 128 completed link bytes. Those bounds say how much storage is
required and leave writable capacity and allocation recovery to a
separate proof.

The stock-source query is
`966f4d24db6212400ecf772c420749b70f887e508e40f214d2ac5d27b52f9c3d`.
The cold negative authoring result attaches the exact published ordinary
`run_frame` binding and its replayed linked Rust receipt
`297590cf32db9ba309ee72c4c07bf1e7af58fc88fe10695b64082bae8ab2dae3`, plus the
selected stdlib File, cleanup and write providers. Unknown arguments exit
before command input acquisition, and mode zero returns through `run_frame`.
After a successful stdin acquisition, read errors, full input, bad
link widths, empty output and failed stdout acquisition leave just
the input owner. The write exit releases stdout before stdin. These
are checks on the exact named source with the pinned provider premises.
The launcher has no emitted Rust item or linked destructor receipt.

The source initializes an empty vector and calls
`stdlib.extend_from_slice` at `/body/statements/9/initializer/then/3/body/2`.
The ordinary selected append is `9293088e…`. Its ordered sequence
proof does not supply spare capacity or a recoverable allocation
result. The earlier denied-growth observation for the same provider
remains scoped to that separate child process. The command dispatch
also names six implementation identities absent from the cold
compiler publication. The extended branch's first literal is
`6f7374de…` and the mode-one branch names `64e3911b…` directly.
The available standalone projector witnesses have their own exact
scopes and bindings. Rebinding the stock callers requires evidence
for the selected replacement rows and their ordered call contracts.

Both File and SQLite produce the same command receipt. Controls reject
the stale binding edit and archived direct call, changes to argument
counts, loop offset and ranking, the ordered projector selector, early
input release, a shared stdout loan, and a changed write-error status.
The refusal preserves the workspace revision and raw records. It
blocks `main` verification, named-record commit, generated launcher
Rust and actual stock process runs at O0 and O3. The earlier native
frame export results still cover that published callee. Reproduce
the stock authoring check with its two independent clean restores.

```sh
python3 -B draft/build/server/tests/bootstrap_stock_launcher_e2e.py \
  "$daemon" "$first_block" "$frame_capture"
```

### Bounded launcher and projector recovery

The ordinary stock proposal keeps the guarded argument order and the
receive and File scopes. The extended command path owns a
zero-initialized 512-byte array. An argument contributes only after the
64-byte width check. If `j` is the next argument, the number of
completed bytes is `(j - 4) * 64`. On a live outer iteration this is at most
448, and the inner offset is at most 63. The checked sum bounds the last
write by 511. After all 64 writes, the source advances the completed
length. Projectors borrow only that prefix. Link construction makes no
heap reservation. A bad pin returns status 1 before a projection or
stdout acquisition, with stdin still owned by the command scope.

Four retained ordinary definitions rederive from their archived source
subjects by substituting the exact current direct edges. Their typed
signatures and empty provided contracts remain the same.

| Archived subject | Current qualified name | Current implementation |
| --- | --- | --- |
| `6f7374de…` | `bootstrap_rust_compiller.command_dispatch` | `751d5c2e…` |
| `557e374a…` | `bootstrap_rust_compiller.guard_dispatch` | `af212f56…` |
| `3f6971a5…` | `bootstrap_rust_compiller.row_projector` | `0f6fef16…` |
| `747fc026…` | `bootstrap_rust_compiller.rewrite_prefix` | `53603c8b…` |
| `64e3911b…` | `bootstrap_rust_compiller.project_call` | `463cd47a…` |

The ordinary call projector uses the published field reader and binary
recognizer and the regenerated `call_operands` implementation
`4c54dcb6…`. MCP applies, verifies and commits those two definitions
under compiler publication
`93a1fdc91f3957deaa49b8d19cc79f63b154a0bbfc8bb268ce379b8173d5ac42`.
The bounded launcher selects the exact current bindings. The historical
implementation keys identify the source subjects and never select a
callee on this path.

The sixth subject is `71620684…`. Its proposed `project_helper` uses
the ordinary validator, reserved renderer and bounded byte append. It
guards the length calculation before reserving space for the rewritten
prefix and returns either the completed owner or a status. The caller
would consume the owner on success and widen the U8 status to I32 before stdout
on failure. MCP refuses the owned-result definition with `unsupported
structural Result payload`. The helper still needs a checked typed body,
named-record replay and emitted Rust correspondence. The actual stock
`main` is gated on that provider and whole-launcher admission.

```sh
python3 -B draft/build/server/tests/bootstrap_stock_launcher_closure_e2e.py \
  "$daemon" "$first_block" "$frame_capture"
```

## Reproduce the detached provider observation

Use the `cdaa867f…` selected first-block package capture and an existing
build of the server test binary for the
[guarded renderer identity fixture](../src/server/startup_frame/renderer_identity.rs).
Set absolute paths for the checkout, package capture, test binary, Z3 and
the Rust 1.85.1 x86-64 GNU Linux executable. The script checks the exact
Rust executable digest. The capture step forwards every compiler
invocation to that executable with its original arguments and records
only the detached renderer Rust source and compiler arguments.

```sh
test_dir="$checkout/draft/build/server/tests"
probe="$test_dir/renderer_append_reservation_e2e.py"
capture="$(mktemp -d)"
(
  cd "$test_dir/.."
  LLMLANG_ACTIVE_RENDERER_PACKAGES="$packages" \
  Z3="$z3" \
  RUSTC="$probe" \
  LLMLANG_RENDERER_APPEND_CAPTURE="$capture" \
  LLMLANG_RENDERER_APPEND_RUSTC="$rustc" \
  "$server_test" --ignored --exact \
    startup_frame::renderer_identity::active_frame_renderer_vector_links_use_verified_current_publications \
    --nocapture
) > "$capture/receipt.log"
python3 -B "$probe" --rustc "$rustc" --receipt-log "$capture/receipt.log" \
  --capture-dir "$capture" --work-dir "$capture/probe" > "$capture/observed.json"
```

The observation also accepts the previously captured ordinary Rlib input
and argv records named `ordinary-o0.rs`, `ordinary-o3.rs`, and
`ordinary-o{0,3}-rustc.json` with the same exact joint receipt. If the
capture contains the renderer corpus executable, the script authenticates
the full Rust input before removing its private entry point. It then
authenticates the remaining source against the separate ordinary
assembly digest. The generated `observed.json` records exact input and
artifact digests, compiler commands, exit statuses, and complete output.

## Denied reservation inside the complete guarded renderer

The [whole-renderer runner](../build/server/tests/renderer_whole_reservation_e2e.py)
uses the same exact `cdaa867f…` and `03601845…` capture and joint query
`0857dcb3c54e1e7c821e351d8c139ff2127dfe4942f84c61da2f0754646b970a`.
It authenticates both ordinary Rust inputs, compiler settings and the
assembled prefix. The [private observer](../build/server/tests/fixtures/renderer_whole_reservation_driver.rs)
replaces the corpus entry point and adds a synthetic global allocator.
The assembled renderer, clone, append and trap bytes stay identical.

The complete one-record frame `4c5357026300000000` takes the ordinary
two-argument header and the constant expression branch. The observer
captures the 49-byte alignment-one allocation inside the renderer and
matches exactly one 49-to-98-byte growth of that pointer. In a
[separate calibration executable](../build/server/tests/fixtures/renderer_whole_reservation_calibration.rs),
one marker before the unique `b"    let "` append checks the pointer,
49-byte length and capacity, and ordered eight-byte source. The traced
site immediately precedes the allocator event at O0 and O3. Only the
calibration executable has that additional call in the renderer.

```mermaid
flowchart LR
  H["Full 49-byte header clone"] --> A["Append eight bytes to the same vector"]
  A --> G["Request 98 bytes for the captured pointer"]
  G --> S["Delegated growth: compare the complete result"]
  G --> D["One denied growth: observe child exit"]
```

| Complete renderer probe | Observed at O0 and O3 |
| --- | --- |
| Matching reservation delegated | Returns all 107 independently expected output bytes |
| Armed allocator, truncated frame | Returns an empty vector before capturing a header |
| Armed allocator, alternate helper header | Returns all 103 independently expected output bytes with zero matching growth requests |
| Matching reservation denied once | Ends with SIGABRT and the 98-byte allocator diagnostic after the refusal marker |

The eight primary child executions and four site calibrations are recorded
in the [compact evidence](implementation-073-075-renderer-whole-reservation.json).
Both original corpus executables also replay all 66,180 cases and 805,504
expected bytes per optimization. The runner retains the source and
artifact digests, target, compiler, actual stderr/stdout and exit statuses.
The synthetic allocator returns null only for the watched request and
uses no host memory pressure. The denial observation covers this selected
input and Rust runtime. Post-failure buffer contents, general allocator
behavior and the language policy for reservation failure remain open.
The categorical table displays all observations.

To reproduce, reuse the compiler wrapper capture above. The
`--capture-dir` must carry the original detached executable inputs
`ordinary-o{0,3}.rs` and their wrapper-recorded Rust invocations. The
runner uses retained `renderer0` and `renderer3` binaries when available
or rebuilds them from the authenticated source.

```sh
python3 -B "$test_dir/bootstrap_guarded_renderer_cases.py" --encoded-corpus \
  > "$capture/corpus.bin"
python3 -B "$test_dir/renderer_whole_reservation_e2e.py" \
  --rustc "$rustc" --receipt-log "$capture/receipt.log" \
  --capture-dir "$capture" --corpus "$capture/corpus.bin" \
  --work-dir "$capture/whole-renderer" > "$capture/whole-observed.json"
```

## Bounded detached frame composition

The [optional frame runner](../build/server/tests/bootstrap_detached_frame_composition_e2e.py)
checks whether the selected Linux I/O, validator and renderer work
together on bounded frames. It reconstructs the prepared `run_frame` and
checks its wrapper bytes against the retained projected-host source.
The existing test callbacks call the two captured native comparison
items. The four real I/O operations use the restored
`bootstrap_scalar_stdio` publication `f70491ea…` against combined stdlib
`03601845…`. The validator uses the same four portable provider
implementations as the leaf inventory. The renderer capture restores
that exact 26-row owner `2abdc811…` and replays the verified vector
provider requirements.

```mermaid
flowchart LR
  I["Frame bytes on real stdin"] --> F["Unchanged prepared frame wrapper"]
  F --> V["Detached native validator callback"]
  V --> R["Detached native renderer callback"]
  F --> O["Real stdout through selected stdio"]
  R --> F
  O --> C["Assert whole output, function result and callback order"]
  E["Independent renderer byte oracle"] --> C
```

The comparison checks real pipe bytes and preserves the prepared host's
paired append. The callback result assertions belong to the test harness.
The process exit verifies those assertions and makes no assignment of
a language-level exit to outer errors. The successful paths assume
successful allocation, while the separate denial probes above observe
specific allocator requests.

| Frame | Function result | Callback order | Output bytes |
| --- | --- | --- | ---: |
| Scalar arithmetic | `Ok(0)` | Validate, render | 175 |
| Guard closes | `Ok(0)` | Validate, render | 232 |
| Borrowed byte read | `Ok(0)` | Validate, render | 273 |
| Paired helper and caller | `Ok(0)` | Validate both, render both | 219 |
| Paired frame with invalid caller | `Ok(1)` | Validate both | 0 |
| Truncated frame | `Ok(1)` | Validate | 0 |
| Short paired window | `Ok(1)` | None | 0 |
| Full receive buffer | `Ok(1)` | None | 0 |

File-backed replay at O0 and O3 produced identical case observations.
The test roots failed when asked to accept a wrong frame result or
callback trace. The runner also rejected a stale I/O import and a
same-signature swap of the two acquisitions. The [compact observations](implementation-073-075-detached-frame-composition.json)
record each input, output length and digest, harness exit, provider
identities and the exact captured and linked sources. The table reports
categorical functional observations. Whole-body proof, ordinary frame
publication, allocator policy and process exit policy remain open.

### Reproduce the detached composition

Use Rust 1.85.1 and the Linux x86-64 unified-conformance daemon. Use the
retained combined Linux I/O and vector receipt, four-export stdio
receipt, [projected-host capture](../build/server/tests/bootstrap_projected_host_stdio_e2e.py)
and [26-row owner capture](../build/server/tests/bootstrap_first_block_validator_leaves_e2e.py)
as `linux_io`, `stdio`, `prepared_host`, and `validator_leaves`. Set
`checkout`, `server_test`, `daemon`, `rustc`, `z3` and those four
receipt directories to absolute paths. Reuse the existing server
library test executable to record only the matching native Rust inputs.

```sh
cd "$checkout"
probe="$checkout/draft/build/server/tests/bootstrap_detached_frame_composition_e2e.py"
capture="$(mktemp -d)"
Z3="$z3" RUSTC="$probe" LLMLANG_DETACHED_FRAME_RUSTC="$rustc" \
  LLMLANG_DETACHED_FRAME_CAPTURE="$capture" \
  "$server_test" --exact --nocapture \
  callable_source::tests::shipped_validator_projects_through_its_exact_active_layout_borrow \
  > "$capture/validator.log"
Z3="$z3" RUSTC="$probe" LLMLANG_DETACHED_FRAME_RUSTC="$rustc" \
  LLMLANG_DETACHED_FRAME_CAPTURE="$capture" \
  LLMLANG_ACTIVE_RENDERER_PACKAGES="$validator_leaves/packages" \
  "$server_test" --ignored --exact --nocapture \
  startup_frame::renderer_identity::active_frame_renderer_vector_links_use_verified_current_publications \
  > "$capture/renderer.log"
Z3="$z3" python3 -B "$probe" --daemon "$daemon" --rustc "$rustc" \
  --server-test "$server_test" --linux-io "$linux_io" --stdio "$stdio" \
  --prepared-host "$prepared_host" --validator-leaves "$validator_leaves" \
  --capture "$capture" > "$capture/observed.json"
```

The replay requires the two exact comparison query identities and
source digests. The capture command forwards each compiler invocation
without changing its arguments. The replay checks the captured compiler
target and flags, then uses the retained sources for the two detached
translation units at O0 and O3. It opens a fresh File catalog for stdio
and checks the exact generated source and recorded build inputs before
linking.

The retained build logs identify the daemon and server test builds, but
carry no verified checkout revision or working-tree manifest. The
observation records their exact executable digests with unknown source
revisions, separately from the exact captured Rust inputs and query
identities.


## Caller-owned helper and ordinary Linux launcher

The mode-three helper borrows the caller's `Allocation<U8>` exclusively
and returns a scalar `U8` status. Its ordinary Linux implementation is
`dc5adbe5747c0d127b2331a7c8b556b6f3615fba38b58743a9f1932070277d88`.
The named source retains the shared frame, implementation and contract
parameters. Its identity derives from the canonical projection.

For an accepted frame, the helper checks the pinned validator, reserves
164,931 bytes of scratch storage through `try_values`, and transfers that
owner to the pinned scalar renderer. Allocation denial returns status 2
before the output borrow is used for writes. The owner returned by the
renderer becomes the initialized source bytes. The helper checks the
original `pub fn scalar` prefix and uses the bounded append provider for
`fn pinned_`, the implementation bytes, the separator, the contract bytes
and the original suffix in order. The checked logical capacity includes
the caller's existing length. Subtraction follows each length comparison,
so a refusal before the first write preserves the initialized prefix. The
checked append and runtime preserve that bound through all five writes.

Ordinary MCP apply, verify and commit produced compiler publication
`8799cea4d0ccf88d1bb1ef01f0f076d50511d3cb8b975f50e39d4aa12350b0f8`.
The helper's checked linked Rust receipt was
`af2864c74096d379758a659fefee455f84d0df51cd578df3344d5c25919f970b`.
It binds the borrowed ABI, actual validator and renderer items, the bounded
append item and the whole Rust input. This scoped admission keeps the
generic structural Result gate intact.

Clean File and SQLite catalogs both restored the helper publication and
recomputed its implementation and body identities. The ordinary export
matched independent Rust-source bytes at O0 and O3. An attempt to append
the same projection again to a full destination returned status 2 and
preserved its existing bytes. Malformed input returned status 1. A
Linux allocator observer denied exactly the scratch reservation, observed
the injected denial and confirmed a returning status 2 with an empty
destination. These cases cover the ordinary helper export.

The checked stock launcher is
`b16dd743f5ec31f5b4f9ad5de44304da24e17c2f4b0b6b8a8de86d58bcdc7a46`.
Its mode-three caller validates the projected frame before reserving
`164942 + implementation.len() + contract.len()` bytes. The constant
covers the entire maximum renderer output plus the replacement and
separator. Both dynamic additions are guarded against the signed
allocation limit before evaluation. The launcher forwards a nonzero
helper status before stdout acquisition and consumes the owner only on
zero. The source retains the original guard order, the 512-byte link
array and its completed-prefix loan, the pinned frame and projector
bindings, and the lexical File lifetime through the final write.

MCP verification checks the Rust emitted into the ordinary build
translation unit. The check reverses the exact call and intrinsic
spellings to the named source and independently checks the hosted
argument and exit wrapper. The launcher uses the prefix projector's
existing direct-return ABI and the other providers' checked ABIs.
The whole-unit digest is checked again before invoking Rust. The
verified launcher receipt is
`79548d3184d1b7a06167875c664245a5789fb5e5ec49c8855cb48d19a9a65b33`.

The compiler publication with stock main is
`7ba1fd1f0be18106aa61b89c90880e818ee616fc4cd15082137dde7f9f5364c5`.
The launcher BodyHash is
`38b0b77c84a3b7ae66417b1682a9db0c4d4b1825f5002d70509da6a765e9056e`.
The checked Rust input SHA-256 is
`e7ea672ef41440c557497f1cfe1cbeee72fa3f88af5dad4f30a52156d31feab3`.

Ordinary MCP authoring refused the altered helper capacity, erased status
forwarding, shared output loan, unfinished link window and changed
argument guard. An unbind using the archived helper identity reported a
conflict. These refusals preserved the workspace revision and raw tables.

The stock process returned status 2 and emitted zero bytes when the
caller reservation or helper scratch reservation was denied. A read-only
stdout probe still observed both denials. Linux traces observed input
acquisition, the denial marker, one close of the input descriptor and exit
2 without acquiring stdout. The successful process retried an injected
interrupted input read and emitted the same bytes. A directory input
returned status 2 and closed input. An ENOSPC write returned status 2
and closed stdout before input.

Run the [stock process replay](../build/server/tests/bootstrap_stock_launcher_process_e2e.py)
with the cold dependency catalog and the exact previously published
ordinary frame. The previous closure test captures the five projector
bindings and their Git-restorable package. The stock process test then
authors both named definitions through MCP and restores the resulting
publication in separate File and SQLite catalogs. Pass `--trace-io` to
observe descriptor cleanup and a single interrupted read in the actual
process. The reservation observer is a Linux test fixture.

```sh
python3 -B draft/build/server/tests/bootstrap_stock_launcher_closure_e2e.py \
  "$daemon" "$first_block" "$frame_capture" --capture-dir "$projectors"
python3 -B draft/build/server/tests/bootstrap_stock_launcher_process_e2e.py \
  "$daemon" "$first_block" "$projectors" --trace-io --output "$launcher_capture"
```

The File O0, File O3, SQLite O0 and SQLite O3 replays restored both
named records byte for byte, recomputed their identities and built the
same checked Rust input. All four stock executables matched the
independent single-frame, paired-frame, call, guard and helper output
bytes. All four returned the expected statuses with no output for the
tested malformed inputs, short link pin and deterministic reservation
denials. The descriptor, read interruption and write failure traces
passed on all four cold artifacts.

This closes the tested ordinary Linux launcher boundary. U128 still
requires the complete clean Stage 2 self-build, including restoration and
reproduction of the complete active compiler dependency closure. The
remaining regeneration, proof coverage and final audit criteria still
apply to U147.
