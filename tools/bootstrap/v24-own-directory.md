# Rebuild the bound v24 compiler from its package directory

The [data-only verifier overlay](v24_package_data_abi.patch) now runs the
actual v24 package directory on each measured compiler. It uses the same
ELF for the 32 individual module projections, the three support
projections, and all 41 example process contracts. The verifier reads
the directory result separately and compares it with the complete
independently projected module set.

    LLMLANG_BOOTSTRAP_DEPENDENCIES="$run_root/v24-input" \
      "$stage_compiler" "$run_root/v24-input/bootstrap_scalar" > "$output"

The command accepts the frozen x86-64/Linux binding of the checked-in
v24 package. The dependency root defaults to the package's parent when
the environment variable is absent. The host transport reads bounded
files, frames raw bytes, and supplies SHA-256. The linked authored SPG
exporter validates the bundle and selects the exact 32 implementation,
contract, and signature rows in deterministic order. The shared
authored frame function admits and lowers each selected row. It also
serves the existing stdin commands. Missing or changed files, rows,
indices, bindings and dependencies fail before any Rust is written.

The authored scanner re-emits the auxiliary compiler modules from
their authenticated source inputs. This includes the three support
definitions, three example projectors, the exporter and selected-row
admission. The host assembly retains static ABI, I/O and source
descriptors. Its Rust prefix is carried as immutable byte data so that
the emitted compiler can reconstruct the same complete source without
consulting a previous compiler file. Rust for the compiler definitions
comes from the live projection calls.

The second measured compiler links the first compiler's raw directory
output. The final witness links the second compiler's output. The
[unified receipt checker](v24_unified_receipt.py) verifies both link
relationships, all four invocation identities, and whole-Rust parity.
The existing example routes and the checks on upstream measured
front-end route-gate lineage remain part of the same proof.

Run the [unified phase command](v24-clean-gate.md) with the updated
overlay. Passing `--replay` uses the recorded live source and explicitly
labels the result diagnostic. A cold claim still requires the enclosing
live provenance and the cold closure receipt.

## Recorded replay result

All four measured directory invocations emitted identical Rust
(SHA-256 `08fce6117d4606bba5b02c5cfa0ee8066a7d7c686572e9ef827d49f0d76aa254`).
Both Pass 2 rustc inputs matched Pass 1's actual stdout byte for byte.
Both witness inputs matched Pass 2's stdout. The unified receipt
SHA-256 is `c0de85f1ab78af27da9687aaba183ae6012f25babc355d13794b8108b53185a8`.

The same four compiler identities produced 164 matching example
observations. The 24 malformed directory controls and the separate
test that removes only the bound entry row all returned 1 with empty
stdout and stderr. The receipt checker rejected a deliberately mixed
directory compiler identity. The 64 existing bootstrap, ABI, and
gate tests passed.
