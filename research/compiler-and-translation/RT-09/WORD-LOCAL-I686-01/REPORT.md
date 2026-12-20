# RT-09 — Detached i686 word-local replay

**Study:** `target-word-abi-replay`
**Criterion:** `c1`

[ADR-080](../../../../draft/adr/080-target-abi-word-integers.md) requires
`IWord` and `UWord` widths to come from the selected ABI. A previous
development comparison compiled the explicit Rust `i32` and `u32`
representations on an x86-64 host. That checked the returned values but
left open whether the same emitted items cross-compile into and execute
as a 32-bit target artifact. This experiment follows the distinction
between type identity and selected layout in the
[RT-09 layout proposal](../RT-09-STRUCTURAL-TYPE-IDENTITY-LAYOUT-AND-C-ABI-PROPOSAL.md).

## Subject and observation boundary

The test-only projection takes a parameterless named function with one
word local initialized by an explicit conversion from a fixed-width
literal. It returns the same binding through an explicit conversion to
`I64` or `U64`. The
[emitter test](../../../../draft/src/library/target_word/leaf.rs)
checks the exact retained type, profile, conversion sites and replay
receipt before printing each Rust item. Of its 16 successful projected
cases across 32 and 64 bits, the runner selects the five receipts with
`linux-i686-sysv` version 1 and word width 32. The remaining 11 emitted
items are outside this target run. The original unit test separately
refuses six out-of-range literals for that ABI.

The [runner](replay.py) hashes the five ordered receipt-and-item records
and checks their exact source shapes, word identities, sizes and
alignments. The Rust driver uses the emitted functions verbatim except
for a distinct function name per case. Its expected results are the five
source literals. It checks Rust `usize` and `u64` target sizes before
checking each return. GNU Binutils assembles an entry point and statically
links it with the cross-compiled Rust object. The artifact is little-endian
ELF32 for EM_386 with no dynamic loader.

```mermaid
flowchart LR
    Emit["Exact typed leaf unit-test log"] --> Rows["Five i686 ABI v1 receipts and emitted items"]
    Rows --> Rust["Rust 1.85.1 cross-build at O0 and O3"]
    Rust --> ELF["Static ELF32 i386 witness"]
    ELF --> Host["Host launch observed separately"]
    ELF --> Guest["Unicorn x86-32 CPU and bounded exit hook"]
    Oracle["Source literals and two Rust size checks"] --> Guest
```

The host attempts to launch each static file directly. The guest execution
loads the ELF program segments in Unicorn with their declared read, write
and execute permissions, provides a stack, and observes only the single
exit interrupt from the private entry point. The guest has a one-second
timeout and a 20,000-instruction limit. This model tests the selected
machine instructions and test-entry convention. It has no Linux kernel
or general userspace environment.

## Results

| Artifact | Direct host launch | Unicorn 2.1.2 x86-32 |
| --- | --- | --- |
| O0 ELF32 | Refused with `ENOEXEC` | Exit 0 after all five result comparisons and both size checks |
| O3 ELF32 | Refused with `ENOEXEC` | Exit 0 after all five result comparisons and both size checks |

The observed endpoints are signed `−2,147,483,648`, `0`, and
`2,147,483,647`, and unsigned `0` and `4,294,967,295`. The
[machine-readable record](observed.json) includes the ordered corpus and
source fingerprints, GNU Binutils 2.44 and Rust 1.85.1 flags, i686
`libcore` and Unicorn fingerprints, and separate outcomes for the two
execution modes. Commands use relative build filenames and tool roles
to preserve the record across workspace locations. Two fresh builds
on the same host produced identical fingerprints for both artifact
profiles. A changed emitted value with the original receipt failed
before compilation. There are two categorical profile outcomes and no
performance measurements.

A 32-bit C layout check or an x86-64 run of explicitly sized Rust cannot
observe instructions in the i686 artifact. A native i686 launch would
observe the actual host kernel and loader, which was unavailable on the
recorded host. Emulation supplies a bounded execution check in that
case. O3 may simplify the constant bodies, so the comparison is of
returned values and size facts rather than an instruction-count claim.
These observations leave ordinary named-source recovery, SPG admission,
cross-target publication and verification, general calling conventions,
and native i686 execution open. No new dependency is required for the
compiler, its ordinary verification path, or CI.

## Reproduce

Use a checkout containing
[`target_word::leaf`](../../../../draft/src/library/target_word/leaf.rs),
an existing library unit-test binary built from that source, the pinned
Rust 1.85.1 compiler and its installed `i686-unknown-linux-gnu` sysroot.
Use Python 3.12, GNU Binutils `as` and `ld`, and the Linux Unicorn
2.1.2 distribution unpacked in the explicitly chosen Python module
directory. The runner does not install these optional tools. It writes
build outputs in a temporary directory and retains only the JSON on
stdout.

Set `library_test`, `rustc`, `unicorn_dir`, `assembler`, and
`linker` to the corresponding paths on your machine. From the checkout
root, run:

```sh
study=research/compiler-and-translation/RT-09/WORD-LOCAL-I686-01
"$library_test" --exact target_word::leaf::tests::emit_checked_endpoint_cases \
  --nocapture --test-threads=1 > unit.log
python3 -B "$study/replay.py" --unit-test-log unit.log --rustc "$rustc" \
  --unicorn-dir "$unicorn_dir" --assembler "$assembler" --linker "$linker" \
  > observed.json
```

The checked receipt digest pins the detached revision of the emitter
even when the `unit.log` test harness summary or paths differ.
The recorded emitter and profile sources have SHA-256
`3a633ba71fef48e1df94702310cabea86583a65922610dcb0b75c491fd39786e`
and `d05f9fce2c849fa444aa62549ad6474a45871a8583ab76ec4ff554444f655703`,
respectively. The recorded direct-host result is specific to the host
that produced the record. Hosted Mermaid rendering was not checked.

## Ordinary signature identity follow-up

The ordinary unified `2.5.8.1.1` signature carrier retains `IWord`
and `UWord` as distinct names. The
[server's `put_interface`](../../../../draft/src/server/changes.rs)
stages canonical prototype text. The
[signature hash](../../../../draft/src/library/signature.rs) binds that
text, the language version and the language registry. In a frozen
daemon, raw and inline `inspect_spg` showed distinct hashes for the
signed, unsigned, fixed `I64`, fixed `U64`, and `USize` prototypes.
Cold Protobuf save/load of an unstamped signature-only package
reproduced all five hashes and kept the two mixed word signatures
distinct. Its `FUNCTIONS` and `VERSIONS` tables were empty.
[Exact hashes and retained controls](signature-carrier-observed.json)

```mermaid
flowchart LR
    Interface["Ordinary put_interface"] --> Signature["Named prototype and signature hash"]
    Signature --> Wire["Cold FUNCTIONSIGNATURES records"]
    Body["Ordinary word body"] --> Gate["Current fixed-width body projection refuses"]
    Body -. "Coordinated follow-up" .-> Typed["Named word type and explicit conversions"]
    ABI["Selected ABI ID, version and word width"] --> Checked["Target proof and native projection"]
    Typed --> Checked
```

Under the recorded manifest, `(value: IWord) -> IWord` has hash
`81a0a8d3f64a21695872403d39be06ae6fab5f4412b21831e5a71eeb945b91b2`
and `(value: UWord) -> UWord` has hash
`d71f549ec7e3fc42a48c96ad25ef5a915885527f63b0ac48c0ea08ea0072eb64`.
Hash replay under another edition and unsigned text under the signed
hash were refused. The same server refused unified `2.5.9.1.1`
workspace creation because that edition has no unified adoption
decision. A word result, word parameter and a word local in a
fixed-result function were all refused without staging a function or
advancing the workspace revision.

To replay signature identity, create a unified `2.5.8.1.1` workspace,
retain an empty-rule contract, and apply one `put_interface` per
recorded prototype with that public contract. Inspect the exact
interface keys in raw and inline modes and check their signature
hashes and text. At the library boundary, stage the recorded
prototypes with `parse_function_signature` and
`Package::stage_function_signature` under the retained manifest.
Use `save` and `load` on an unstamped package, and verify each
recovered row with `resolve_function_signature`. Mutate the
language edition or switch the signed prototype's text to its
unsigned counterpart while retaining the original hash. Both checks
must refuse. The binary probe used Rust 1.85.1.

### Coordinated body and verification scope

A narrow first ordinary body can keep a fixed result, introduce
one immutable named word local through an explicit proof conversion,
and explicitly widen that local on return. The
[canonical AST](../../../../draft/src/library/canonical_ast.rs)
needs to retain the word identity apart from its fixed scalar types.
Its current integer conversion nodes have fixed-width endpoints.
Adding target-aware endpoints or a dedicated additive body node
requires the ordinary authoring and
[named replay](../../../../draft/src/library/named_function_text.rs)
paths to reconstruct the same named body and conversion policy.
Existing signature wire fields suffice. Establish any new canonical
body encoding with its reader while retaining existing preimages.

Resolve the exact [ABI registry](../../../../draft/src/library/structure_layout/abi_profile.rs)
only for target-dependent validation and emission. Check that the
literal fits the selected word range and that the whole word range
fits the return type. Bind the checked facts and native projection
to the exact named body, signature, ABI identity and version, and
declared width. Require independent numeric controls, stale-width
and stale-body refusals, cold named replay, and selected O0/O3 native
correspondence through ordinary proof and artifact checks. The
signature-carrier observation leaves these body and runtime gates open.
