# ADR-073/074/075 readiness evidence

This ledger starts from draft head `4f78d84c6ef599fea1531e6e39e043bdbf70ae2d`.
[Required CI 50892928204](https://github.com/aivibeflow/LLMLang/actions/runs/50892928204)
passed on candidate `c16df1201bc18bed97611a0774ecd2d6ccfcff4f` with main
`153976c60f209f761da543f3a8b7e3e3760287f9`. It is an implementation
evidence ledger for [U147](../../plan-adr.md), with independent audit
requirements tracked separately.

## Evidence classes

- **Current candidate path.** The current daemon performs exact authoring,
  verification, commit, import and native build with `unified-conformance`.
  The default daemon still refuses unified authoring at AG-3, as checked
  by [the public readiness test](../build/server/tests/unified_readiness.rs).
  The candidate evidence uses the ordinary endpoints with the conformance
  build. Production enablement remains gated.
- **Archived comparison.** Independent old/new canonical comparisons
  account for the checked-in fixtures. These comparisons cover original
  identities and historical reader behavior.
- **Clean named-text replay.** The source comes from the stored
  name-preserving text in the Git archive. The restore rederives the
  semantic identities and uses the exact dependency and build receipts.
  Experimental AST records require their own accounting.

## Applicable partial rows

| Rows | Evidence and first open criterion |
| --- | --- |
| U005, U008, U009, U011, U012, U014, U018 | The [independent inventory check](../../tools/check_unified_coverage.py) accounts for 694 published rows. It records 671 matched executable bodies, eight missing comparisons, five historical frontend refusals and ten declarations. The eight remaining framing rows first reach aggregate types, call surfaces, byte-view or size forms, or an unresolved provider. Resolve each shared shape under the original call and type pins before adding a match. The five `libm` rows require an independent projection for their exact historical float/assembly bodies. The inventory is distinct from canonical AST coverage for every admitted construct. |
| U023, U026, U027, U030, U031, U150 | [The profile](../adr/implementation-073-075-unified-profile.md) has a Protobuf storage path, and the [hosted Linux bootstrap](implementation-073-075-current-unified-bootstrap.md#complete-hosted-package-generation-and-stage-2) exercises named-text restore for its selected compiler. Measure selected records by actual storage form and keep foreign declarations separate. Remaining experimental AST forms need reversible named text and independently checked round trips. |
| U035, U038, U042–U046, U052, U055, U057 | The [exact compiled closure](implementation-073-075-current-unified-bootstrap.md#complete-hosted-package-generation-and-stage-2) covers the selected Linux callable and File paths. Mandatory open scope includes callback and indirect target resolution, non-scalar proof coverage, additional semantic and lifecycle roots and complete target/ABI selection. Keep Darwin selection and link guards active within the [deferred native scope](../../plan-adr.md#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149). |
| U074–U082, U090, U102, U130, U132–U134 | [Existing independent traces](../../review/2026-12-20-unified-a6bd5162-audit-addendum.md) cover exact transitive build receipts, the callable/record boundary and selected tamper refusals. Recheck production enforcement and proof reuse for each affected target, calling convention, callback/layout/ownership obligation, and stale verification or changed candidate before claiming these rows. |
| U107, U109, U110, U112–U114, U118, U121, U136 | [ADR-079](../adr/079-release-only-package-migration.md) requires two explicitly documented released endpoints. This draft supplies no such pair. Keep current development regeneration, codec vectors, and retained rehearsals in their documented scopes. No legacy migration or CI change follows from this ledger. |
| U122–U127, U129, U149 | Build current packages from exact archived source and approved facts in dependency order. The [reviewed Linux I/O recipe](../../tools/bootstrap/regenerate_linux_io.py) stages only its reviewed projections. The combined base adds the checked compiler's selected stdlib providers. Compare the exact named replay and selected dependencies with the wider [active package and example roster](../packages/README.md). U124 still requires the full applicable syscall package and caller premises. U126 and U129 require the remaining stdlib paths and an applicable complete consumer path. U127 requires the remaining active package and program publications. U149 requires the full spelling and repin closure, including composite descriptors. U125's native Darwin observations are deferred. U148 retains its separate word-width and ABI obligations. |
| U128 | Two independent clean publications and actual Linux Stage 2 replayed all 35 bodies. O0 and O3 reproduced Stage 1's Rust, and Stage 2 used compiler-owned bodies emitted through the ordinary package entry. [Exact evidence](implementation-073-075-current-unified-bootstrap.md#complete-hosted-package-generation-and-stage-2) |
| U135 | [Sampled scaling measurements](../../research/semantic-representation/spg-and-identity/ADR-073-075-LARGE-SPG-SCALE-2026-12-15.md) have separate observer and rechecker results. Workload helper coverage and the required performance scope remain open. |
| U139, U140, U145 | Use Required CI bound to the final candidate and confirm ancestry against live main. CI passing on any intermediate head is evidence for that revision. Keep the current checks intact. |
| U141–U143 | The [independent semantic](../../review/2026-12-15-adr-073-075-semantic-audit.md) and [integrity](../../review/2026-12-15-adr-073-075-security-audit.md) audits are the baseline. The [addendum](../../review/2026-12-20-unified-a6bd5162-audit-addendum.md) predates the hosted compiler. Its cold Stage 2 gap is now covered by U128. Independent traceability and confirmation for the current paths, including the documented process isolation boundary, remain open. |
| U144 | AG-1 still requires the owner decision on static-variable identity. AG-2 and AG-3 still require the applicable semantic and AST coverage. Remaining active package, source storage and proof requirements are listed above. [Acceptance gates](../adr/implementation-073-075-unified-profile.md#10-acceptance-gates) |
| U146, U147 | An implementation report can cite the exact replay, coverage and CI results. Readiness requires the remaining evidence and independent review. Keep the PR Draft. |

### Historical comparison boundary

Run `python3 -B tools/check_unified_coverage.py --bootstrap-gaps` to
cross-check the snapshot against all published function rows.
`--require-complete` exits unsuccessfully while any executable row
still lacks a match. The distinct historical frontend refusals cover
`sqrt_f16`, `from_f32_f16`, `to_f32_f16`,
`round_ties_even_f64` and `round_ties_even_f32`. The last two share a
rounding shape but retain different typed widths and original callees.

The eight open framing records retain their original diagnostics.
`b287925062b7`, `dcba8f545356` and `fec6b6e4fc4d` reach the
byte-view or size-expression boundary. `b8c5dde53265` reaches the
external `stdlib.push_value` requirement, `ac8883388387` reaches a
callee signature outside the callable comparison, `22859e6a9267`
reaches an unsupported annotation, `4ed2e20c2270` reaches an
unsupported expression, and `b137446b62f2` reaches an array type
diagnostic. These are recorded parser or lowering boundaries, with
no new historical equivalence inferred from the current package builds.

## Current Linux dependency and consumer replay

The replay starts with independent File and SQLite base authorings.
It compares the graph and the non-history archive bytes, restores the
exact dependency graph into empty catalogs and authors the shipped
Hello World entry against the actual bootstrap stdlib. The input is
the original named body and all five original process rules. The
staged entry checks the retained File declarations and exact
`stdout` and `write_all` requirement identities. A changed File
borrow is rejected, and verification requires the process cases.

After publication, the replay restores clean Git packages into both
stores and independently checks the consumer's named record, semantic
BodyHash and ImplHash. It replays the full O0/O3 build receipts and the
transitive dependency edges for each selected package. The stale
controls use the actual, earlier reviewed stdlib publication in both
the import-pinned request and the build receipt. Healthy execution
checks the exact greeting, and stdout directed to `/dev/full` checks
the returning error.

```sh
python3 -B tools/bootstrap/regenerate_linux_io.py "$server" "$run/reviewed-io" --include-file-seek
for store in file sqlite; do
  python3 -B draft/build/server/tests/bootstrap_current_unified_regenerate.py \
    base --state-store "$store" "$server" "$run/$store"
done
python3 -B draft/build/server/tests/bootstrap_current_dependency_e2e.py \
  "$server" "$run/file/catalog" "$run/sqlite/catalog" "$run/reviewed-io" \
  "$run/dependencies.json"
```

Use the current locked conformance daemon from the
[bootstrap reproduction](implementation-073-075-current-unified-bootstrap.md#complete-hosted-package-generation-and-stage-2).
The earlier reviewed I/O archive supplies a real superseded pin and
its own separate File seek replay. The combined base uses the same
stdlib identity as U128. The additional consumer remains a separate
publication and leaves the compiler roster unchanged.

Independent authorings and cold File and SQLite replays reproduced
these selected publications and named FUNCTIONS rows at O0 and O3.

| Package | VersionHash | Named rows |
| --- | --- | ---: |
| `builtin` | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` | 4 |
| `syscalls` | `5740ad6ac92ab064dd72a45b9bd62bd767c55bd82beedb8b32e9c6b8eb421afe` | 7 |
| `stdlib` | `036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28` | 23 |
| `bootstrap_rust_compiller` base | `cdaa867f8a40c6f2deb3a5694cc699e6be7b764bcadfe4f89fc6af04816eb306` | 22 |
| `0001-hello-world` | `6b9f2b950f94fc38a9b570094b34597e6576ea654fcddd47f37d586e86a685dc` | 1 |

All 57 rows in this replay used named text. The comparison of
independent archives found only verification-run dump and index
differences, limited to `builtin`, `stdlib` and the example.
The Hello World ImplHash is
`a7e5f5acb699eef43609d42d92071982584b0173d42a6a36af91f93f1f6ec8c6`
and BodyHash is
`2ad5c81953ab4fdd53bcdb1a9754c1d993764ead4d26a26e29e8107172010d58`.
Its checked conditional source query is
`6fcb4d5720b3121867d4751fabe9a19973a032eb807e714b62fada34d856c0a1`.
The five original rule identities and observations pass after
restore. Both stale requests fail with the recorded-build-inputs
diagnostic when given the reviewed stdlib version
`bf5e4bc943b2dd7279a4dd5cb53692ea4c44f3a129e96e04eae39fa7aacb8f23`.

## Adjacent current and archive checks

The Linux network package independently regenerated at VersionHash
`e7342b19f2109daf475b70cfa1df718122e7aa7298e2c9f51875179e3d49e091`.
The native exports matched all 65,536 ports in each cold store and at
each optimization level. Constructor and layout-query refusals ran in
both stores. The same command's archive comparison used its independent
byte oracle and is recorded separately from the current native build.

The named-text identity replay ran in both store modes with both
authoring orders. It preserved the independently recomputed BodyHash
`207d818a0ecf9bfbc8233fa0c5ac978dcf2a04140dc518e47fdd11b35b7664ce`
and ImplHash
`2b5ad4c52b078aa53662d1aa5efbf2b7776eb41c17d5c39de415549a59df4bcf`.
The retained Stage 2 binaries independently re-emitted the exact
630,609-byte Stage 1 package product again at O0 and O3.
The separate [open acquisition replay](../build/server/tests/active_linux_open_acquisition_e2e.py)
passed the O0/O3 cases for descriptor flags, cleanup and path refusal
from File and SQLite. This path uses the checked acquisition helper.
That acquisition build omitted public `stdlib.io.open`. The following
replay adds it to a new selection. The full applicable syscall and
standard library package rosters remain open.

```sh
python3 -B draft/build/server/tests/active_linux_net_boundary_e2e.py \
  "$server" --check-constructor --check-archive --output "$run/linux-net"
python3 -B draft/build/server/tests/active_linux_open_acquisition_e2e.py \
  "$server" "$run/reviewed-io"
for store in file sqlite; do
  python3 -B draft/build/server/tests/unified_stdlib_byte_sequence_e2e.py \
    "$server" --state-store "$store" --named-text-only
done
```

## Public File.open boundary and current stdio consumers

The current Linux `stdlib.io.open` requires both pathname `stat`
after `ENXIO` and descriptor `fstat` before returning the acquired
File. The [archived source and emission review](../../plan-adr.md#archived-linux-file-opening-boundary-018-124-126)
distinguishes those operations and checks cleanup after acquisition.
The independent [stat](implementation-073-075-linux-stat-review.md)
and [fstat](implementation-073-075-linux-fstat-review.md) reviews
describe the narrowly scoped 144-byte exclusive output premise and the
success-only mode read. [ADR-059](../adr/059-linux-syscall-result-domains.md)
requires approval for the exact selected wrapper and catalog digest.

The earlier File and SQLite refusal test keeps its original selection.
It reports `REFUSED_MISSING_ACTIVE_PROVIDER_PREMISE` for 4 and 5
without changing the workspace or catalog. That selection lacks the
two new ordinary wrappers.

The [focused replay](../build/server/tests/active_linux_metadata_e2e.py)
authors nine wrappers and the public export by HTTP MCP apply, verify
and commit. The [metadata packet](implementation-073-075-linux-metadata-review.json)
pins the raw binding, both source projections, effects and copy frame.
Only the two matching ordinary wrappers use catalog
`9509ef568203da09957cbd5e9ca5b19bd6c4f572d9e7be47e0308eca92be36f5`.
The general registry is unchanged. Evidence remains conditional on
native Linux x86-64 and no return interposition. Independent review
and approval of the candidate premises remain open.

Each loan covers one fresh, aligned 18-word array. The native check
replays the wrapper operands and the caller's success-only read of
the four mode bytes at offset 24. The caller retains the owned
C-string conversion, File disposal and original error mapping.
The test checks adjacent canaries on success and failure, rejects
changed callers and stale imports, and observes stable descriptor
counts through 32 rounds of directory and Unix socket refusals.

| Focused File/O0 publication | VersionHash |
| --- | --- |
| syscalls | `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d` |
| stdlib with seek and open | `4f67ee52a86c5c669f179e414d4fac096ccd9e4a3d524f5cfd06ac0db61bcde0` |
| 0001-hello-world | `6b9f2b950f94fc38a9b570094b34597e6576ea654fcddd47f37d586e86a685dc` |
| bootstrap_scalar_stdio | `f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7` |

A fresh File store imported clean Git exports of builtin and all
four rows. O0 build receipts matched and the restored exports passed
the native metadata, open, seek, greeting and four stdio checks.
The combined File/SQLite × O0/O3 matrix and whole catalog remain
for the final candidate. Reproduce the focused run from the repo root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
python3 -B tools/check_linux_metadata.py
python3 -B draft/build/server/tests/active_linux_metadata_e2e.py \
  draft/build/server/target/debug/llmlang-server
```

### Earlier stdio selection

All four shipped `bootstrap_scalar_stdio` functions were authored
from their named source on each independently restored exact
`stdlib` `036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28`.
Both publications selected VersionHash
`f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7`.
The `stdin`, `stdout`, `read` and `write_all` checks preserve
the original portable public contract and the exact provider contract
at each call, including the stronger read-prefix requirement. Cold
File and SQLite builds checked stored named text and semantic
identities, provider pins, rejected stale imports and altered
obligations, and ran each wrapper at O0 and O3. The selected stdlib and
the U128 compiler pins are unchanged.

```sh
python3 -B draft/build/server/tests/active_linux_fixed_output_refusal_e2e.py \
  "$server" --current-catalogs "$run/file/catalog" "$run/sqlite/catalog"
python3 -B draft/build/server/tests/bootstrap_current_stdio_preflight_e2e.py \
  "$server" "$run/reviewed-io" --current-catalogs "$run/file/catalog" \
  "$run/sqlite/catalog" --output "$run/stdio"
```

## Maintained Linux package roster

The [roster replay](../build/server/tests/current_linux_publication_roster.py)
enumerates the maintained package and example directories, all checked-in
function rows, their selected binding names when present, and each
archive comparison classification. Its current evidence records the
selected publication and imports, current named-text and semantic
identities, caller obligation keys, and O0/O3 selection of each exact
binding. A shared qualified name is a correspondence candidate.
Semantic equivalence and per-function execution require independent
evidence. Private rows without a proven correspondence remain visible.

The replay builds the active compiler, its exact dependencies, the four
stdio forwards, the selected network package, and the shipped greeting.
It also authors the checked framing slice using the existing exact
vector providers, then replays framing header, search, byte assembly,
decimal, UTF-8 and JSON cases in the cold catalog. This publication is
a slice of the shipped framing package. The catalog entry and the
remaining executable bodies still require their own acceptance.

```sh
python3 -B draft/build/server/tests/current_linux_publication_roster.py \
  "$server" "$run/file/catalog" "$run/sqlite/catalog" \
  "$first_compiler_receipt" "$second_compiler_receipt" \
  "$run/stdio" "$run/linux-net" "$run/current-linux-roster.json"
```

## Combined Linux File providers and consumers

The [Linux catalog recipe](../../tools/bootstrap/regenerate_linux_catalog.py)
selects the four builtin bodies, nine syscall bodies and 25 stdlib
bodies together. The exact syscall publication is
`e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`.
The stdlib publication is
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.
Its native provider inputs hash is
`fd789f91b7e8f37ce589cd3778f971edbdef96ae3c48d2f1ab46bb10ab125889`.
This selection combines the vector and renderer providers with the
public File.open and File.seek paths. Both metadata premises remain
conditional. The recipe checks the exact import slots separately from
the smaller graph of dependencies actually reached by each build.

Focused Linux File/O0 replay selected 56 named rows across eight
publications, including the greeting, four stdio forwards, eight framing
functions, two network functions and three libm SIMD stores. The recipe
checks the exact versions and counts in `SELECTION`. The native checks
include the greeting process cases, stdio forwards, network byte order,
framing assembly, search and decimal cases and the 65,812-sample UTF-8
and JSON oracle. The three libm rows also passed 768 native store checks with
sentinel values on both sides of the destination.

A fresh File/O0 replay through `--check-compiler` selected all 91
named rows in the nine publications. The 35 compiler rows use version
`2ef59756066084b94e0c534c9cb961df8762e9b61eb4b03215f57f47e8c3ed49`.
The main implementation is
`019eca657c6538021cc7325042122657c199139e5bb14f9f8932a8b59e9da1fc`.
The linked Rust SHA-256 is
`ca2141619407068437180e22b4ad507aaac5ab90dcd08575e0087fb2ed43e4f1`.
The launcher check covers all 49 reachable bindings, the recorded
linked proof, process status and output, and the 10,698-byte
`project-emitter` result with the exact builtin and stdlib pair. Stale,
swapped and short pairs failed closed. Frame and helper traces checked
interrupted reads, reservation denial, read and write errors and File
release order. The renderer retained the 164,931 and 329,862 byte
reservation bounds. The original U128 publication remains selectable.

These are focused checks. During development MCP resumed from the
committed renderer in a fresh session after correcting decimal writer
classification of typed frame and launcher calls. All intermediate
version and import pins were checked against their receipts. Fresh base and compiler authoring directories subsequently reproduced
the combined compiler, main and helper pins with the guarded renderer
from identical provider inputs. Only the verification_runs dump and index
differed in compiler, stdlib and builtin. Two File/O0 recoveries matched
the nine publications and 91 named rows with roster SHA-256
`66c1dc1a4139a39c3a19b9384e7318468b73a1eeb98b07ae62f3f1c891b2402f`.
The default server library suite passed with 649 passing and 27 ignored.
[Required CI 51795903348](https://github.com/aivibeflow/LLMLang/actions/runs/51795903348)
passed on the fixture-only predecessor `06df08147036fdba7c67b091c308fbb24fcd4a41`.
[Required CI 51798049572](https://github.com/aivibeflow/LLMLang/actions/runs/51798049572)
passed on package head `50671aae5615bd80af067419c2546ba82904aa4e`
with merge candidate `f50421dfb7e3856df53e29bdeafe6c3669592e4f`.
Twenty jobs passed and two were skipped.

The generated `roster.json` retains the full 20-package source inventory
and separates historical rows from selected implementations. The
694 archived rows include 21 Darwin rows. Matching interface names do
not establish equivalent implementations. Remaining work includes the
other Linux syscall wrappers and their ABI and memory premises, libc,
the other 131 libm rows, generic stdlib and iterator bodies, read_exact
on returning errors, the remaining framing and compiler bodies and
examples 0002 through 0010. Of the 131 remaining libm rows, 129 failed ordinary
MCP authoring on unsupported types. The scalar front end refused the
bitwise operator in `simd_extrq_u64` and the mutable local in
`simd_crc32c_u32`. Neither body has been replaced with a fallback. The File/SQLite × O0/O3 matrix, independent historical
and typed replay review and U147 remain open. Darwin native validation
is deferred.

Run from the repository root in a fresh directory on Linux x86-64 with
the native test dependencies, including strace. Each output directory
must be new. Keep the guarded renderer tied to this exact base.

```sh
run=$(mktemp -d)
manifest=draft/build/server/Cargo.toml
server="$PWD/draft/build/server/target/release/llmlang-server"
recipe=draft/build/server/tests/bootstrap_current_unified_regenerate.py
catalog=tools/bootstrap/regenerate_linux_catalog.py
CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=128 \
  CARGO_PROFILE_RELEASE_LTO=off cargo build --locked --release \
  --features unified-conformance --manifest-path "$manifest" --bin llmlang-server
python3 -B "$recipe" base --linux-open "$server" "$run/base"
python3 -B "$catalog" "$server" "$run/base/catalog" "$run/consumers"
python3 -B "$catalog" "$server" "$run/consumers/catalog" "$run/check" --check-consumers
LLMLANG_ACTIVE_RENDERER_PACKAGES="$run/base/catalog/packages" \
  LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$run/guarded.txt" \
  cargo test --locked --features unified-conformance --lib --manifest-path "$manifest" \
  active_frame_renderer_vector_links_use_verified_current_publications -- --ignored
python3 -B "$recipe" compiler "$server" "$run/compiler" "$run/base" "$run/guarded.txt"
python3 -B "$catalog" "$server" "$run/consumers/catalog" "$run/replay" \
  --check-compiler "$run/compiler/receipt.json"
```

## Linux provider review on the combined File graph

The [candidate receipt](implementation-073-075-linux-catalog-candidate.json)
identifies an **unapproved** ADR-059 comparison catalog. The generated
`comparison` object contains all source keys, prototypes, register vectors,
kernel sources, assumptions, outcomes, effects, boundary rules, selected
manifest and call obligations. The packet digest hashes that object using
sorted compact JSON. Its comparison VersionHash cannot select a publication.
The separate MCP refusal log records each rejected proposal.

The proposed scope is native Linux x86-64 without return interposition,
under the recorded kernel revision
`adc218676eef25575469234709c2d87185ca223a`. The 355 ordinary proposals
use I64 results and active USize spelling, including nested pointers.
The comparison codec retains the archived pointee identifier for
`get_robust_list`. No active pointer layout follows from that identifier.
The three unbound entries retain their dedicated conventions for signal
restoration with trap fallback, shared-stack vfork and the return-probe
trampoline. The selected raw binding is Linux x86-64 and the trap is
portable. Each of 359 edges includes the exact builtin provider inputs.

Review the 358 rekeyed declarations and their source conditions against
catalog digest `4c52fb5edea0ca14bec9e8364b77d6324f4bcc836310ec75f9783113feec0878`.
Any approval of that metadata would still leave ordinary body correspondence,
borrow and layout proofs, continuations, retention and external interference
to establish for each applicable operation. No trust registry changed.
All 349 additional MCP proposals failed before staging. Some fail at type
checking before the boundary gate. Cold builtin recovery and fresh MCP
authoring reproduced all nine active comparisons, named bodies, conditional
proof status, syscall version and import pins.

The private Rust comparison compiled all 355 ordinary register adapters
at O0 and O3. Fourteen archived libc callers exercised the restored raw
primitive with disposable files and pipes, including offset preservation,
short reads, EAGAIN, ESPIPE, EBADF, errno preservation, guard bytes and
descriptor counts. The witness substitutes local errno storage and opaque
addresses for unobserved layouts. It cannot establish task or thread
selection, general C ABI safety, or authorization to publish libc.
Three portable pthread decisions verified with their original contracts
through MCP. Changed bodies and empty contracts failed. Temporary bindings
`6aaecfc932c88f63de5963b00beec361490012bd7c9f83bf9a476d78d2ae7c48`
survived clean Git recovery and native checks at both optimization levels.
Those bindings exist only in the test directory.

### Returning read errors

The combined reader replay produced conditional outside-loan query
`574122f2747585dac1089eee609c9d873adeb118ce5d386449c10c789bbacd98`.
The packet binds both actual provider edges and the seven-way staged
partition. For one arbitrary byte of the live allocation, the four Z3
checks for progress, EOF, EINTR and other errors preserve every byte
outside the current suffix **if** immediate writes stay within the loan,
foreign access ends on return and no external mutation intervenes.
Removing each premise independently permits prefix corruption on each
path. Both errno cases permit a dirty suffix. No errno contents, loop
termination, device behavior or universal foreign guarantee are inferred.
The native EAGAIN witness checks guards and the previous prefix, reuses
the same destination and File, then checks release from the peer.
The all-return foreign premise still needs independent justification or
explicitly scoped approval before read_exact can ship. The comparison
adds no allocation or copying to the loop.

Reproduce from the repository root with the conformance server and the
combined catalog generated above. Use a fresh directory for the reports.

```sh
out=$(mktemp -d)
LLMLANG_SYSCALL_PROJECTION_REPORT="$out/projection.json" \
  cargo test --locked --manifest-path "$manifest" --lib \
  syscall_projection::all_shipped_syscall_consumers_agree_with_the_registered_boundaries -- --nocapture
python3 -B tools/bootstrap/review_linux_providers.py "$out/projection.json" "$server" "$out/catalog.json"
python3 -B tools/bootstrap/check_libc_decisions.py --server "$server"
LLMLANG_FILE_CATALOG="$run/consumers/catalog" LLMLANG_READ_EXACT_FRAME_REVIEW="$out/frame.json" \
  cargo test --locked --manifest-path "$manifest" --features unified-conformance --lib \
  read_exact_loop_comparison::provider -- --include-ignored --nocapture
```

[Required CI 51802913592](https://github.com/aivibeflow/LLMLang/actions/runs/51802913592)
passed for provider checkpoint `db3e338f25ab46b2d1dfa7d91c74431470fd8a95`.
Twenty jobs passed including the Linux Rust and package tests. Two were
skipped. This result predates the following numeric extension.

## Portable numeric helpers and current Linux consumers

`tools/bootstrap/check_linux_arithmetic.py` extends a recovered File stdlib
with two portable exports. The signed magnitude function preserves the
original total declaration, conversion proofs and exact postcondition.
The digit predicate expresses the short circuit with a branch, preserves
the original contract and checks every byte against the ASCII definition.
MCP refused a changed magnitude body and a target-specific declaration.
The isolated pair verified at
`2708609183743df0432dae87c2346cf5239b7d5eca1f765bf431ad3e573f9ef6`.
The extended stdlib at
`5d7ae928a4221368b15f96b8042eef5c481bbb2bc42ae2d4cc6bf6b7fac8a9aa`
retains the original builtin and syscall imports and reports
`PARTIALLY_VERIFIED`. This is a focused provider candidate. The compiler
launcher still selects its prior exact graph.

The calculator arithmetic package
`dce4c6f401954ae19e2b16194fedf9f0f64a190fc51625f932a7fe6c6ed1f737`
retains all four arithmetic contracts, overflow and division error labels.
The balance package
`a14da9b7fd12483eda671351ac7acda8740f37743bd2685490cfc9d8fa015335`
repins the positive-amount helper before its caller and verifies all four
contracts. Both use private test packages to exercise the original helpers.
Neither publishes the hosted entry or its process contract.

The clean Git replay checked those helpers at O0 and O3, including exact
arithmetic error variants on 56 signed pairs and transfer, status and
audit behavior on 216 unsigned triples. Fresh greeting, stdio and framing
authoring preserved their VersionHashes and recorded the new stdlib pin.
O0 recovery ran five greeting process cases, rejected the prior provider
and stale build inputs, checked stdout and /dev/full, exercised four stdio
forwards and checked framing with the 65,812-sample UTF-8 and JSON oracle.

At O0 and O3 the private argv-echo witness passed all nine original
process cases, including byte-opaque arguments, empty strings, UTF-8,
a broken pipe and /dev/full. The process checker reads the contracts
from the validated archived graph. The witness uses the original join
loop with checked capacity, one allocation and ordered separator pushes
against the recovered append, vector push, stdout and write_all functions.
Join and the argv entry remain private comparisons.

The private Linux consumer test reads the three pinned syscall example
bodies and the signed diagnostic from the unchanged historical tables.
It adapts the source to Rust syntax, passes explicit slice and C-string
borrows, and connects the generated read, write, openat and close functions
to the extended stdlib. The diagnostic calls the actual magnitude, decimal
record, decimal writer and append providers. It keeps the 20-byte scratch
array, one allocation sized by the four segments, ordered appends, trap
fallback and final move. No probe binding is installed in the restored
packages. The O0 and O3 runs checked exact greeting bytes, binary echo
and exclusive copy across 33,001 bytes, ENOSPC, ENOENT, EEXIST, argument
count failure, signed extremes and live descriptor counts on return.
These checks cannot supply ordinary MCP example admission,
general errno or pointer guarantees, or complete process verification.

The remaining entry gates include ordinary loop and loan verification
for 0009, the public diagnostic for 0004 and 0005, and generic iterator,
option and checked arithmetic providers for 0003 and 0010. The original
call edges for 0006 require pipe2 and poll. Example 0007 needs fork,
execve, exit and wait4. Example 0008 needs socket, bind, getsockname,
listen, connect and accept. Those syscall proposals remain refused.
Neither the register comparison nor a test binding supplies those imports.

Reproduce the focused arithmetic and example checks from the repository
root with the server, manifest and base catalog above.

```sh
numeric=$(mktemp -d)
python3 -B tools/bootstrap/check_linux_arithmetic.py "$server" "$run/base/catalog" "$numeric/run"
LLMLANG_NUMERIC_CATALOG="$numeric/run/catalog" cargo test --locked --manifest-path "$manifest" \
  --features unified-conformance --lib numeric_provider_examples -- --ignored --nocapture
```

### Linux adoption after the numeric provider publication

The shared predecessor `81c4b515f2ae9f721c5a551f331aa8c1010a30c7`
passed [Required CI 51805154482](https://github.com/aivibeflow/LLMLang/actions/runs/51805154482)
with 20 successful jobs and two skips. This evidence applies to the predecessor only.

#### Portable stdlib candidate

The ordinary MCP recipe [check_linux_result.py](../../tools/bootstrap/check_linux_result.py)
starts with the 27-row numeric graph. It preserves the existing Linux
`stdlib.result_ok` and adds the shipped generic `stdlib.ok` under its
original name, signature and empty contract. The two negative edits discard
a success payload and bind an error payload in its place. Both failed.
The 28-row publication was
`f3714d34494b63bd0785eb13a39258d708346bf041bbc5ab9d8f99645aa6c2fd`.

The portable `push_value` and `append_bytes` pair verified both body
conformance and public refinement in isolation at
`81c7733ac30cc66e020314caf22ad7268d17189058118de761bf7b46f1b8fddc`.
Adding their bindings to the same interfaces yielded 30 rows at
`c9abb7f3fb74babb399e5ccdeae4be9d7e88b5e8ba5a8b92f99297cb43014f2f`.
Cold File/O0 from a clean Git export reproduced the provider graph,
semantic bodies, signatures and contract hashes. The two existing
Linux-specific bindings still win on Linux. The public `ok` export
preserved the payload allocation and dropped each non-copy value once.
The isolated native push exercised all byte values and preserved the
addresses and order of two boxed payloads. The combined candidate remains
`PARTIALLY_VERIFIED` and is separate from the 27-row compiler selection.

#### Read return evidence

On the 27-row graph the named loop replay, return layout, private Linux
O0/O3 comparison, staged obligations and seven return paths passed.
One conditional packet had query hash
`361f53bb75a0517efad15a648224a0fb3213c068172c93d2e447951225483dac`.
It includes the local regeneration receipt in its evidence chain.
The 18 existing solver queries still require explicit premises for
outside-loan preservation. Twelve additional satisfiable cases cover
progress, EOF, EINTR and EIO. For each outcome, the prefix contract
allows a retained pointer with every observed byte unchanged, and permits
counterexamples in either allocation margin without retention. These
models show what the specification leaves open. They make no claim about
observed kernel writes. The all-return footprint, absence of deferred
access and interference assumptions remain external obligations.
`read_exact` is still excluded from publication.

#### Remaining public consumers

Ordinary Linux MCP staging used the nine selected syscall declarations
for raw consumers and retained File types and stdio interfaces for the
portable process examples. All 20 public libc bodies and all nine main
bodies from 0002 through 0010 were refused. For 0002, 0003 and 0010 the
9, 27 and 14 process cases respectively reconstructed their exact public
contract hashes before the body refusals. These are contract counts,
not passed process cases.

| Consumer | Missing compiler or library support | External dependencies |
| --- | --- | --- |
| libc.errno_message | The shipped ByteVec result is refused before the diagnostic allocation and append proof. | The selected numeric graph already provides the private diagnostic's arithmetic and byte operations. |
| libc C wrappers and errno | C pointer signatures, task-local errno, raw pointer stores and wrapper calls lack ordinary support. Thread creation and join also require the callback and lifetime path. | Task-local storage and thread runtime contracts, plus additional syscall approvals for dup, dup3, fchmod, fsync, truncate, ftruncate, pipe2, pread64 and pwrite64. |
| 0002 | LaunchArgs accepts a narrower dispatch. The join capacity loop, separator handling and borrowed sequence are missing. | Existing Linux stdout and write_all are selected. |
| 0003 and 0010 | The hosted stdio and argv projections reject these mains. Generic checked arithmetic refuses the overflow-option body, and iterator, sequence and option/callback shapes remain unavailable. | No new syscall proposal supplies these missing language features. |
| 0004 and 0005 | The raw transfer loop and copy argv branch fail staging. Both need the public diagnostic, exact slice and path loans and cleanup. | Read, write, openat and close are in the selected syscall set. |
| 0006 through 0008 | Mutable buffer, raw process and socket control flows remain unsupported. | Respectively pipe2 and poll, fork/execve/exit/wait4, and socket/bind/getsockname/listen/connect/accept remain outside the selection. |
| 0009 | The ordinary frontend refuses the raw write loop even with the exact writer prototype. Its signed retry, suffix loan and partial progress still need linked verification. | No additional syscall proposal is needed for write. |

The 349 proposals and the 358-row comparison remain outside this approval
decision. No historical publication was rewritten.

#### Linux compiler and consumer selection

The ordinary frame and launcher distinguish three exact stdlib graphs.
The original and File.open records keep their existing encodings. The
numeric frame records the six typed validator and renderer calls in source
order. Replay checks the references and signatures, provider inputs and
ordered local subjects. Library tests rejected each individual frame or
projector substitution from either other graph and unknown frame and
stdlib hashes. Both 8-package selections rejected mutations of every
VersionHash and every declared import pin.

Two base generations agreed on the four publication hashes, imports and
136 archive files outside verification-run history. Both published the
same 22-row base and 26-row validator providers. Independent numeric
consumer assembly and fresh ordinary generation agreed on 272 such
files across eight packages. The maintained generator ran File.open and
File.seek, five greeting cases, the four stdio forwards, 65,812 framing
samples, and all 65,536 port values. The separate three-row SIMD store
selection does not cover the other libm functions.

Earlier scratch artifacts from before the primitive runtime changed
were also tested. The current daemon refused stale call obligations for
the greeting and stdio forwards. Fresh MCP generation against File.open
preserved all eight package versions and import sets. The only non-run
file changes were the two obligation tables and their indexes. The old
launcher receipt also differed in nested proof digests despite identical
generated Rust. Reauthoring from the selected File.open helper preserved
the main and helper rows, compiler VersionHash and all compiler files
except verification-run history. The replacement receipt passed strict
equality, launcher and frame cleanup checks and cold File/O0 replay of
nine packages and 91 named rows. No archive was edited. Changes to the
sources included by `primitive_contracts::resolve`, including `native.rs`,
require fresh dependent proof evidence for the combined candidate.

Use the same conformance server, manifest and numeric output directory
as above. The portable candidate uses a separate store.

```sh
recipe=draft/build/server/tests/bootstrap_current_unified_regenerate.py
python3 -B tools/bootstrap/check_linux_result.py "$server" "$numeric/run/catalog" "$numeric/portable"
python3 -B "$recipe" numeric-base "$server" "$numeric/base" "$numeric/run/catalog"
LLMLANG_ACTIVE_RENDERER_PACKAGES="$numeric/base/catalog/packages" \
  LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$numeric/guarded.txt" \
  cargo test --locked --manifest-path "$manifest" --features unified-conformance --lib \
  active_frame_renderer_vector_links_use_verified_current_publications -- --ignored
python3 -B "$recipe" compiler "$server" "$numeric/compiler" "$numeric/base" "$numeric/guarded.txt"
python3 -B tools/bootstrap/regenerate_linux_catalog.py "$server" "$numeric/base/catalog" "$numeric/public"
python3 -B tools/bootstrap/regenerate_linux_catalog.py "$server" "$numeric/public/catalog" "$numeric/cold" \
  --check-compiler "$numeric/compiler/receipt.json"
LLMLANG_NUMERIC_CATALOG="$numeric/base/catalog" LLMLANG_READ_EXACT_FRAME_REVIEW="$numeric/frame-review.json" \
  cargo test --locked --manifest-path "$manifest" --features unified-conformance --lib \
  read_exact_loop_comparison::provider -- --include-ignored --skip combined_linux_read_exact_returns --nocapture
```

The numeric launcher published at
`2f6eb5424d525c91e264a6bd3a6a562bcef086f04d1fd019167ac82bd6f3e59d`.
Its main implementation is
`c953c5c069f2ab176d1020b3bcb56c0209ae2ba253e8ba8a927778e5e3d496ce`.
The File/O0 launcher proof matched the authoring proof and the generated
Rust SHA-256 `c3bf03e8170312f3959c32009fd9d108f28b659af13c760457e8798fe5796ddc`.
The compiler was authored through ordinary MCP with the maintained
phase functions to measure the new pins. The maintained cold entry point
then checked all six saved publications against the pinned selections.
It rejected 13 independent receipt mutations in a separate control run.
The cold run checked 49 selected compiler bindings, the 10,698-byte
renderer output, stale publication pairs, reservation failures, I/O exits,
and both frame and launcher cleanup traces. It also checked 768 SIMD stores.

The roster contains 93 versioned named rows across nine publications.
It covers 4 builtin, 9 syscalls, 27 stdlib, 35 compiler, 4 stdio, 8
framing, 2 network, 3 SIMD and one greeting row. The portable candidate
does not increase that count. The 694 historical rows remain a separate
inventory. These results do not complete the public libc, examples or
foreign frame gates. Required CI on the integrated candidate, the final
cold matrix, U128 replay and independent U147 review remain outstanding.
Darwin native confirmation remains deferred.

### U147 Linux raw write and checked arithmetic follow-up

This isolated candidate supersedes the 0009 refusal and the generic
arithmetic part of the 0003 and 0010 dependency inventory above. It
preserves the historical archives. The 93-row compiler selection still
uses the 27-row stdlib.

#### Raw write entry

The MCP recipe reads the archived 0009 main, qualifies the retained
`syscalls::write` reference, uses the current `USize` spelling and binds
the function on Linux x86-64. The public and provided contracts retain
the original empty rule set. Native execution and the conditional loop
check are separate evidence.

| Subject | Identity |
| --- | --- |
| 0009-syscall-hello-world | `22cfe17d1111b2041888d78d5cf8d48344d0ed85889a2b00ebe37c43b52496cc` |
| main | `55b4db68b693408c7e0e584d4e166b13c0a6775279f5d64d68b584f30db2cfea` |
| syscalls | `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d` |
| write | `65e6369cadcce500030242b786c7380541fe5cc3064e6feb1703dd655ea2f97c` |

The typed loop borrows a static immutable literal from the current
offset to the end. The selected wrapper takes the suffix length as
its count. A positive result advances the offset within that extent
under the approved transfer premise. Negative EINTR retries at the
same offset. Every other nonpositive result fails. Native emission
also refuses an oversized result before the cast. There is no caller
allocation or owned descriptor. Safety does not establish termination
under repeated interruption, general foreign nonretention or delivery
to a peer.

The cold File O0 executable printed the exact greeting and returned
failure on /dev/full. Linux strace fault injection on the first write
checked EINTR, five-byte progress, zero and an oversized count. The
injected short result suppresses the first write, so the observed output
must be exactly the remaining nine bytes. Six source mutations changed
the offset, count, signed retry, zero guard, advance and type spelling.
All failed ordinary MCP application, as did a macOS aarch64 binding.
A separate library test covers
renaming, alias rejection, descriptor overflow and stored AST mutations.

#### Generic arithmetic

| Public function | Portable implementation |
| --- | --- |
| stdlib.checked_add | `5e8596840885d783aabd722139fbbac0769392def749da160ba89a3e110ddb49` |
| stdlib.checked_mul | `39330e8a8a93210c7da6d20e7f3aecb619b44f92d197d0a2a0ad3eeef5d1ef3b` |
| stdlib.checked_sub | `b5e37518b6721d88d14f71a0b5123437ecd00a7e9fa54be38d3adfdd395eab43` |

Each exact named body uses the same typed arithmetic IR for native
emission and scalar specialization. The verifier discharged 48 checks
across three bodies, their three public refinements and the eight signed
and unsigned widths from 8 through 64 bits. The shared receiver is read
once and overflow returns None. Each operation rejected reversed operands,
division, Linux-only scope and deletion of the overflow guard. The native
witness checked 840 combinations against Rust's checked operations.

The fourth named provider, `stdlib.is_empty`, has implementation
`2c44de07399afa3c9970e7befdcbed51069b8403ae1d7062407a2e49eeb11d90`.
The ordinary typed source projector and named replay agreed on shared
sequence length compared with zero. The shipped contract has no rules.
The native check exercised empty and nonempty sequences, retained a
boxed payload address and distinguished a nonempty zero-sized sequence
from an empty one. Changing equality or the length constant failed
application. The isolated four-row stdlib version
`9ed0eea7b9c10967d7c1df6e1e2bad4e7da21514c2b2faea9dd3c7ec5f1abab9`
reported VERIFIED and passed independent Git checkout, cold File import
and native O0 execution.

Adding those four providers to the portable 30-row candidate yielded
34 rows at `f96461741c526807ab4eed20ccc1bde2ffbaa566769be0078d93f5aa0713db39`.
The extended version retained the exact imports, passed the same 48
arithmetic checks and cold O0 witness, and reported PARTIALLY_VERIFIED.
The compiler has not been repinned to this candidate. The 381 library
tests and four targeted server tests passed, including rejection of an
unproved arithmetic import.

Use the numeric generation paths defined above and a Linux x86-64
conformance server. The raw process tests require strace injection.

```sh
python3 -B tools/bootstrap/check_linux_raw_write.py "$server" "$numeric/public/catalog" "$numeric/raw-write"
python3 -B tools/bootstrap/check_linux_checked_integer.py "$server" "$numeric/integers"
python3 -B tools/bootstrap/check_linux_checked_integer.py "$server" "$numeric/extended" \
  --catalog "$numeric/portable/catalog"
```

#### Recoverable byte outputs and 0002 on Linux x86-64

The archived plain ByteVec functions still use the fatal allocation
policy of `allocation::values`. The following are new publications.
They leave the historical signatures, functions and archives intact.

| Public function | ImplHash | ContractHash |
| --- | --- | --- |
| libc.errno_message | `18791c53916bf23ba6ec8d2451bb4de61bbd988327c586e481cfcd87be222250` | `28c9f3449615fd6f9bbe57d05d0c3581196ade5474f0beb7c9c29ee153346c14` |
| stdlib.join | `e2af93e4b2559c61ff7f959174427179a8333d53bc9da6f03710cea4288d9b64` | `c8d4672d8c5786e2d87cb1b8828d99ea7b0ce0a416ab53b67f41874e3ddc4dae` |
| 0002-echo.main | `9fa81e123f985371de779b22cbad6603a2e9487a3f063e1966f9b0ed1ef4ef26` | `a7d4d998efa0c355cecdf63998637af06e7fbdedd6f1a9d74187a1c131b3b5cd` |

* The single-function libc publication
  `e0027bf6c35811422fd591b5c2d2d70c33942bdcf31cbf4cd718bd0b294d9023`
  writes the signed decimal diagnostic to an exclusive caller buffer.
  `writes_errno_message(errno, dst)` requires the initialized length
  and unchanged suffix on success. Insufficient space returns zero
  before any destination store. A 43-byte destination always suffices.
  The 19-byte digit scratch is on the stack, including for I64 minimum.
* The 35-function stdlib
  `dabed8955d13840a7f6db0cbdd4929b6554ca43ad03da80134588afb1f946944`
  extends the 34-function publication above with unchanged imports.
  `joins_reserved_bytes(values, separator, spare)` uses a shared input,
  checks the complete sum before reservation and returns an initialized
  owner with at least `spare` free slots. Empty segments count for
  separator placement. Errors 1, 2 and 3 denote size overflow, reservation
  refusal and a failed bounded push. No error returns a partial owner.
* 0002-echo `1bb6826585e3dce78a42b49d2ba9d5bbabc618916cdedce6709c85fa79ebf2c0`
  pins that stdlib, borrows LaunchArgs and requests one extra byte.
  The newline is pushed before stdout acquisition. Only the initialized
  prefix enters write_all. Allocation failure exits 1 without output.
  The hosted runtime still constructs argv before the language entry.
  A device failure during write_all can leave a partial external write.

Both providers use closed named bodies, exact target and intrinsic checks
and verified body and public sequence obligations. The solver checks
the reservation and copy step at arbitrary segment boundaries, digit
bounds, frame and returned range. The byte order and failure branches
also rely on the exact source templates and native lowering. The echo
entry retains CHECKED_CONDITIONAL stdout and write_all assumptions.
Verification ran all nine original process cases. The new entry uses
their public contract as its provided contract too.

The independent Git and File/O0 checks exercised 5,400 diagnostic
buffer cases with sentinels and no heap allocation, 3,840 joins with
all byte separators, size overflow and forced reservation refusal.
The isolated join witness adds an owner conversion export solely for
observation at `54ff6f838ddafd030c06288689715cfe573c4b31e91c47340f55638f09688086`.
The cold echo process preserved empty and non-UTF-8 arguments. Injecting
a denial at the exact 2,053-byte reservation gave exit 1, empty stdout
and the allocator marker. Mutations of sizes, digit construction, separator,
failure handling, initialized range, target and empty contracts failed staging.
The existing two-provider 0001 path also passed its five process cases
via `bootstrap_current_dependency_e2e.author_hello` against the same
35-function stdlib, yielding
`6b9f2b950f94fc38a9b570094b34597e6576ea654fcddd47f37d586e86a685dc`.

The library suite passed 381 tests. The focused hosted main and dependency
upgrade run passed 13 with two fixture-dependent tests ignored. A wider
server run overlapped a test binary rebuild and four tests that relaunch
the executable failed. All four and the concurrent transaction test
passed together on the stable binary. This is focused local evidence.
No green required CI or combined matrix is claimed for this extension.

Use the preceding 34-function checkout and the same conformance server.

```sh
python3 -B tools/bootstrap/check_linux_byte_output.py "$server" "$numeric/byte-output"
python3 -B tools/bootstrap/check_linux_echo.py "$server" "$numeric/portable/catalog" \
  "$numeric/extended/checkout/stdlib" "$numeric/echo"
```

#### Iterator and checked arithmetic consumers on Linux x86-64

On the isolated Linux branch, the following ordinary MCP publications
supersede the earlier refusal inventory for 0003 and 0010. Historical
packages and contracts retain their original identities.

| Subject | VersionHash |
| --- | --- |
| Eight portable providers in isolation | `b0c1733a161488f4cacbf7ca9590a4492d32dac8b9f940ff3aa9a918b8eca6be` |
| 43-function stdlib with the reserved join and those providers | `18fbccda0a2f4c223144aa50397f0948d90263590afcaa12afe0af97680c2438` |
| calculator_ops | `dce4c6f401954ae19e2b16194fedf9f0f64a190fc51625f932a7fe6c6ed1f737` |
| balance_ops | `a14da9b7fd12483eda671351ac7acda8740f37743bd2685490cfc9d8fa015335` |
| 0003-calculator | `2d625062059689ddae8281b73d0e1bd4c54c28c03a41ac4aa0e10a14078e8af8` |
| 0010-balance-transfer | `b4f3e7a1f908b699440282ecc60d7d24d39888233302ac755bbf55b4fe71ed88` |

The eight named providers are iter, iter_mut, next, position, filter,
split, zip and and_then. Each discharged both body and public refinement
checks. The new option contract requires one callback on Some and none
on None. The isolated package is VERIFIED. The combined package remains
PARTIALLY_VERIFIED. Hosted entry evidence is CHECKED_CONDITIONAL on
the selected File providers. These are closed typed bodies with exact
requirements, control flow and checked storage bounds. Arbitrary new
iterator programs do not inherit their evidence.

The calculator main `54ea3d276b84d521d01b303e76dcb10bc447139c7a7c5a2ba352a662282e1591`
retains 22 provider requirements. Each read uses the whole 4096-byte
buffer. Only successful prefixes contribute bytes. The record doubles
after a checked capacity test, before copying, and a failed reservation
returns 1 before writing. The journal main
`c14e4400d7b64da083bd1f2b28bde8608a6694838892513c0029bf691135a2ca`
retains 14 requirements. Its audited report fits 82 bytes of the 96-byte
stack destination, including the newline.

All 27 calculator and 14 journal cases passed verification and separate
process execution after clean Git import in fresh File/O0 daemons.
Controls cover signed overflow, division errors, embedded NUL, unsigned
overflow, funds checks and /dev/full. The same multi-chunk input returned
3 with a newline normally and failed with empty stdout under an observed
8192-byte reservation denial. Changed arithmetic, iterator, callback and
storage operations failed authoring. The recovered provider library also
passed callback counts, disjoint mutable borrows, split boundaries,
non-fused events, zip exhaustion and early position tests.

With the provider catalog and clean echo checkout from the preceding
section, use fresh output directories and the conformance server.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B tools/bootstrap/check_linux_iterators.py "$server" "$numeric/iters"
python3 -B tools/bootstrap/check_linux_numeric_entries.py "$server" "$numeric/portable/catalog" \
  "$numeric/graph" "$numeric/mains" --extend "$numeric/echo/stdlib/checkout/stdlib"
```

#### Remaining consumer gates

0004 and 0005 can use the bounded diagnostic. Their raw transfer path
needs a precise all-return footprint and end of each foreign loan,
including interruption, negative returns and partial progress. The
selected read contract preserves the suffix on success and states
`no_success_frame` on errno. It supplies no general foreign nonretention
guarantee. See the counterexamples above. 0005 also needs checked
fallible NUL-terminated paths, two scoped openat loans and descriptor
cleanup across failures. Neither program is admitted here. No additional
syscall, comparison or general foreign premise is approved.

#### Compiler selection with the reserved join

The 35-function compiler selects the 35-function portable stdlib
`dabed8955d13840a7f6db0cbdd4929b6554ca43ad03da80134588afb1f946944`.
The numeric examples above select the separate 43-function graph. The
new frame has the same six typed dispatch sites as the earlier numeric
edition. Its canonical named text also carries the stdlib version and
provider inputs `4e6d231b2840d0f03ead27ecb4a2dba02ce3d09f206d4c42caccedf221601772`.
Replay checks the entire header against the typed frame. The launcher
requires that exact frame and its matching command, guard and row projectors.
The older named forms still select their original graphs.

The maintained regeneration phases measured the new selection through
ordinary MCP. The earlier component pin failed equality as expected.
A fresh authoring run with the measured component pin passed. The
guarded renderer test reproduced 12,207 source bytes identical to the
earlier numeric renderer. Use the following commands with the same
conformance server, manifest and fresh paths as above.

```sh
recipe=draft/build/server/tests/bootstrap_current_unified_regenerate.py
python3 -B "$recipe" reserved-base "$server" "$numeric/reserved-base" \
  "$numeric/portable/catalog" "$numeric/echo/stdlib/checkout/stdlib"
LLMLANG_ACTIVE_RENDERER_PACKAGES="$numeric/reserved-base/catalog/packages" \
  LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$numeric/reserved-guarded.txt" \
  cargo test --locked --manifest-path "$manifest" --features unified-conformance --lib \
  active_frame_renderer_vector_links_use_verified_current_publications -- --ignored
python3 -B "$recipe" compiler "$server" "$numeric/reserved-compiler" \
  "$numeric/reserved-base" "$numeric/reserved-guarded.txt"
python3 -B tools/bootstrap/regenerate_linux_catalog.py "$server" "$numeric/reserved-base/catalog" \
  "$numeric/reserved-cold" --reserved-launcher "$numeric/reserved-compiler/receipt.json"
```

The compiler publication is
`373738701508a36848448fb6740bb16433b0c0ca1aa3f6d6115309bff796c517`.
The main implementation is
`73431931a492fbbb95a0d718d9327bf01ac3d27ac730d097599aeb1e11f6f757`.
The frame implementation is
`1219c8fe9fed1466e287aa8f09e4ee3a42f2464a8ae6e39a84a941ed9f8bdade`.
The new Selection in the recipe records all intermediate versions. In
separate temporary copies, replacing each of the six publication hashes
or six stdlib imports with the earlier numeric selection, or replacing
the renderer input hash, failed receipt validation in all 13 cases.

The library suite passed all 381 tests. The 19 focused server checks
passed with Z3, an exact managed package from the maintained 0010 fixture
and both historical 0010 optimization levels. They cover hosted entries,
sequence proofs and rejection of unproved generic arithmetic. The guarded
renderer test passed separately.

The maintained reserved launcher command recovered all 35 named compiler
rows in File/O0 with 49 exact selected bindings and matched the authored
proof and generated Rust SHA-256
`08424149482395847c5a9f626cdcb48435c372eebe00f04f5b4de9b415ca6e28`.
It checked the 10,698-byte renderer output, rejection of stale and
malformed links, launcher and frame exits, reservation denials and both
sets of cleanup traces. The source changes require fresh evidence after
integration. Required CI for this isolated checkpoint, the combined
four-way matrix, U128 replay and independent U147 review remain open.
Darwin confirmation is deferred.

### Linux ordinary libc selection after e9353a7a

The six-function libc VersionHash is
`4f379209c5e3ea3ab5c839fdd87b6630b07e2851d6a53e9b6177ec6019d71589`.
It extends bounded diagnostic version
`e0027bf6c35811422fd591b5c2d2d70c33942bdcf31cbf4cd718bd0b294d9023`.
Direct native imports are builtin
`6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`
and syscalls
`e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`.
The latter selects that same builtin. Historical archives and the
compiler's selected stdlib are unchanged.

| Ordinary qualified interface | ImplHash |
| --- | --- |
| libc.errno_message | `18791c53916bf23ba6ec8d2451bb4de61bbd988327c586e481cfcd87be222250` |
| libc.errno_location | `966547bc0ab815088734eca87d0129a5b21cb684338c48fe6069eb38d426dc0c` |
| libc.errno_get | `f94dd24c9b3944221daaff2144bec2f806f58c31dc6d338d2a0ea5af6f250812` |
| libc.errno_set | `2bce5495193319104bc541d4f3d22dbec3b2b77083eb25b092f3b06883d2fbde` |
| libc.close | `646d8bab92158c8c4e158af4908ff56638b00625ca8bdd299c6b49fcb464de82` |
| libc.lseek | `5508735daf28f40b2f7c31f09cff7177c35ac934713b2010b6de456cf29048c7` |

These are ordinary Linux x86-64 bindings. The 19 archived unqualified
C entry points retain their own identities and ABI. No C-shared export
is admitted here. The named adapters require the exact typed selector,
ordered call edges, Linux scope and one operation-specific postcondition.
They replay the registered task and thread storage origins and the selected
descriptor evidence before checking the emitted bodies. The package is
**PARTIALLY_VERIFIED**. Each new body and public refinement has a
VERIFIED pointer-origin check and a PROVED_UNDER_ASSUMPTION result.
The native fallback ran on two threads. Task-present selection was checked
by the two-case origin proof, without running a live task switch.

The descriptor calls forward fd and whence as U32 and the signed seek
offset unchanged. On a Linux error word in [−4095, −1] each stores the
positive errno in the current slot and returns −1. Otherwise close returns
zero and lseek forwards the signed result, preserving errno. This does
not promise that a failed close leaves a usable descriptor.

Reproduce with a fresh work directory and the reviewed catalog containing
`packages/{builtin,syscalls}/@unified`. Use the unified-conformance server
and native x86-64 strace.

```sh
python -B tools/bootstrap/check_linux_errno.py "$server" "$catalog" "$work"
```

Ordinary apply, verify, commit, clean Git recovery and cold File/O0
build passed. The runner rejected 21 adapter and six diagnostic mutations
including reversed slot choice, changed operands, a widened errno range,
missing postconditions and Darwin target. The restored library passed
5,400 byte and capacity cases with allocation counting, direct pointer
reads and writes, thread isolation, high and relative seeks, EINVAL,
successful close with preserved errno and EBADF through diagnostic
formatting. Native return injection checked I64 minimum, −4096, −4095,
−1, zero and I64 maximum.

All 382 library unit tests passed. The unified-conformance server library
filters `errno pointer_origin` passed six tests including refusal of an
unproved import and the historical task-choice and descriptor comparisons.
The historical shared context test covers only the archived implementation.

#### Remaining 14 libc roles and transfer entries

| Roles | Outstanding gates |
| --- | --- |
| read, write, openat | Selected providers exist. The language needs checked C pointer to buffer or CString conversion, null/count, NUL extent, alias and ownership proofs. External review must establish returning loan termination and footprint. |
| dup, dup3, fchmod, fsync, ftruncate | Require selection of those five syscall providers before descriptor adapters can be admitted. |
| truncate, pipe2, pread, pwrite | Require approved truncate, pipe2, pread64 and pwrite64 providers plus typed pathname, descriptor-pair output or counted pointer and offset proofs. |
| pthread_create, pthread_join | Require runtime lifecycle and callback contracts plus checked argument, result and join ownership. |

The [foreign loan review request](implementation-073-075-linux-foreign-loan-proposal.md)
records the exact missing premises and caller checks. 0004, 0005 and
read_exact remain refused. No syscall proposal, comparison receipt or
foreign nonretention assumption is approved here. Re-author runtime-bound
proofs after integration. Required CI, the combined four-way matrix, U128
replay and independent U147 review remain open. Darwin is deferred.

### Raw libc loan candidates after c8da8d1a

The Linux MCP frontend checks the three exact C prototypes, owner and
result rules, ordered operands, Linux error interval, active errno setter
binding and provider requirements. It returns a structured refusal before
staging a function. These are query hashes for refused proposals.

| Candidate | Query hash |
| --- | --- |
| read | `db9e0af1eb576e4422918e763306e0e60a0b06c14975cbe6a2bb98592c64a38d` |
| write | `1bc3d8348b40fb4dd817eb04a7cc9e859ad067ad393de23738c3d3173e1d1867` |
| openat | `cafed362a590d079ebff1885d1f26674993c1e02e4ac9708694c14fc326360f3` |

Each query binds the private Rust adapter source and the observed
requirements. Given a live owner with length N ≤ I64 maximum, nonnegative
offset i and length n and i+n+padding ≤ N, the checked linear sums
establish the bounds on i, n and i+n. The fixture uses checked addition
and subslicing of an actual initialized owner. The raw address must
match the selected offset. Address equality alone supplies no provenance.
An exclusive owner yields a mutable read destination and a shared owner
yields a write source or a bounded CStr. Null is refused even for zero
count. A non-null empty range at the end is permitted. The path check
requires a NUL within 256 bytes and seven initialized bytes beyond it.
Owners overlapping active errno storage are rejected before dispatch.

The private fixture links the selected syscalls and the six-function
libc from cold File/O0 recovery. Both rlibs use the same Rust crate
identity, so a private Rust test bridge loads the errno operations and
close in a separate shared object. No C ABI or public wrapper is added.
A returning error sets the positive errno and yields −1. A successful
count must fit the loan, and an open result must fit I32. Out-of-model
return words fail the fixture. No bytes from a failed read are credited
as progress. Successful reads expose only the returned prefix as fresh.

```sh
python -B tools/bootstrap/check_linux_loans.py "$server" "$catalog" "$work"
```

Use a fresh directory and a native Linux x86-64 host with a Unix stream
send buffer below 4 MiB. The runner checks the three refusals and 21
additional mutations before rebuilding the same six exports. Eight native
tests cover range and offset overflow, pointer and ownership mismatches,
null and zero counts, errno aliasing, short pathname boundaries, exclusive
creation, EEXIST, EBADF, short reads, EOF, EAGAIN retry, invalid returns
and a 4 MiB partial-write loop with exact byte and margin checks.

The extra owner and offset are private fixture inputs. The ordinary raw
C interface still needs a language witness from each caller for that
owner, its lifetime, exclusion of interference and the supported descriptor
and path scope. The [Linux v6.6 source review](implementation-073-075-linux-foreign-loan-proposal.md#primary-source-trace-for-a-restricted-candidate)
identifies a candidate ramfs path, a local raw-copy frame and outstanding
all-return obligations. The native directory and socket runs supply no
such approval. The other eleven unadmitted libc roles, read_exact, 0004
and 0005 remain gated as above. No shared branch, historical identity,
broader matrix or U128 replay is part of this checkpoint.

## Mixed nominal and scalar dependency update (U074–U082, U130)

The [HTTP MCP test](../build/server/tests/unified_record_target_repin.py)
publishes one nominal `points.Range` declaration with distinct Linux x86-64
and Apple arm64 layout and type hashes. The provider exports a Linux
record mutation and two target bindings for a scalar function. The
importer retains both interfaces. Scalar authoring resolves only the
names used by the body and keeps every matching revision and slot.
Linux mutation authoring still requires the exact Linux layout. Withdrawing
just that binding blocks the import update even when the Apple binding
and the nominal declaration remain available.

A single `put_import` updates three concrete checks. The caller ImplHashes
and importing VersionHash
`7c061450b872c23b62d5038115d724b801fdbfcd5f62f5d7589ca0ce0a9097f5`
stay fixed. The replacement provider has VersionHash
`fbe8de27b6a4a39c67d5ced24b0e8708512fa4911d134011a904fd85c7992982`.
The Linux build selects two provider implementations and excludes the
Apple scalar body with the additional I64 feature. The selected build
reconstructs the record obligation from the caller's own table and
binds the projected writes to the selected provider and target. Both
Linux refinement contexts change. Substituting a stale context fails.
The Linux witness observes the old destination value 42 before the
update and the new value 99 afterwards. Both versions copy the source
fields and preserve its invariant. The scalar result changes from 7 to 11.
Cold imports reproduce the exact build inputs and dependency checks.

A second importer requires a result of at least 1 and excludes additional
features. Replacing the guarantee with a lower bound of 0 fails even
though the chosen body returns 7. A separate replacement introducing
I64 fails the feature check. Restoring the provider recovers the original
import and feature contexts after each refusal. Raising the lower bound
to 2 preserves the caller's modular queries and reuses the checked
procedures while the selected implementation proof query changes.

Run both cases on File and SQLite with the conformance daemon.

```sh
python3 -B draft/build/server/tests/unified_record_target_repin.py draft/build/server/target/debug/llmlang-server
```

Apple arm64 coverage comprises local data layout metadata and scalar
verification. Native Darwin execution, record mutation on Darwin, resource
cleanup, foreign loans and general stateful contract variance remain
outside this evidence. The release gate remains unchanged.

## Caller-specific mutation coverage through a stable relay (U074–U082, U130)

The [three-package MCP test](../build/server/tests/unified_record_closure_repin.py)
uses two callers of the same Linux mutation. They pass a shared source and
exclusive destination in opposite parameter orders. Each caller has two
write checks and one exit check. The replacement reads the low field twice
where the original reads low then high. Their equality is an entry
invariant. The old implementation returns the previous destination value
42 and its replacement returns the copied value 99. The test checks the
read and write paths in each caller's own parameter space.

[Flat record evidence validation](../src/server/record_mutation/evidence.rs)
reconstructs the required write and exit checks from the selected typed
jobs. It compares the full collection, including multiplicity, with solver
output before accepting aggregate success. Each expected check includes
its implementation, rule, nominal type and layout, read and write paths,
and the package call's selected callee, contract, branch and argument order
where applicable. Shared inputs provide entry facts. Only writes trigger
the corresponding destination obligations. Missing, duplicated or
substituted evidence fails. The existing solver still determines the
verdict for each check and rejection or uncertainty blocks publication.

Both stores select provider VersionHash
`1014aa03b14bd569274d3bbebc9322e8dc0fe98db60f3e7c4225fea199e80277`.
The relay's import pin changes. Its VersionHash stays
`f1f4e56a86f434a43b31b2e9bee29a62b2b12c58d691eef0a08fa13cdb61e5e4`.
The observer keeps its direct relay pin, VersionHash
`47f2cc84e7e3429dc326b52d6ac7dde70f40c11d69e388e41d9cbdecaceae744`
and modular scalar queries. Its concrete Linux receipt follows the new
transitive provider. The observer also constructs an owned pair with
ordered local cleanup. Updating the second cleanup to write zero violates
its positive-field invariant and fails commit. The original cleanup
selection survives. A pending observer verification from before the
relay update cannot commit against the new selection.

The two record calls are direct relay exports. The observer selects the
transitive scalar path and its own cleanup. The test checks Linux O0 and
O3 before and after replacement and on cold import in both stores.
Only ABI metadata and the scalar binding are checked for Apple arm64.
Changing field order, weakening the invariant or attaching a cleanup
does not satisfy the retained nominal signature. There is no general
stateful contract variance, cross-package resource disposal or foreign
loan authorization here.

```sh
python3 -B draft/build/server/tests/unified_record_closure_repin.py draft/build/server/target/debug/llmlang-server
```

## Disjoint callback provider dependencies (U043, U044, U057, U079, U080)

The selected callback proof used to reopen every import of the provider
when its public contract differed from the caller's requirement. With
disjoint transitives, an unavailable Apple leaf then stopped an otherwise
unchanged Linux build. Scalar conformance now uses the dependencies resolved
for that exact typed target, checking their publication inputs against the
same staged replacement as the binding walk. Contract implication and
implementation conformance remain separate checks.

The HTTP MCP test publishes two applications and their two typed consumers.
Four client bindings select a scalar relay and an unsafe pointer identity
on Linux x86-64 and Apple arm64. The scalar caller retains a result bound
of at least one. Both relay bindings guarantee at least two. Each build
closure contains four client bodies, two vendor bodies and exactly one
target-specific leaf. The vendor's independent Linux record layout, invariant
and cleanup remain in its Linux selection and outside both client closures.

An unavailable pinned Apple version blocks full verification while Linux
still executes with the original build inputs. A stale Linux pin blocks
that build. Repinning Apple and then Linux preserves the relay version and
caller query while changing concrete verification contexts. A stale build
receipt and an unbounded callback entry are rejected. Cold File and SQLite
imports reconstruct the projection and Linux inputs, including the new
result of nine in place of seven. The companion repin test covers a missing
Apple binding and an incompatible pointer signature. Apple coverage is
metadata only. Neither test grants dynamic target or foreign authority.

```sh
python3 -B draft/build/server/tests/unified_callback_manifest.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_callback_repin_e2e.py draft/build/server/target/debug/llmlang-server
```
