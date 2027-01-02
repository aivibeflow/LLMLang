# Required C-string and callback leaves without managed verifier discovery

- **Registry studies** `vcg-10-migration/c5` and the missing exact provider part of `conditional-proof-authority/c2`.
- **Experiment** `VCG-REQUIRED-FFI-LEAVES-01`.
- **Baseline** `baec4d49a0e241d896e93f73ed8f31bf38046674`.
- **Preregistration** `ced938c5`. [Frozen protocol](VCG-REQUIRED-FFI-LEAVES-01/protocol.json)
- **Evidence** Matched ordinary verification, publication, build and ABI runtime observations through maintained scenario calls.
- **Decision status** Exploratory. Both broader criteria remain open.

## Objective and scope

The [migration review](RT-33-VCG-MIGRATION-EVIDENCE-REVIEW.md)
identified gaps in the mandatory ABI group's remaining
callbacks and ownership cases. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
requires retaining admission and evidence strength while
qualifying alternatives to the managed tools. The present
experiment selects three exact calls already reached by
`exercise_abi`: borrowed C strings, owned C strings and C callbacks.
The [earlier two-edge comparison](../RT-32/RT-32-TWO-EDGE-PREMISE-AUTHORITY.md)
gives competing local authority policies. Here the maintained
ordinary owned-wrapper route supplies a distinct exact
missing-provider condition on a real publication request.

The [runner](VCG-REQUIRED-FFI-LEAVES-01/check.py) pins the
source of the mandatory selector, fixture helpers, imported
builtin tree and already-built Toolchain. Each arm starts
a fresh disposable catalog and runs the selected maintained
scenario without changing its assertions. The restricted
arm provides a native allowlist, pinned Rust and Z3.
The control adds explicit Boogie and .NET discovery.
Exec tracing checks which tools actually start in the
instrumented process tree. The original authoring inputs,
runtime timeouts and ordinary acceptance decisions are
preserved. Disposable probes do not write core dump files. The runner associates direct executable runs
with the emitted build reply and retains the independently
compiled C and Rust consumers by their fixture names.

```mermaid
flowchart LR
    C["ABI selector in required CI"] --> S["Three maintained scenario calls"]
    S --> N["Native-only discovery"]
    S --> M["Boogie and .NET discoverable"]
    N --> G["Ordinary verification and commit"]
    M --> G
    G --> P["Retained rule identities or refusal"]
    G --> B["Build and independent runtime consumers"]
    P --> A["Check per-role and terminal outcomes"]
    B --> A
```

## Evidence and independent expectations

For borrowing, the independent predicate accepts a byte
sequence precisely when it contains one NUL and that NUL
ends the sequence. The exact positive bytes include high
byte 255 and an empty string represented by a single NUL.
A zero-length slice, a missing terminator and a slice with
an embedded NUL all fail. The retained application checks
these cases through the native conversion. The owner-move
and owner-mutation controls reach the ordinary Rust build
boundary and produce E0505 and E0502. Their ordinary source
packages committed before build. Neither control produced
an executable for the runtime check.

For ownership, a 1,036-byte NUL-free input needs one
additional terminator byte. The embedded-zero case pins
the first NUL at index 33. Both optimized and unoptimized
ordinary artifacts pass the independently compiled Rust
transfer harness. That harness checks matching addresses
and allocation counts for its exact allocation model.
The deliberate allocator refusal requests 17,391 bytes
for the 17,390-byte input. For each optimization mode the
bad-index and bad-terminator probes exit 101 with their
expected runtime guard diagnostics. The package and
independent standard-library allocation-refusal probes both
report signal exit −6 under the fixture's selective allocator.
These eight native negative probes are separate from the
ordinary proof-gate refusals.

The owned wrapper's positive preview retains the
`builtin__trap` assumption. The `first_byte` and
`appends_bytes_within_capacity` rules each show verified body,
public and call roles. Both wrapper roles record the same
two provider implementation and rule identifiers. The
independent audit checks that each provider implementation
matches its corresponding verified body rule. When the
selected first-byte provider lacks the exact body proof,
both wrapper roles report the missing required evidence
and commit returns `VerificationFailed` with report
`UNSUPPORTED`. Eight other ordinary refutation controls
return `VerificationFailed` with report `UNKNOWN`.
The ordinary reports do not expose a competing authority
policy or an issuer withdrawal action.

For callbacks, left-to-right evaluation of the two
argument expressions updates the state to 1 then 12.
The selected subtraction returns −11. With a null
callback the state still reaches 12 and the function
returns −77. The forwarded callback returns 44.
The owned buffer example returns the pointer two bytes
after the payload origin and reaches `xZB!y`, then
`xZB?y` after the consumer writes via the returned pointer.
The C fixture checks these ordinary ABI observations.
Its second consumer compiles the adapter under Microsoft
default ABI flags while declaring the relevant function
types and entries explicitly System V. Both consumers
succeed at both optimization levels. The preview retains
two `c_import` and seven `unsafe_source` assumption rows.
The zero call counts on the latter rows refer to source
boundary observations and do not remove those assumptions.

## Results

Each row gives one call of the selected fixture in either
arm. Both hash-seed repetitions retain identical receipts
per arm. The two arms' ordinary and runtime results agree.
Publication counts include intentionally committed input
packages later rejected by a distinct build stage.

| Required ABI call | Publications | Ordinary refusals | Native terminal observations |
| --- | ---: | --- | --- |
| Borrowed C string | 3 | 2 build failures | 1 successful application |
| Owned C string | 1 | 9 verification or publication refusals | 2 successful transfer probes and 8 expected guard or allocator refusals |
| C callbacks | 2 | 7 authoring and 1 build refusal | 4 successful independently compiled C consumers |

No traced invocation requested Boogie, .NET, Java or Why3
in either arm. Successful build replies record their
artifact status as `unchecked` despite the distinct
ordinary acceptance and runtime observations. The report
therefore qualifies the selected source checks and tested
outputs. The ordinary positive receipt is not an
independently certified compilation for an arbitrary caller.

| Criterion area | New evidence | Remaining scope |
| --- | --- | --- |
| c5 required ABI workload | Three exact maintained callsites exercise their ordinary policies with native tool discovery. | Whole ABI and mandatory job parity, plus a clean locked server build and installation, remain open. |
| c2 exact withheld premise | The exact positive wrapper roles record both provider rules, while the otherwise requested wrapper closes neither role if the first-byte provider has no exact body proof. | Genuine ordinary authority rotation/revocation and competing deployed policies remain open. |

## Reproduction and review

Use CPython 3.12.14, Linux x86-64, the pinned server,
Rust 1.85.1, Z3 4.13.3 and strace 6.13. The managed
control pins Boogie 3.5.5 and .NET 8.0.419. The archived
[raw receipts](VCG-REQUIRED-FFI-LEAVES-01/raw) retain
rule identities, RPC outcomes, native exit classes, and
the actual execution roles. The [audit](VCG-REQUIRED-FFI-LEAVES-01/audit.py)
derives the expected fixture values independently and
recomputes the [summary](VCG-REQUIRED-FFI-LEAVES-01/summary.json).
The probes' guarded inputs and aggregate exits constrain the
claim. Separate assembly correspondence, unobserved runtime
states and hosted CI are outside the scope. The categorical
table and dependency diagram describe the observations without
a timing chart. Hosted diagram rendering and human review
remain unmeasured.

```sh
study=research/formal-verification/RT-33/VCG-REQUIRED-FFI-LEAVES-01
out=$(mktemp -d)
for seed in 37 91; do
  for case in borrowed_c_str owned_c_string c_callbacks; do
    for arm in restricted managed; do
      PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --case "$case" --arm "$arm" \
        "$PWD" "$LLMLANG_SERVER" "$Z3" "$RUSTC" "$STRACE" "$BOOGIE" "$DOTNET" \
        > "$out/$case-$arm-$seed.json" || exit 1
    done
  done
done
python3 -B "$study/audit.py" "$out" | cmp - "$study/summary.json"
```
