# Linux numeric callers under exact provider changes

This focused follow-up to [the stdlib consumer replay](implementation-080-stdlib-consumers.md)
covers 0010-balance-transfer and 0003-calculator on Linux x86_64.
The earlier result remains historical. On wave10 `d51c089701f2ad9e0d5b9ebfbfe02a93bdfc1273`
the File MCP replay restored the examples and rejected both explicit linux-core
repins with `ValidationFailed` at the checked arithmetic and File graph pair
guard. The server tested here was built from `a446caa51964eaa37dec8008981c64554f94e277`.
[The paired evidence](implementation-080-numeric-repin.json) includes server,
role table, receipt, native artifact and provider identities.

## What the linker checks

The two closed templates use 19 stdlib and seven arithmetic operations.
A public signature and an empty contract alone cannot justify replacing a
specific operation in a template. The linker resolves the live exact imports
and target bindings and checks each reviewed role using the actual signature,
canonical body with private edges, required contract and scope. This comparison
retains the selected implementation hash in the call and receipt. The harness
reconstructs all 26 reference hashes from the maintained package tables.

A changed scalar helper contract also requires the existing dependency proof
at link and admission. For the examples below, the selected **public** contract
and caller requirement have identical scalar IR. The **provided** contract
adds `ensures result == result`. The exact implementation and its refinement to
the public contract go through the Boogie provider gate. The reported
`identical_scalar_contract_ir` applies only to the public-to-required step.
Neither the helper's publication status nor the operation comparison supplies
that provider proof.

The helper must remain import-free. File still requires the reviewed builtin
and either the nine- or fourteen-wrapper Linux syscall graph. File, generic
and iterator contracts remain exact. A different operation body, new foreign
premise or changed public interface is outside this extension.

## Paired MCP checks

| Route | Selected change | Controls |
| --- | --- | --- |
| Core | linux-examples to linux-core with a different unused join, both 44 stored and 42 bound | Old imports and native inputs fail. Echo still needs its incompatible join. The numeric callers keep their functions, rules, interfaces, bindings and emitted source while source and native queries change. |
| Helpers | linux-descriptors plus separately repinned balance_ops.status and calculator_ops.add | Stronger input requirements fail verification and commit. Stale helper pins and changed checked_mul or iter_mut operands fail apply. Independently verified rewrites of the comparison and addition fail the reviewed-body check after restart. |
| Search | Add position_iter to linux-descriptors, reaching the examples stdlib version over the larger syscall graph | Keep the direct stdlib version fixed and substitute only the other syscall version in expected native inputs. The stale build must fail. |

The runs use disposable stores and ordinary MCP. No maintained archive is
rewritten. Caller verification is `CHECKED_CONDITIONAL` and the build status is
`unchecked`. The executable observations below have only the stated coverage.

## Results

Each of the three routes completed on fresh File and SQLite stores, including
commit, daemon restart and caller verification. The complete paired proof
reports were byte-identical within each route. The comparison reproduced
all 26 provider input bindings per selection from the reported versions and
import maps, checked unchanged interface requirements and scopes across the
three selections, and found distinct source and native query hashes for each
caller across routes. Core and search emitted identical Rust source per caller.

| Route | Balance source / native query prefixes | Calculator source / native query prefixes |
| --- | --- | --- |
| Core | `6ffc7471ca10` / `7095a163fdbf` | `7fbc8d08b74d` / `fc8760bfbd48` |
| Helpers | `0f529e7b7592` / `d202dd38dd68` | `4b0049b59b2c` / `5ac7890f42ae` |
| Search | `fcc193bf5f74` / `d478d9c651de` | `3f85fc48f909` / `c15b12738f75` |

All 12 O0 executables passed their stored process cases, giving 246 direct
observations across six stores (14 balance and 27 calculator cases each).
Each of the six calculators also passed a long-record run and an injected
8192-byte allocation denial. The paired ELF files have different hashes.
Comparing `readelf -x` output for each pair showed matching `.text` and
different `.rodata`, build IDs and debug links. The core balance pair, for
example, embeds different temporary paths to package.rs.

The focused Rust run passed four tests (824 filtered out), covering retained
requirements, missing non-host bindings, unproved bodies, changed providers
on caller cache hits and forwarded public preconditions. The unified coverage
check and rustfmt check on numeric_entry.rs passed. This run did not exercise
other targets, libm, O3 or the full integration matrix.

## Reproduction

Run from the repository root with Rust, Boogie 3.5.5.0, Z3 4.13.3 and the
Linux native build tools on PATH. The comparison script only checks recorded
outputs after each driver succeeds. Server and artifact digests can depend
on the build environment.

```bash
set -eu
export PYTHONPATH="$PWD/draft/build/server/tests:$PWD/tools/bootstrap:$PWD/tools"
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=256 \
  CARGO_PROFILE_RELEASE_INCREMENTAL=true cargo build -j4 --locked --release \
  --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
bin=$PWD/draft/build/server/target/release/llmlang-server
work=$(mktemp -d)
driver=tools/bootstrap/check_numeric_repin.py
for store in file sqlite
do
  python3 -B "$driver" "$bin" "$work/core-$store" "$store" --core
  python3 -B "$driver" "$bin" "$work/helpers-$store" "$store"
  python3 -B "$driver" "$bin" "$work/search-$store" "$store" --search
done
python3 -B tools/bootstrap/compare_numeric_repin.py "$bin" "$work"
cargo test -j2 --locked --manifest-path "$manifest" --features unified-conformance \
  --lib -- provider_admission:: \
  dependency_upgrade::tests::scalar_caller_proves_only_against_its_retained_requirement \
  dependency_upgrade::tests::missing_non_host_binding_and_unproved_body_each_block_publication \
  --include-ignored
python3 -B tools/check_unified_coverage.py
```
