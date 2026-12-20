# RT-13 — Floating-point environment scope across hosted Linux targets


- **Registry study ID** — `backend-effect-portability`
- **Criterion** — `c2`, partial evidence
- **Local ID** — `RT13-FENV-SCOPE-PORTABILITY-01`
- **Status** — Completed for the preregistered scope
- **Outcome** — Supported for the selected fixture, with a counterexample to restoring only the rounding mode
- **Decision status** — No decision requested
- **Baseline** — `483a4ab718fda7327cca3f417e373c83caf65a1a`
- **Evidence type** — Executable and artifact inspection
- **Updated** — 2026-12-20

## Problem and hypotheses

An external numeric operation can read the current rounding direction and
leave sticky exception flags. A sticky flag remains set until an operation
clears it. A provider wrapper that restores only the direction can therefore
return the same value while changing what the caller can observe about
previous or intervening operations. This is relevant to specifying the
effects of a future explicit foreign environment boundary.

The [earlier dynamic rounding study](RT-13-LLVM-DYNAMIC-ROUNDING-2026-11-25.md)
compared native operations and optimizers, including arithmetic that preserves
an already set flag. This experiment compares the complete host save, clear
and close sequence across three Linux ABIs. It uses the C17 interfaces
`feholdexcept`, `fesetenv` and `feupdateenv`, with `fesetround` as a
limited restoration control. The pinned [protocol](FENV-SCOPE-PORTABILITY-01/protocol.json)
specified rounding and exception behavior independently of exact compiler
instruction choice. A missing strict operation or any unexpected observed
bits, mode or flags would falsify the corresponding claim.

| Check | Expected result | Observed result and independent evidence | Remaining work |
| --- | --- | --- | --- |
| Preserve or merge the exact tested scope | Clear held flags, preserve selected inner arithmetic, restore the outer direction and discard or merge inner flags as selected | 1,536 normal rows pass an [integer oracle](FENV-SCOPE-PORTABILITY-01/check.py), across six target and optimization cells and two orderings | Run the same observation through an applicable maintained LLMLang provider and effect query if such a scope is exposed |
| Distinguish the round-only control | Keep exact arithmetic and rounding while changing sticky flags compared with discard | 768 of 768 controls differ in the immediate flags and agree on the result bits and direction; 384 retain a flag difference after the sentinel | Check whether any candidate environment boundary must reject this incomplete implementation before execution |
| Bind observed behavior to executable arithmetic | Emit one strict dynamic add, lower it to the machine add in the linked executable and load identified guest or host libraries | All six cells meet the [IR and ELF receipt checks](FENV-SCOPE-PORTABILITY-01/captured/receipts.json) | Run on ordinary physical AArch64 and RV64GC and extend to distinct compiler backends only when matching executable profiles are available |

## Model and alternatives

The inputs are signed binary64 values of magnitude 1 and 2⁻⁵³ with
matching signs. Their exact sum is midway from ±1 to the next representable
value of greater magnitude. Nearest-even selects ±1 because its least
significant significand bit is even. Toward zero also selects ±1. Upward
selects the next magnitude for the positive case, and downward does so
for the negative case. Every addition is inexact. These observations are
checked from integer encodings and a mathematical midpoint rule. The
oracle never calls the candidate arithmetic or floating-point environment.

The outer flags start clear or have only `FE_DIVBYZERO` set with
`feraiseexcept`, while traps are disabled in the ordinary fresh process.
`feholdexcept` saves the environment and clears flags. `fesetenv`
restores the saved environment, discarding the inner `FE_INEXACT`.
`feupdateenv` restores that environment and raises the saved inner
exceptions, merging their flags. The control uses `fesetround` to
restore the direction. It retains the inner inexact flag and loses the
saved divide-by-zero flag whenever the outer case was seeded.

```mermaid
flowchart LR
    Outer["Set outer direction and optional sticky flag"] --> Hold["Save environment and clear flags"]
    Hold --> Inner["Set inner direction and add exact halfway operands"]
    Inner --> Discard["Restore saved environment"]
    Inner --> Merge["Restore and re-raise inner flags"]
    Inner --> Control["Restore only the direction"]
    Discard --> Observe["Observe direction and flags before sentinel"]
    Merge --> Observe
    Control --> Observe
    Observe --> Sentinel["Repeat the add in outer direction and observe again"]
```

The immediate observation is essential because the final sentinel also
raises inexact. It can hide the leaked inexact flag in a case that starts
with clear flags.

## Method and reproduction

For each of native x86-64, QEMU AArch64 Linux-user and QEMU RV64GC
Linux-user, run the Cartesian product of four outer directions, four
inner directions, two initial masks, two addition signs and three close
paths. There are 192 rows per cell at each of `-O0` and `-O2`, giving
1,152 logical observations per ordering, including controls. Seeds 37 and
91 rotate the same permutation of cases and change no input values.
Rebuilding the six artifacts and repeating both orderings produced
byte-identical archived raw outputs, IR and receipts. These repeats
check reproducibility, with no statistical sampling claim.

[The adder](FENV-SCOPE-PORTABILITY-01/op.c) uses Clang 19.1.7 and
`-std=c17 -ffp-model=strict`. The emitted LLVM IR is archived after
normalizing the source path spelling and serves as the exact code generation
input. The adder is in a separate translation unit from the
[C host](FENV-SCOPE-PORTABILITY-01/host.c). There is no LTO. The machine
add is `addsd`, `fadd` on D registers or `fadd.d` with dynamic rounding,
respectively. [The replay](FENV-SCOPE-PORTABILITY-01/replay.py) links the
native executable with system GCC 14.2.0 and guest executables with LLD
19.1.7 and the local Debian cross glibc artifacts. QEMU 10.0.13 supplies
Linux-user execution and the guest loader traces select the pinned
`libc.so.6` and `libm.so.6`. The tool, source, C header, loader,
library and raw artifact identities used by the driver are recorded in
[the receipts](FENV-SCOPE-PORTABILITY-01/captured/receipts.json). Disassembly
and IR inspection identify the arithmetic independently of the
executed traces. The host is x86-64 Linux 6.18.64.

Run from the repository root with the existing local tool cache and
Python 3.11 or later. The only expected writes are to the selected
output directory and sequential temporary compilation directories.

```sh
study=research/compiler-and-translation/RT-13/FENV-SCOPE-PORTABILITY-01
cache="$PWD/.git/llmlang-research-goal/tools"
output="$(mktemp -d)"
python3 -B "$study/replay.py" --tools "$cache" --output "$output"
python3 -B "$study/check.py" "$output" --chart "$output/control.svg" > "$output/summary.json"
cmp "$study/control.svg" "$output/control.svg"
rm "$output/control.svg"
diff -qr "$study/captured" "$output"
```

The [summary](FENV-SCOPE-PORTABILITY-01/captured/summary.json) and
[chart](FENV-SCOPE-PORTABILITY-01/control.svg) are generated directly
from the per-ordering trace files. Each row contains the case key,
initial flags, held flags, held direction, inner direction, inner result
bits, inner flags, restored direction, immediate restored flags, outer
sentinel result bits and outer sentinel flags, in that order. Directions
are nearest/upward/downward/toward zero mapped to 0–3. Flag values are
a portable mask of invalid=1, divide-by-zero=2, overflow=4, underflow=8 and
inexact=16. The checker derives the expected bits and mask for each case,
verifies the complete key set and compares corresponding observations
across all cells and both orderings.

## Results and decision boundary

| Claim | Evidence class | Result |
| --- | --- | --- |
| FENV-01 | Scoped executable observation | All normal cases agreed with the independent oracle and each other across the tested matrix. Immediately after close, the discard path has the seeded outer mask and the merge path also has inexact. |
| FENV-02 | Scoped negative control | Restoring only the direction is distinguishable from discard in all 768 immediate masks and from merge in the 384 seeded cases. The outer sentinel masks differ from discard in the 384 seeded cases. |
| FENV-03 | Artifact inspection | The six linked artifacts have one expected machine adder and an identified loader. All actual dependency traces resolve to the recorded math and C library bytes. |

![Round-only restoration versus discard, measured by result and mask differences](FENV-SCOPE-PORTABILITY-01/control.svg)

The control isolates the consequence of preserving values while
misattributing flags. Both legitimate close paths work for this corpus;
the study does not choose which to expose at a future provider boundary.
[ADR-043](../../../draft/adr/043-versioned-binary-floating-point-formats.md)
fixes default arithmetic semantics and gives no contract for a
caller-supplied non-default environment.
[ADR-044](../../../draft/adr/044-floating-point-contract-verification.md)
keeps the existing floating-point function contract boundary. The [target
profile design](../../../draft/adr/076-target-profile-capability-bitset.md)
provides context for making a future explicit capability conditional.

The study has one compiler family, one operation geometry, a single
thread, normal finite binary64 operands and no trap handling. Guest
observations use Linux-user emulation; only x86-64 was executed natively.
Nested scopes, abrupt exits, other exception causes, signal handlers,
host kernels on the guest architectures and production effect admission
are outside the measured set. There is no new LLMLang semantics or
compiler guarantee. [PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation)
still requires broader backend and target comparisons and rejection
evidence. A next test is an applicable ordinary maintained runtime
boundary with an explicit effect scope, a deliberately incomplete
wrapper and separate admission and execution traces.

## Quality review

The protocol and fixture were recorded before measuring. The two clean
rebuilds and the checker compare content digests, exact arithmetic and
all control outcomes. The integer oracle and the replay driver use
different evidence paths. This check shares the fixture and profile
assumptions with the experiment. An independent operator replay and
rendered Mermaid review were not performed.
