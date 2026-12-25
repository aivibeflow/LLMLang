# RT-38 PC99 machine boundaries from boot to user return

**Study** `x64-m1-machine-model/c3,c4` · both open · 2026-12-25

**Experiment** `RT38-PC99-M1-BOUNDARIES-01` · conditional, exploratory, no decision requested

**Baseline** LLMLang `77ece82ea0c5914db87b1838e38d3eee32c27d0f` and
seL4 `62e345c240a15671484530b4e6e069ce266c28d7`

## Question and method

Can a checked model predict the two different user returns, reject selected
invalid states and identify what the boot observations say about translation
maintenance? The [protocol](protocol.json) was pushed to
`work-1098-pc99-machine-dec25` and verified by remote ref lookup at
`265e6d1357f4dff53372cc17fb03e6c2fb0afe7c` before this replay. The original
observations were already public. This is an offline consistency test on
both exact stock profiles, with no fresh emulator or hardware trial.

The [checker](check.py) reads seven archived Bochs traces per profile.
It checks exact input hashes and profile identities, parses monitor
addresses, opcodes, registers and little-endian memory, and compares with
fixed PC99 expectations. It generates propositions for the [Lean model](Boundaries.lean).
Lean checks the original words and successors by kernel reduction.
The handwritten expectations and the model use different calculations
but share the extraction, architecture interpretation and archived data.
[Results](evidence.json) record the input protocol, programs, generated
propositions by digest, versions and observed operands. Each register
list gives RIP, RSP, CS, SS and RFLAGS, followed where present by RCX and R11.

```mermaid
flowchart TD
  A["Boot WRMSR operands"] --> B["Yield SYSCALL"]
  B -. "unmodeled kernel interval" .-> C["SYSRETQ"]
  D["Same-width NOP"] --> E["MOV RSP,RBX"]
  C --> E
  F["Physical page words and PAT snapshot"] --> G["Inert loop addresses"]
  G --> H["Timer gate, IST1 and dummy push"]
  H -. "unmodeled handler interval" .-> I["IRETQ frame"]
  I --> G
  J["Type 2 INVPCID"] --> K["Observed next PC"]
  L["Hypothetical retained translations"] --> K
```

These are separate runs. The two user programs occupy the same virtual
address in different boots. Neither the inert page bytes nor the timer
frame are substituted into the Yield run. Dotted arrows require fresh
preconditions at the next checkpoint.

## c3 — Checked transitions and exclusions

Both images pass 59 Lean examples each, including offline controls and
one instantiation of the loop theorem per image. The 118 examples reuse
observations and are not independent CPU trials. Three general lemmas
and the loop theorem are shared. The independent comparisons below use
the raw monitor records rather than the previous verdicts.

| Boundary | Calculation and independent observation on each image |
| --- | --- |
| [Startup and calls](../PC99-SYSCALL-RETURN-FLAGS-01/raw-observation.json) | Three ring-zero WRMSR operand pairs and two-byte successors give STAR `0x2b000800000000`, LSTAR `0xffffffff80807778`, FMASK `0x257fd5`. With EFER `0x501`, SYSCALL saves `0x40001d` and `0x202`, enters CS/SS 8/16 with flags 2 and preserves RSP. SYSRETQ at `0xffffffff80807c36` restores flags and CS/SS 59/51 with RSP still zero. |
| [User ABI](../SEL4-X64-BOCHS-YIELD-01/raw-observation.json) | Yield number −7 in RDX, RBX `0x400ff0`. MOV RSP,RBX at `0x40001d` restores that address at `0x400020`. The two-byte NOP control keeps selectors 43/51 and RSP throughout. Both paths match the separate register archive. |
| [Gate and stack](../PC99-TSS-IST-01/raw-observation.json) | Vector 157 selects the same 16-byte gate in both timer archives. The loaded TSS at offset 36 supplies IST1. Alignment, five pushed words and the stub's zero word put RSP exactly at the bottom of the 64-byte region. Gate target plus two matches the observed test instruction. |
| [Interrupt return](../SEL4-X64-PC99-TIMER-IRQ-01/raw-observation.json) | The saved phase `0x40000c` is an input constrained by the loop. IF clears on entry. A separate read at RSP eight bytes above the frame base reproduces all five words. IRETQ resumes the short jump with flags `0x202`, CS/SS 43/51 and zero RSP. |
| [Inert probe](../SEL4-X64-PC99-PAGE-WALK-01/raw-observation.json) | The 14 physical bytes decode as a marker load, PAUSE and short backward jump. After the load, induction over any number of uninterrupted modeled steps confines execution to offsets 10 and 12 and preserves R15. This excludes other instruction starts only for those immutable bytes with successful fetch and no external events. |

The [SYSCALL](https://www.felixcloutier.com/x86/syscall) and
[SYSRET](https://www.felixcloutier.com/x86/sysret) rules are restricted
to the sampled long-mode operands, ordinary flags, canonical LSTAR and
no CET. Offline SCE-clear entry selects #UD. User SYSRETQ and a return
to `2^47` select #GP under the Intel rule. Invalid IST selection, stack
underflow and a noncanonical IRETQ destination are refused by the
restricted relation without predicting exception delivery. The IRQ
model assumes a valid descriptor environment and the linked two-byte
dummy push. It checks the resulting frame, not the intervening stub
execution. WRMSR retirement alone does not establish general MSR semantics.

The [prior census](../PC99-M1-TRANSITION-CENSUS-01/REPORT.md) records
single-core non-MCS images without VTX or IOMMU support. These settings
bound the experiment. They do not prove arbitrary linked sites unreachable.
No kernel site is removed from the outstanding roster on the basis of a
missing breakpoint. Unmodeled instructions, branches, nested events, full
context preservation, trap dispatch, device delivery and fault priority
remain open.

## c4 — Boot, memory and invalidation

CR0 `0xe0010033`, CR4 `0x170220`, EFER `0x501` and CR3 `0xf001001`
are checked at the inert probe. With PCID 1, Lean computes each physical
read address from the previous word and the virtual address. Fixed
physical lane reads independently recover `0xa2100a` for the probe and
a nonpresent directory word for zero. Changing the root fails the walk.
The four observed words are present, writable, user and executable.
The 29 access checks per image cover these paths, presence, U/S, R/W
and NX at every level, NXE, supervisor WP, SMEP, explicit supervisor
data access under SMAP with AC clear or set, and large-page refusal.
They distinguish absent, reserved NX and protection cases. No fault
was induced. Error codes, CR2 changes, accessed/dirty updates, other
reserved bits and large-page translation are outside the relation.

The [PAT trace](../PC99-PAT-INITIALIZATION-01/raw-observation.json)
supplies the stable post-write and user values. Bit 7 and bits 4 and 3
of the 4 KiB leaf select slot 0, encoding 6. All eight index choices
are checked against the little-endian octets. The changed slot 4
would supply 1 under the alternate leaf. This cross-run premise says
nothing about effective caching with CR0.CD set or MTRR interactions.

The [INVPCID trace](../SEL4-X64-PC99-INVPCID-01/raw-observation.json)
binds the six bytes, ring, type 2, zero descriptor, RSP and successor.
The [type-2 rule](https://www.felixcloutier.com/x86/invpcid) clears
the modeled local list including global and distinct tagged entries.
For every nonempty list, Lean proves that preserving it instead changes
the hidden result while giving the same successor PC. Thus neither
retirement nor the later user marker establishes an actual flush.
The next discriminating test needs observable preexisting tagged and
global translations, controlled remapping, and independent before/after
reads with a matched no-invalidation control on a supported simulator.
Paging-structure caches, other cores and physical effects remain open.

LLMLang can use these checks as explicit boundary premises for a future
system model. ELF identities and loaded bytes rely on the prior reports,
including their loader and debugger trust. Full boot and ABI closure,
upstream refinement, compiler and linker correctness and physical
conformance remain unverified. No production admission rule follows.

## Reproduction

From this directory set LEAN to the Lean 4.36.0 executable and use
CPython 3.12.14 with assertions enabled. The two complete replays
include four input roster mutations, five semantic record mutations per
profile and a changed invalidation verdict with unchanged inputs. An
initial duplicate-register test raised an unpacking error. The parser
now checks uniqueness explicitly. A first clean checkout also exposed a
comparison of Python tuples with JSON arrays. Both sides now use
canonical JSON serialization. All cases were repeated without
changing the protocol. The additional loop induction strengthens the
inert payload check. The diagram represents dependencies only. No
hosted rendering or performance measurement was attempted.

```sh
set -eu
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" timeout 120 python3 -B check.py "$LEAN" evidence.json > "$out/$seed.json"
  cmp evidence.json "$out/$seed.json"
done
```
