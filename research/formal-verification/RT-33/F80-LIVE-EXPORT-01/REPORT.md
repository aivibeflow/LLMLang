# RT-33 · Live F80 sign-copy export

**F80-LIVE-EXPORT-01** contributes conditional evidence to
`optimization-preservation/c2` (open). The study stays partial. The earlier
checked-add result for c1 is unchanged. No product or admission decision.

The [protocol](protocol.json) was published and read back on
`work-1098-optimization-dec25` at `216f61d8e8153e3a56ac4d1112612e200153ef77`
before capture, based on #1098 `1233bb1dc2c38873df7735e62ec8f39e9300a982`.
The shared branch has not incorporated that registration as of measurement.
Preserve both commits. This local extension of the
[archived decoder](../F80-OPTIMIZED-BYTE-DECODER-01/REPORT.md) asks whether
the actual optimized export still has the modeled behavior. Signed zeros
are numerically equal but copying the wrong sign changes the returned bits.

## What was observed

[Capture](capture.py) runs the maintained
[`check_f80_copysign`](../../../../draft/build/server/tests/f80_copysign_target.py)
through the ordinary server using the [prior driver](../F80-COPYSIGN-CORRESPONDENCE-01/check.py).
It replaces the native observer only. The retired operation was refused,
both reference verification roles passed and the reference committed.
The mutant commit failed both body checks (wrong sign and wrong significand).
The builds report `unchecked`. No negative body was linked.

```mermaid
flowchart LR
    A[LLMLang body and contract] --> B[Published SPG binding]
    B --> C[build_package O0 and O3]
    C --> D[Generated Rust and rlib]
    D --> E[Linked observer]
    E --> F[Live address and bytes]
    E --> G[Executable segment and symbol]
    F --> H[Matched span in Lean]
    G --> H
    E --> I[Raw output comparison]
    J[Independent bit 79 oracle] --> I
    K[Source word model] --> H
```

The two comparisons share the same export. Edges before the comparisons
represent observed provenance. The source model remains a trusted translation.

* The [archive](raw.tar.xz) contains the ordinary requests and replies for
  both builds, authoring and verification projections, solver wires, SPG
  tables, generated Rust, compiler arguments, probes, outputs, O3 library,
  complete O3 reader and its mapping log. See the [receipt](receipt.json)
  for individual SHA-256 identities. The published snapshot is
  `9b34916a2483ca0fa05be7cbae6a6583641ebed622e2628d901d701f4df55cba`.
  The stored implementation `d7eb7986f85cc8dc85bdbf15c9709595bb553b520036f108d3ea7e55158b013a`
  is the suffix of the selected export. The audit joins the binding,
  signature, public and provided contracts, exact stored and authored body,
  build requests, export and probe. Both levels received the same Rust text.
* The O3 probe reads its function pointer through Linux procfs before
  processing the inputs. The mapping's file offset plus the pointer's
  displacement equals the ELF executable segment offset plus the symbol's
  displacement, **40,304 bytes**. All 72 bytes agree with the archived
  projection and live read. A supplementary same-host [relink](relink.sh)
  rebuilt the complete reader byte for byte (SHA-256
  `f180e0dd1d2cbe1cd0fe5cb202c121361e2dea573e57ddf6061247d66e62c6f6`).
  The intermediate rlib differed even after path remapping (rebuild
  `631eb4377851eb08d61425c07023a52315e0cf4b6fb291eed968a3fca2982789`
  versus archived `140f10d0edc114062438be5c814b496b8ccf44726ca95d1fdd2148910caf7c21`).
  The cause remains unresolved. The relink is diagnostic only.
* The [audit](audit.py) independently constructs the ordered input bytes
  and checks them against the probe driver's generator. It replaces bit 79
  of each magnitude with the donor bit. **0/131,472 mismatches at each
  level** across 32,768 exponents × four sign pairs and 20 × 20 boundary
  pairs. The latter include both zeros, subnormals, infinities and signaling
  and quiet NaNs with payloads. Counts are ordered cases including overlaps.
  No conversion through host floating point or noncanonical native input.
  These deterministic comparisons do not estimate a population error rate.

## Proof and controls

The audit inserts the mapped list into the [Lean profile](Profile.lean.in)
after the [word proof](../F80-COPYSIGN-CORRESPONDENCE-01/LoadedCopysign.lean).
Lean checks the exact fixed opcode, operand and store sequence and reduces
four little-endian immediate fields from the list. The two conditional moves
select the merged words or constructor fallback. The kernel checks equality
to the modeled constructor for arbitrary magnitude words and donor header,
then sign copying for every canonical magnitude. Donor payload is absent
under this read model. The reference uses propext, Classical.choice and
Quot.sound. The negative compilation fails specifically at reflexivity.
Separate successful concrete Lean examples show why it must fail.

| Data-only change | Returned-word policy | Ordered memory policy | Restricted Lean profile and equality |
| --- | --- | --- | --- |
| Clear donor mask bit 15 | Exact bits reject +0 instead of −0 for (+0, −0). Numeric zero equality misses it. | Same accesses pass. | Recognized but equality fails. |
| Exchange final stores | Disjoint completed stores give identical words. | Decoder rejects the reversed trace. | Profile refuses. |
| Drop header store | Header remains caller data. Output alone can miss this if initialized correctly. | Decoder rejects the missing write. | Profile refuses. |

Only the sign-loss row uses a concrete output witness. Store output
consequences follow from disjoint offsets, without executing changed code.
The audit also rejects stale binding, omitted, duplicated and reversed build
records and checks the recomputed verdict against the committed receipt.
The three adverse byte cases are never installed or executed natively.

## Reproduction and limits

Use Linux x86-64, CPython 3.12.14, GNU readelf 2.44 and Lean 4.36.0
(`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`). The offline check reads
the archive as data. Fresh capture also needs Rust 1.85.1 via rustup,
the locked server dependencies, Z3 4.13.3 and readable self procfs.
Actual tool executable hashes are in ordinary.json. Run at repository root
with the indicated tools on PATH.

```sh
set -eu
d=research/formal-verification/RT-33/F80-LIVE-EXPORT-01
out=$(mktemp -d)
python3 -B "$d/audit.py" "$(command -v lean)" > "$out/replay.json"
cmp "$out/replay.json" "$d/receipt.json"
sh "$d/relink.sh"  # optional same-host diagnostic
cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
timeout 300 python3 -B "$d/capture.py" "$out/fresh"
python3 -B "$d/audit.py" "$(command -v lean)" "$out/fresh" > "$out/fresh.json"
```

Fresh IDs, paths, addresses, solver transport and file hashes may vary.
The proof inputs and output words must satisfy the same checks. The archive
omits the O0 reader and library. The measured graph is the stored package
graph, without intermediate optimizer graphs. Trust remains in server
resolution, the compiler capture wrapper, driver and input transport,
source and constructor interpretation, Rust layout and calling convention,
Linux mapping and symbol tools, the restricted instruction semantics and
Lean kernel. Reading a function pointer does not trace each dynamic call.
The model assumes disjoint buffers and the earlier register assignments.
It proves no general ISA, loader, trap or ordered external effect theorem.

The [RT-13 workflow](../../../../.github/workflows/rt13-optimization-research-replay.yml)
does not select these paths. No hosted proof was observed. Next run the
offline commands in an authorized hosted job and bind the actual caller
and generated graph to a checked operational semantics, including the
[ordered read cases](../../../compiler-and-translation/RT-13/RT-13-PRODUCTION-READ-OCCURRENCE-SLICES.md).
These are research questions only. No per-image production check is proposed.
