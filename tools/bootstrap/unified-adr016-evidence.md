# ADR-016 evidence for the captured unified suite

[ADR-016](../../draft/adr/016-compiler-bootstrap.md) requires a clean,
offline Rust seed build, then a Stage 1 compiler built from declared
LLMLang sources, then a Stage 2 compiler built by Stage 1 from the same
sources. Both stages must emit identical Rust from those compiler inputs
and pass the same conformance tests. The validation also compares the
applicable positive and negative tests with Stage 0. Binary
reproducibility is a separate requirement if adopted.

[PLAN.md §8.1](../../PLAN.md#mvp-implementation-plan) records the scalar
CLI milestone. Its acceptance includes native Calculator and interpreter
agreement, with Hello and Echo as runtime smoke tests. The plan puts
full self-hosting after that milestone alongside additional dialects,
semantic Git merge, broader native ABI support, and the full contract
family rollout. The bootstrap acceptance scope can remain one declared
LLMLang subset and Linux x86-64.

| Criterion | Available evidence | Remaining evidence |
| --- | --- | --- |
| Complete own source and package closure | The captured live receipt `4cd57125…` proves a bounded source-command cycle for v24 snapshot `47fd0c59…`. The own-package probe `b6f0d7c1…` checks the captured package files against Git and finds 28 of 33 stored implementation identities among the receipt's source pins. | Each unified launcher rejected the authentic v24 package with exit 1 and empty streams. The actual platform entry `d96ac9d1…` and its four pinned helper callees have no exact regenerated-module receipt. The projected `command_main` uses historical row `b1deebc6…`. Declare the reachable compiler closure and produce it from the current package entry. |
| Newly rebuilt stages link their compiled modules | `4cd57125…` records the four measured producer inputs from the preceding producer, 19 launcher projectors from the current producer, and seven launcher runtime modules from the preceding launcher. The unified receipt `fbc30ff4…` and independent replay `913ef699…` pin all 12 regenerated example-module executions and exact launcher source spans. | Join that per-module evidence into one same-source Stage 0 → Stage 1 → Stage 2 receipt for the complete declared compiler. Record the producer, row, emitted bytes and actual link inputs for every compiler-owned component. |
| Bitwise Rust across fresh invocations | The producer-order proof at `ddd2d63d…` ran the bounded live cycle twice under different Python hash seeds. Raw producer and launcher Rust matched across both passes and O0/O3. The unified capture and replay also match complete emitted Rust for each of the three examples. | Compare the complete compiler Rust for the same closure from each authored stage and repeat that full build with fresh artifacts. The unified replay reuses captured executables, so it establishes raw parity for those inputs. ELF and archive bytes are recorded separately. |
| One compiler identity for all 41 contracts | `fbc30ff4…` and `913ef699…` establish a single path and ELF hash per measured generation and optimization level, exact 5/9/27 case inventories and all 164 raw process observations. Calculator uses a historical native MCP baseline. | Run the declared compiler profile's positive and negative suite on the newly built stages and the Stage 0 route. The historical native MCP comparison and the 41 program contracts do not cover every translation boundary in that profile. |
| Clean-checkout provenance | The [cold v22 record](#cold-v22-unified-execution) links a fresh-target live cycle, fresh package publications, the unified receipt, and the cold input provenance. | Prove the same-source chain for the complete current v24 compiler closure. |

## Seed and host boundaries

- The live preparation consumes Stage 0-produced rewriter, field
  reader and initial runtime bytes. Its emitted modules supply the
  measured passes, where the link receipt shows zero carried
  Stage 0-only compiler modules in the audited producer and launcher
  units. The example modules are freshly regenerated for each measured
  configuration.
- The measured lowerer extraction still executes the Stage 0-built SPG
  field exporter and canonical-row gate. SHA-256, byte reads,
  decompression and pipe transport are plausible declared host or format
  primitives. The exporter and gate also enforce snapshot, dependency
  and identity admission and select compiler fields. That part is
  front-end policy. A full closure receipt must either regenerate that
  policy or explicitly justify its inclusion in the trusted input-format
  boundary. The linked maintained SHA helper and stdio archive should
  remain separately inventoried as hash and runtime inputs.
- The live host `pinned_projection` and unified module wrappers pin
  accepted inputs and select exact source-body spans before invoking
  LLMLang lowering. The unified launcher also dispatches by exact
  metadata for three known package directories. The embedded checker
  and rewriter frames contain SPG source data. These routes leave
  package admission and compiler-row selection outside the regenerated
  compiler closure.

The next compiler blocker is admitting and rebuilding the same
v24 compiler package through its actual entry and all reachable
compiler modules, then linking that complete output into the next
compiler. The cold unified gate now establishes fresh provenance for the
bounded historical v22 suite described below.

## Cold v22 unified execution

The [execution record](v22-cold-unified-proof.json) identifies the gate
commit `08f393639305ed5a8422b60582d314833d4d6464`, unified verifier
`909da1358fddb243fc46b1fa2c90a38e8a7e6f67`, all pinned Git commits and
trees, and the SHA-256 of each original receipt. The gate built the
pinned daemon and reference Stage 0 from a fresh Cargo target. It ran
the historical v22 live source cycle, authored and authenticated three
package publications in the same run, and checked them with the pinned
verifier. The run used no historical comparison receipts or replay
executables.

| Optimization | Generation | Hello World | Echo | Calculator | Package refusals |
| --- | ---: | ---: | ---: | ---: | ---: |
| O0 | 1 | 5 | 9 | 27 | 11 |
| O0 | 2 | 5 | 9 | 27 | 11 |
| O3 | 1 | 5 | 9 | 27 | 11 |
| O3 | 2 | 5 | 9 | 27 | 11 |

All 164 executions matched their process contracts. For each package,
the complete Rust bytes, raw stdout and stderr bytes, and exit status
matched across all four configurations. Each configuration used one
compiler for all three packages. The record includes the resulting
Rust and publication hashes. Native parity was unmeasured. The actual
v24 self-host remains open.

### Reproduce the cold execution

Use a clean full checkout of the pinned gate and a new output directory
outside it. Supply a Python 3.12 or newer executable, a Linux x86-64
Rust and Cargo 1.85.1 toolchain, a GNU C toolchain with binutils,
Z3 4.13.3, and the system LZ4 shared library. Prepare the offline Cargo
registry sources for both pinned lockfiles without Cargo configuration
overrides. Set the variables below to your paths and the declared
linker and Z3 SHA-256 values. Make the exact source pins available as
Git objects before running the proof. The gate's documented
`--fetch-missing --preflight-only` form can fetch available pins before
execution. If a historical pin is unavailable from the remote, supply
its exact object from a verified local Git store.

```sh
cd "$gate_checkout"
git checkout --detach 08f393639305ed5a8422b60582d314833d4d6464
set -- "$python" -B tools/bootstrap/clean_live_gate.py \
  --checkout "$PWD" --output "$new_output" \
  --toolchain-bin "$toolchain_bin" --cargo-home "$offline_cargo_home" \
  --linker "$linker" --linker-sha256 "$linker_sha256" \
  --z3 "$z3" --z3-sha256 "$z3_sha256"
"$@" --preflight-only
"$@"
```

The gate invokes Cargo with `--locked --offline --jobs 1` and records
its commands in `clean-checkout-live-cycle.json`. The same-run
`package-suite/unified-package-cycle.json` stores the raw process
observations and generated Rust hashes. Receipt hashes in the
execution record identify the observed run. Its receipts contain
run-local metadata, so use the recorded source and Rust hashes,
observations, and controls to compare a reproduction.

## Repeat the own-package probe

Use the original unified proof directory and first verify the captured
compiler ELF against the recorded launcher hash. Run each of
`compiler-O0-1`, `compiler-O0-2`, `compiler-O3-1`, and `compiler-O3-2`
with the same absolute `$proof/cycle-source/draft/packages/bootstrap_scalar`
argument and `LLMLANG_BOOTSTRAP_DEPENDENCIES=$proof/cycle-source/draft/packages`.
The probe used the Git-identical v24 package. All four invocations
returned exit 1 with empty stdout and stderr.
