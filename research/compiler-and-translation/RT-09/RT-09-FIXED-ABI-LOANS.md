# Fixed-extent exclusive ABI loans

**Study:** `fixed-abi-loan-evidence`

The registry preserves the existing archive and model observations as
historical evidence. The criterion for deriving the complete active
caller loan remains open.

- **Research item** — RT-09 and unified package tasks U124 and U126
- **Status** — Candidate model with executable checks
- **Outcome** — Supported in the bounded layout and substitution model
- **Decision status** — Pending agreement on the canonical operand and its proof rules
- **Evidence type** — Source comparison and bounded executable model
- **Baseline** — `4338f68cf40573804b9a00b8b43bc201f1d46908` on `implement/adr-073-075`
- **Updated** — 2026-12-19

## Question and existing sources

Can the caller establish the extent, alignment and exclusivity of a fresh
fixed-size array through a single returning ABI call? Linux x86-64
`stat` and `fstat` are motivating examples. Both take the address of native
`struct stat`. The reviewed LP64 layout specifies 144 bytes and natural
alignment of 8 bytes, which this candidate requires of the caller. The
archived caller allocates an initialized `U64` array of
18 words, passes an exclusive reborrow and conditionally reads the mode
after return. The archive-to-native comparison already checks these
operations for this exact caller. [Unified plan](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/plan-adr.md#L10359) ·
[Caller and ABI comparison](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/src/server/stdio_open_probe.rs)

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) requires
the verification and native paths to share exact operands, types and provider
identities. The [layout proposal](RT-09-STRUCTURAL-TYPE-IDENTITY-LAYOUT-AND-C-ABI-PROPOSAL.md)
distinguishes source representation requirements from target layout.
[RT-36](../../formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)
separates a checked caller implication from a provider-conformance premise.
The [mutable-view experiment](RT-09-13-MUTABLE-BYTE-VIEW-PRESERVATION.md)
shows why distinct view descriptors alone supply insufficient alias evidence.

The existing `WriteBuffer<n>` path derives its byte extent from a count
parameter and forwards that parameter and the typed byte loan at the
selected occurrence. Fixed-size arrays already have an element type and a
length as owned values. ADR-049 has exclusive `WriteBlock<T,N>` views over
three specific SIMD geometries. The proposed check needs the existing
allocation and borrow semantics, with a target layout and a fixed output
requirement derived independently of the syscall's register operands.
[Dependent-call model](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/src/library/canonical_ast/dependent_call.rs) ·
[ADR-049](../../../draft/adr/049-simd-through-builtin.md)

### Alternatives for representing the extent

| Route | Evidence required | Implication for the metadata caller |
| --- | --- | --- |
| Keep the fixed extent as a requirement on a call operand | Typed fresh allocation and whole exclusive reborrow, target geometry, separate provider frame | Retains the address-only output slot and works for different unsigned element widths and lengths. |
| Extend the dynamic byte-loan calculus with a constant extent case | Typed aligned view, proof that lowering preserves its origin and alignment, constant-expression rules | Shares more of the byte-loan checker and requires a relation from the existing word array to an aligned byte region. |
| Extend the SIMD block surface to more shapes | Revised language and ABI rules, proof of layout and call-site borrow | Ties a generic foreign buffer to a wider block surface and expands ADR-049's accepted type family. |
| Treat the address as an opaque integer | Separate provenance, lifetime, extent and alignment certificates for the raw word | Retains the existing raw syscall signature at the cost of reconstructing all caller memory evidence from other sources. |

The candidate exercises the first route in derived verification data.
Surface syntax remains a separate design question. The modeled loan is
attached to an exact positional ABI operand. Raw address conversion keeps
that operand's origin and starts at byte zero. The model treats the exclusive
loan as a whole-array loan, even when the provider requires only a prefix.

## Loan model and assumptions

An origin identifies a modeled live allocation event. Each known origin in
the live-loan list comes from an independently
established fresh local allocation. An unresolved live-loan origin blocks
the claim, as does another loan from the output allocation. The model
requires all live loans to be represented in that input. A future extraction
rule would have to establish completeness, freshness, address preservation,
and that the loan remains valid from call entry through return.

Let a fresh, live, mutable, initialized, unescaped local array contain
`N > 0` unsigned scalar elements. The selected target determines element
stride `S` and natural alignment `A`, both in bytes. A writable
requirement supplies positive byte extent `B` and power-of-two alignment
`Q`. The whole-array loan follows four rules.

- The operand must name the array origin, preserve offset zero, and be a
  typed exclusive reborrow.
- `B <= N × S <= 2^63 - 1` must hold. The upper bound is a conservative
  object-size limit for the selected backend. The model uses mathematical
  integers to exclude a wrapped capacity.
- `A` must be divisible by `Q`. A natural-alignment guarantee suffices
  only when every address satisfying it also satisfies the required alignment.
- Every other live loan must have a known fresh origin distinct from the
  output. All bit patterns of the selected unsigned element types remain
  valid if the provider overwrites some bytes before reporting an error.

The prototype executes these checks directly and records the following
data. The scope plus operand identifies the occurrence. An evidence record
adds the resulting capacity and alignment to the exact query. Replay
recomputes these values against the reconstructed query and compares the
complete record.

| Data | Candidate fields and invariants |
| --- | --- |
| Exact occurrence | Caller implementation, body, and contract identities, nonnegative occurrence ordinal, ABI operand position 0 through 5, provider implementation and contract identities, raw-provider identity, Linux x86-64 LP64 target. Identities use lowercase 64-character hexadecimal strings in the model. |
| Array and loan | Allocation origin, unsigned scalar element, positive element count, live, fresh, mutable, initialized and unescaped facts, operand origin, offset zero, exclusive access, complete live-loan origin list. |
| Required geometry | Positive byte extent and power-of-two alignment. A future implementation derives this from the exact selected provider requirement and its registered target layout. |
| Evidence | Exact query plus derived capacity and natural alignment in bytes. Scope or requirement changes invalidate replay even when the computed geometry stays the same. |

The model takes those facts as typed input. The full checker would need to
derive them from the resolved caller and selected provider, keeping provider
effects separate from the caller's memory precondition.

### Archived caller occurrence extraction

The File-open comparison now extracts two caller-side candidates from
its parsed archived source. It first reuses the exact guard and call-site
correspondence check, then reads the adjacent local allocation and call
statement in each selected branch. The allocation must be a fresh mutable
local initialized by an unsigned 64-bit zero repeat, and operand 1 must
reborrow that whole local with exclusive access. The first operand cannot
mention the local, even in a nested expression. Its lifetime and lexical
non-escape are scoped to the closed allocation-to-call sequence.
[Archive checker](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/src/server/stdio_open_probe.rs) ·
[Occurrence extraction](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/src/server/stdio_open_probe/loan.rs)

The comparison checks encounter order for the four package calls. With
zero-based occurrence numbers, the metadata calls occupy 2 and 3 and each
output pointer occupies argument 1. The candidate includes the original
caller implementation and contract, its raw source SHA-256, the exact
resolved archive wrapper and required contract, the archived raw provider
and resolved platform. The source digest identifies historical bytes.
Production BodyHash and canonical typed obligation identity remain
separate. The target witness checks installed UAPI layout and Rust array
geometry before observing the same operations at O0 and O3.

| Check | Scope |
| --- | --- |
| Source sequence | The pinned archived caller supplies two adjacent allocations and calls. The extractor checks both fresh local bindings and the exact positional output borrow. |
| Output geometry | Each local has 18 unsigned words, 144 bytes, 8-byte alignment, and byte offset zero at the output operand. |
| Source mutations | At each site the extractor refuses short storage, shared access, a different binding, an interior range and an intervening alias statement. These probes exercise extraction independently of the closed-source guard comparison. |
| Still required for publication | A current canonical typed operand, completeness of live-loan evidence, exact lowering and target correspondence for the active caller, and the selected provider premises. The lexical candidates do not supply a complete caller query or any kernel conformance fact. |

The Rust source links and all Cargo commands in this study refer to
[revision `84b80f0f`](https://github.com/aivibeflow/LLMLang/tree/84b80f0f8c84d7cab75d5b187603e6373fe2abd7).
The active suite no longer includes the archived caller tests. The first
command extracts both JSON candidates. The status
`ARCHIVED_LEXICAL_CANDIDATE` scopes the record to the archive inspection. The
[recorded candidates](FIXED-ABI-LOANS-01/archive-candidates.json) came from
Rust 1.85.1 (`4eb161250`), Debian GCC 14.2.0-19 and Linux 6.18.64 x86-64.
The command preserves the test's exit status and compares the output
record byte for byte. The geometry model below exercises the independent
bounded input set.

```sh
log=$(mktemp)
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib \
  stdio_open_probe::archived_linux_open_preserves_path_errors_and_closes_rejected_owners \
  -- --exact --nocapture >"$log" &&
  sed -n 's/^RT-09 archived metadata loan candidates //p' "$log" |
  cmp - research/compiler-and-translation/RT-09/FIXED-ABI-LOANS-01/archive-candidates.json
```

```mermaid
flowchart TD
  A[Resolved local array and loan at call entrance] --> Q[Exact operand and typed query]
  B[Selected ABI target and provider output geometry] --> Q
  Q --> C[Check origin, exclusivity, extent and alignment]
  C --> D[Caller loan evidence]
  C --> E[Reject unsupported or mismatched loan]
  D --> F[Compose with scoped open provider premises]
  G[Provider frame, return domain and non-retention] --> F
  F --> H[Conditional metadata caller obligation]
```

This candidate flow uses the same source facts and ABI operands for checking
and native lowering. It leaves provider conformance open until there is
separate evidence and authorization for the exact Linux call.

### Typed local origin and address candidate

The [test-only caller adapter](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/src/library/canonical_ast/fixed_abi_loan/caller.rs)
uses the two adjacent allocations and calls from the complete parsed File-open
body. It resolves the archived x86-64 Linux syscall wrappers and their raw
builtin call edges independently of the lexical match. For each local it
constructs the canonical `[U64; 18]` declaration and an exclusive operand
with byte offset zero. The geometric check receives the exact syscall and
raw requirement, plus an explicitly supplied disjoint ambient loan list.
The proof probe checks this list as an input. It leaves derivation of the
complete ambient list in the active caller open.

The address plan emits one mutable borrow of the typed whole array. The
separate syntax checker follows casts from `usize` through `*mut u8` and
`*mut [u64; 18]` back to the same local binding. It rejects a shared pointer,
a cast to a same-size array with a different element type, a different local,
and a shifted base. Caller mutations also cover short storage, intervening
aliases, unknown and overlapping ambient origins, and a stale raw requirement.
These tests exercise the origin and geometry branch in the diagram above.
The address check covers the candidate expression. Whole-caller executable
correspondence, non-retention, and the provider's write frame remain open.

The [shared address projection](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/src/library/canonical_ast/fixed_abi_loan/address.rs)
now supplies the operand and base address to the metadata candidate. It
works with initialized whole arrays of `U8`, `U16`, `U32` and `U64` under
the Linux x86-64 layout. Tests preserve the natural size and alignment of
each element type, refuse insufficient geometry or changed target, and
reject a shared borrow or a nonzero offset. The original `stat` and
`fstat` controls run through the shared projection.

### Protected page boundary witness

The same [native witness](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/src/server/stdio_open_probe.rs)
places the aligned 144-byte region directly before a protected page.
Both metadata wrappers return zero at that boundary, produce the mode
reported by independent host metadata, and preserve the canary before
the region. Advancing the address by eight bytes leaves the last word
inaccessible. Each call returns `-EFAULT`, and the caller discards the
entire output. The error case is outside the modeled loan precondition
and the witness leaves the extent of a partial write unspecified.

Both the archived native path and the restamped raw-wrapper comparison
passed these conditions at O0 and O3 with Rust 1.85.1 (`4eb161250`),
Debian GCC 14.2.0-19 and Linux 6.18.64 x86-64. The two native paths use
the same witness and each has its own exact wrapper and raw provider.
These observations cover the host copy boundary. A production caller
still needs the exact typed live loan, and the provider effect remains
a separate premise in the diagram above.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  archived_linux_open_preserves_path_errors_and_closes_rejected_owners
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  all_shipped_syscall_consumers_agree_with_the_registered_boundaries
```

## Bounded check and reproduction

The [typed Rust candidate](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/src/library/canonical_ast/fixed_abi_loan.rs)
checks the canonical declaration and array-literal nodes, a
caller-supplied allocation origin and an exclusive whole-array
operand at offset zero. The complete list of other live loan origins
occupies the caller observation box in the diagram above. Freshness,
the live interval, non-escape and observation completeness still
need a caller derivation.

The archive test resolves the pinned `syscalls.stat`,
`syscalls.fstat` and `builtin.syscall` rows, matches their
original call requirements and parses the fixed syscall tails.
Both operand 1 checks produce 144 bytes and alignment 8. Additional
tests normalize the canonical `U64[18]` declaration and reject
changed geometry, operand provenance, a stale retained requirement,
and unresolved or overlapping loans. Kernel effects and active
admission remain outside the checking scope.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/library/Cargo.toml \
  --lib canonical_ast::fixed_abi_loan::tests
```

The [executable checker](FIXED-ABI-LOANS-01/check.py) uses fixed target
integer geometry. An independent oracle builds matching C array types with
Python `ctypes`, tests writable byte-set containment, and enumerates all
array-aligned base residues modulo the maximum of the actual and required
alignments. The enumeration is complete for these two power-of-two
alignments. Inputs are 4 scalar widths, 6 array lengths, 21 required
extents, and 5 required alignments, expanded deterministically with the
required alignment varying fastest within each width. The oracle checks the
geometry part of the prototype. The non-geometric mutations check rejection
and evidence replay separately. The scope identities in the executable
fixture are synthetic.

The recorded tool and environment were CPython 3.12.14 on Linux x86-64 LP64.
The fixture uses the interpreter's C array layout and Python standard library.
Reproduce from the repository root. Exit status 0 and byte-identical JSON are
the recorded result. The [machine-readable record](FIXED-ABI-LOANS-01/results.json)
contains the input dimensions and one outcome bit per case. A set bit
denotes an accepted case. The compact table exposes the useful comparison
directly.

```sh
python3 -B research/compiler-and-translation/RT-09/FIXED-ABI-LOANS-01/check.py |
  cmp - research/compiler-and-translation/RT-09/FIXED-ABI-LOANS-01/results.json
```

## Results

| Claim | Evidence class | Result and limits |
| --- | --- | --- |
| C-01 Geometry corresponds to the independent oracle | Bounded model result | All 2,520 cases agree. Accepted counts are 20 for U8, 60 for U16, 129 for U32 and 232 for U64 out of 630 cases each. |
| C-02 Incompatible input and stale evidence are rejected | Negative model observations | 19 query mutations and 12 replay mutations refuse. These include an undersized destination, misalignment, unknown allocation origin, an overlapping loan, and a changed raw-provider pin. |
| C-03 The metadata example has sufficient space and alignment within the model | Model result | The 18-word U64 local array provides 144 bytes with 8-byte alignment. Scope, ownership, layout and lowering correspondence still need to be established for an ordinary call. |
| C-04 Exact provider behavior is a premise of the caller theorem | Open premise | The model derives no syscall write frame, return status or non-retention claim. See the pinned Linux and UAPI sources in the [archived comparison](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/plan-adr.md#L10359). |

## Limitations and decision boundary

The result supports modeling geometry as a property of the typed operand
and selected target. It covers a fresh local unsigned array and one
returning call. Aliases crossing control flow, escaping or concurrent
access, reborrows of interior ranges, and other targets require evidence
beyond this study. Candidate premises include correct extraction of the
exact SPG call, source-to-VIR and native correspondence, natural target
layout, complete active-loan state, and stable pointer origin. The prototype
checker and host C oracle are used for comparison only. A production checker
and its trust policy are separate decisions.

The first integration step is a derived typed evidence record for one local
array loan. Recheck the typed operand and target layout at lowering, and
replay the obligation against the exact selected call. Before admitting
`stat` or `fstat`, prove or explicitly authorize the selected provider's
write footprint, return domain, non-retention, and successful output
postcondition for the mode field. A zero return enables the mode read
when the selected layout places the field in the caller's observed word
and the provider populates it. Any error discards the metadata, including
the possibility of a partial copy inside the loan.
Continue to reject publication until these caller and provider requirements
are represented and checked. An inability to prove pointer preservation or
completeness of live-loan state would require changing the candidate
extraction or restricting its scope.

## Traceability and review

The application is the [archived Linux file opening boundary](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/plan-adr.md#L10359),
within U124 and U126. The source inspection and comparison point to the
owned verification architecture required by [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

Quality review for this study records traceable inputs (Q1), reproducible
method and results (Q2), scoped claim classes (Q3), negative controls (Q4)
and explicit pending decisions (Q5). The C oracle is an alternate bounded
derivation on the same geometry inputs. Independent review of the future
SPG extraction and ABI correspondence remains pending.
