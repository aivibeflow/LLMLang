# Linux application calls and the two assumed memory frames

Base `157deb401f053b5b4354b6ac06a8b20ed2ea2907`. The
[paired evidence](implementation-074-application-abi.json) separates
the current primitive, eight provisional register plans, private scalar
proofs, a conditional caller and the supported protected File control.
**No application or new wrapper is admitted.** Neither native execution
nor a kernel correspondence proof was performed.

## Exact call boundary

The [diagnostic](../src/server/changes/application_abi.rs) only decorates
an existing rejected private change in the syscalls workspace. It checks
the complete single tail call against the role, prototype and argument
order. The normal resolver selects the registered builtin on the current
Linux x86-64 graph. Version, empty imports, provider inputs, implementation,
interface, ordinary contract, target and signature must match. The replay
also compares the selected primitive body and reference to the review pins.
The current builtin body has an ASSUMED obligation. Its result cannot
establish an individual syscall contract. The current nine-role syscalls
selection and the separate five scalar wrappers provide none of these
eight roles. The twelve-role archive supplies comparison data only.

| Candidate | RAX | Proposed successful final I64 | Additional needs |
| --- | ---: | --- | --- |
| pipe2 | 293 | 0 | whole pair lowering and ordered protected issuance |
| poll | 7 | event count | one-reader applicability and checked pollfd lowering |
| socket | 41 | descriptor | exact protocol arguments and protected issuance |
| accept | 43 | descriptor | both nulls, no output, listener loan and fresh server |
| bind | 49 | 0 | exact input address and protocol transition |
| listen | 50 | 0 | bound listener and backlog 1 |
| getsockname | 51 | 0 | disjoint address and length output, capacity and result guards |
| connect | 42 | 0 | exact endpoint loan and protocol transition |

The candidate plan sign extends I32, zero extends U32, requires native
addresses or the two null words, zero fills the remaining argument
registers and returns RAX unchanged. Word plans carry **no** pointer
permissions. The proposed errno interval is [-4095,-1]. Descriptor and
general event-count upper bounds are 2147483647. The private poll scalar
control specializes the count to one entry. Scalar checks distinguish
success, errno and out-of-domain inputs. They cannot establish a
kernel result, exclude restart access or issue an owner.

The smallest remaining provider decisions are the individual
[ADR-059](../adr/059-linux-syscall-result-domains.md) result, effect
and dispatch correspondences on these exact operands, including
non-interposition and a verified wrapper-to-primitive implementation.
Check clobbers, memory ordering, parameter adaptation, actual named
bindings and call compatibility before selecting any provider. The
current typed path rejects the proposed pointer forms and does not
project these scalar syscall numbers as ordinary wrappers. Socket and
listen need no output frame. Accept's two-null no-write case still
requires its own fact. Other socket memory, process behavior and
duplication or replacement receive no authority here.

## Conditional memory and protected storage

The [caller check](../src/server/pipe_memory.rs) uses an exact proposed
block with fresh initialized aligned locals and no competing references.
The archived first-element loan remains insufficient. The proposal
borrows the whole pair with flags 524288, checks zero before reading it,
and initializes revents again before the second poll. Only a second
count of one allows testing the input bit. Short circuits bypass output
use on errno. The complete block excludes later explicit restart calls
in this body. Whole-process exclusion remains an independent obligation.

[ADR-052](../adr/052-ownership-and-memory-model.md) supplies the two
kernel frame assumptions. Internal restart leaves the exclusive loan
live. Only a final return ends it. The checker considers 256 subsets
of possibly changed pair bytes and four subsets of revents bytes per
poll on errno. All lose output meaning. No preservation or readiness
is inferred. Proving actual foreign lowering, non-escape across the
complete process and descriptor applicability remains necessary.

The [D checker](../src/server/native_resource/affine/application_descriptor.rs)
now models a protected I32 field and acquisition identity independently
of the descriptor table. A move vacates the source. Release takes the
field before close, including on error. Unknown disposition retains
the separate quarantined debt. Abstract issuance is conditional on
independent success evidence. The real protected control uses ordinary
MCP to author, verify and publish the existing stdio selection in
disposable stores. Substitution into its fcntl path remains refused.
No raw array element or returned word initializes actual protected
storage. Integrating two protected endpoints or a new socket issuer
requires the checked provider, typed acquisition and cleanup paths.
No offset isolation, liveness or durability is inferred.

## Reproduction

Use the pinned toolchain, repository root and fresh output paths.

```sh
CARGO_PROFILE_TEST_DEBUG=0 cargo test -j2 --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- native_resource::direct_acquisition_tests:: native_resource::affine:: application_frames:: application_abi::
CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=256 CARGO_PROFILE_RELEASE_INCREMENTAL=true cargo build -j2 --locked --release --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/release/llmlang-server
python3 -Bu tools/bootstrap/check_application_abi.py "$server" /tmp/application-abi
cmp /tmp/application-abi/abi.json draft/reports/implementation-074-application-abi.json
python3 -Bu tools/bootstrap/check_application_ownership.py "$server" /tmp/application-d
cmp /tmp/application-d/ownership.json draft/reports/implementation-074-application-ownership.json
```

## Results

The release server SHA-256 was
`e5715ea5efe2f55476ba55fcee29e2228a008bdd7ea0fd20a95076a9b9b9c979`.
All 52 focused Rust tests passed. File and SQLite produced the same
evidence, SHA-256
`a41a3a28ae3091d56eedfad268334aface7de5417e04ebe7adc3cf9c55411d86`.
The previous D receipt reproduced byte for byte. Counts below are per
store.

* All eight private plans matched and all eight public attempts failed.
  The 56 altered candidate operations produced no ABI evidence. Offline
  comparison rejected six separately rehashed substitutions and one
  damaged digest per plan. The server does not import these diagnostics
  as proof. MCP rejected a missing builtin version without advancing the
  revision and independently rejected a truncated verification history.
* Only the exact whole-array proposal received the memory diagnostic.
  Fifteen edits failed, including an alias, an error-path close, a
  changed slot, incorrect count, skipped initialization, and explicit
  restart by name or number. A rehashed source substitution failed the
  offline comparison. Matching is deliberately syntax-sensitive,
  including the trailing comma in the pollfd initializer.
* Three private scalar functions yielded six verified checks and nine
  failed proof mutations. The supported stdio control published as
  `104fa5d0986ab2da68c9ef3747967657ce9662ca593c9658447d935b7e377551`
  in each disposable store. Four acquisition and two release edits
  failed through ordinary MCP. The protected exit test exercises the
  exact acquisition policy. The generic unsafe-call reader alone only
  extracts a spelling and is insufficient for this test.
