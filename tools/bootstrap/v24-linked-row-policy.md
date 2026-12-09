# Link the authored selected-row provider into v24 package dispatch

This records the limited proof at 99cede737a0b252d16d69b24bc96c360c88d66ad.
The current runner and exporter inputs are described in the
[complete package proof](v24-complete-package.md).

This composition uses the provider published at
e8ce710bd2a871442eaec8d2fbeb13df38b8bcad and the authored full-lowerer
lexer at 0a7c2be794d52a2c090846292635f5bbfad04388. The package is the
checked-in v24 package at 37f892bddf5784d157f67dae25dbc2eda120424a.
The maintained reader verifies that package and its three pinned
dependency snapshots. It emits the exact ordered set of 32 selected
records. The reader still performs SPG snapshot lookup, row selection
and framing. Its executable was built by Stage 0.

The provider is regenerated from the published authored body by the
captured authored rewriters at O0 and O3. The package command frames raw
argv, hashes the exact stdin bytes with the pinned host SHA-256 operation,
and passes that envelope to the regenerated policy. The provider accepts
the actual x86-64/Linux entry and the platform-independent full lowerer
as published. For the entry, the compiler's authored scanner emits the
definition from the admitted body. For the full lowerer, the measured
compiler calls the published authored lexer through a byte-vector
adapter. The existing field-scanner route is preserved.

Preparation uses the pinned Stage 0 ABI oracle for Rust ABI headers and
host linkage support. It removes all 32 active package definitions from
the oracle and independently regenerates them with the authored scanner
and full lexer. The compiler retains the separate package-launch
extension, scanner and regenerated provider as explicit support inputs.
The host supplies process argv and SHA-256 transport. The receipt keeps
those inputs separate from the definitions emitted by the measured
package command.

The public package command attempts all 32 rows in two measured passes.
This provider admits two rows and the existing field route supplies a
third. Each pass relinks those emitted definitions. The other 29
definitions remain authored preparation inputs. This is a partial
package projection receipt. It neither qualifies the strict complete
package gate nor establishes Stage 2.

## Reproduce

The checkout contains the three pinned source commits and the package
dispatch harness. POLICY is the published standalone row-policy proof
directory, including its receipt and rewriter-O0 and rewriter-O3. BUNDLE
is the exact package directory set. ORACLE is seed-v24.rs from the
[v24 own-package proof](v24-own-package.md).

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_link_row_policy \
      --checkout "$checkout" --bundle "$bundle" --reader "$reader" \
      --policy "$policy" --policy-sha256 "$policy_sha256" --oracle "$oracle" \
      --rustc "$rustc" --linker "$linker" --output "$output"

The runner checks missing-policy linkage, wrong pins, wrong dependency
order, stale row content, wrong platform and truncation. Both passes use
the same authenticated inputs. Complete assembled Rust, emitted target
definitions and legacy runtime outcomes must match at both optimization
levels.

## Recorded result

Each of the four measured passes emitted and relinked the bound entry,
full lowerer and field scanner. Each refused the other 29 package requests
and 12 malformed or stale inputs silently. The policy regenerated in
each pass. Omitting it or any of the three emitted definitions failed
linkage at both optimization levels. Both linked witnesses matched the
27 runtime cases, including 22 semantic frames. The 15 shared tests
passed.

- Ordered frame set SHA-256 5b7d1e0b2d4dcc4147955e8ed3d88be96411f4018649b71fb373c05b1be307d6
- Complete linked Rust SHA-256 234e1fb7546859e705f12f7da2bca508c70700ec6198f4ed450e59b4dd092b09
- Linked-policy receipt SHA-256 705c6895fd694443251cba685f2d1c6e6d52ac3d0673103da5039ec84d06db26
