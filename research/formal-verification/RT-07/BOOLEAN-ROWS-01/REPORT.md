# RT-07 — Does the Boolean history checker cover every valuation?

**Study** `certificate-source-correspondence/c4` · PLAN §2.3 · BOOLEAN-ROWS-01 · 2026-12-26

## Exact scope

The [earlier profile replay](../RT-07-PROFILE-REPLAY.md) checked concrete
package history. Here the question is whether a missing valuation can escape
the actual row checker, even when the payload has the right length.
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
remain unchanged. A passing result would support an optional proof check for
this module only. A successful proof on the skipped-row control would defeat
that recommendation.

The coordinator verified the remote branch three commits ahead of main and
authorized one repeat after [prospective registration](protocol.md). The
amendment changed only ancestry. The first two replay trees match the
historical implementation and registration byte for byte. Development
fixtures and proof work predated registration. This is a repeat with a
discrimination control, with no held-out claim.

| Input | Commit | Tree |
| --- | --- | --- |
| Main | `a059d732f4d629e09a2e4cf010a732895e943311` | `0200659cf91461857f56fea887d37d481648044a` |
| Implementation | `4d8302107437bccc5ac7bcf1727a8c108d624d73` | `4ffa30e6dfa5f8b1ab37bbc7334272b19bbfabc6` |
| Protocol | `6e2cd825bbfc7885f7723a0de37ca5024ff6b1ee` | `9fb30dc9e1d76f4ed4bc8fd45cb58b4f07ecdf04` |
| Amendment | `c3a7bcd556ffb88852cf6482324f729764023d26` | `44551f3631f1c01965bc86a619727defad705ba0` |

## Independent review before execution

The coordinating agent inspected the [production body](../../../../draft/src/server/boolean_rows.rs)
and [proof harness](prove.py). Three substitutions add a ghost evaluator,
a named return value, specifications and loop annotations. The wrapper
introduces a module and a specification function. The prefix and row checks
retain their executable statements. Verus checks the annotated Rust source.
A different compiler or an independently written checker could have different
behavior.

The coordinator traced the path below in [sequence_proof.rs](../../../../draft/src/server/sequence_proof.rs)
lines 2907–2913 and [boolean_certificates.rs](../../../../draft/src/server/boolean_certificates.rs)
lines 131–134 and 142–147. The history hit requires successful replay. A
refusal leaves the report unchanged and permits a separate solver path.

```mermaid
flowchart LR
  S["solve checks format and deserializes"] --> R["replay parses wire"]
  R --> Q["Query::check supplies assertion vector"]
  Q --> C["check_rows validates key, length and selections"]
  C --> V["Term::value for selected assertion"]
  V --> C
  C -->|all rows refuted| A["annotate then history.certificate_hit"]
  C -->|invalid| F["refuse replay"]
```

The coordinator independently derived the valid witnesses below. Each byte
selects a false assertion among implication, a and negated b, indexed from
zero. The low bit is a. More than one choice can be valid.

| Row | a | b | a implies b | not b | Selected index |
| --- | --- | --- | --- | --- | --- |
| 0 | false | false | true | true | 1 |
| 1 | true | false | false | true | 0 |
| 2 | false | true | true | false | 1 |
| 3 | true | true | true | false | 2 |

The coordinator also supplied a counterexample before mutation. Give a
query with no variables and a single true assertion its matching 64-byte key
followed by byte zero. There is one row. Starting at one skips the whole loop
and returns true despite that satisfying row. This argument is independent
of the diagnostic. No executable mutant was needed.

## Evidence and boundaries

The [command record](evidence.json) retains arguments, working directories,
settings, UTC starts, monotonic durations, exits and complete output streams,
including empty streams. Every distributed file was compared with the
digest-pinned Verus archive. The clean implementation worktree had no
preexisting server target. The disposable worktree started at the same pin.
Use [the protocol](protocol.md) and [commands](README.md) for the precise
order and toolchain. To inspect the saved run without executing a trial, run
`python3 -B audit.py` in this directory at the results revision.

## Outcome and recommendation

**Conditional pass.** One offline local attempt per frozen command, two
Cargo jobs, no retries. The measured sequence including preparation and the
negative control used 298.360 seconds of 900. These durations document the
budget for a single repeat. They support no performance comparison.

| Command | Seconds | Exit | Observation |
| --- | ---: | ---: | --- |
| Clean Verus proof | 3.157 | 0 | Four checks verified, zero errors |
| Filtered server library tests including compilation | 275.689 | 0 | Both named tests passed, zero failed, 153 filtered out |
| Verus proof with initial row changed to one | 3.460 | 1 | Three verified, one failed check with two loop-entry invariant diagnostics |

The valid replay recorded the expected digest and replay source. The same
test required all six refusals to preserve the report. They cover missing
and extra bytes, an out-of-range selection, a true assertion selected on
the last row, a different expected key and a wrong-arity implication with
its own digest. The final row must select index 2 because the implication
at index 0 is true there. Two unused-import warnings in sequence_proof.rs
did not affect the verdict.

The saved diff changes only the initial row. Verus identified the
quantified exclusion of satisfying rows and the false-selection property
for rows below the cursor as unsatisfied on entry. Both would require
knowledge about unexamined row zero. The harness propagated the verifier's
nonzero exit after these diagnostics. This distinguishes the intended
failure from a setup or compilation error.

Recommend checking this production loop with Verus when it changes, subject
to review of the evaluator contract. The result assumes a callable evaluator
whose outputs agree with a fixed Boolean function. It leaves Term::value,
the parser, complete assignment enumeration, source lowering, digest
generation and history identity unproved. It trusts the annotation step,
Verus and Z3. It establishes no compiler or executable correspondence. The
receipt audit checks internal consistency and source digests at this
revision. It cannot authenticate the execution environment.

**c4 stays open.** This local check supplies no Logos trust discharge,
pinned proof CI receipt or package replay. For this path the next step is
to connect the evaluator contract to the actual parsed term semantics.
Separately, the [Logos review](../RT-07-LOGOS-RULE-TRUST.md) still requires
the exact upstream rule and axiom review and the SCW-35–41 evidence.

## Integration check outside the trial

The registry structure check passed against the pinned main base. The
transition check remained blocked after fetching the retained evidence ref
and PR history. The inherited [history manifest](../../../research-management/history-replays.json)
requires `ec377bbf2cb269464512750c9e751e181ce18ccf` to precede HEAD.
The merged base instead descends from
`c5e0e622ccd369549f5c0764f99a3a98a97399fa`. Both commits have tree
`330e1a414e825038ff1c7b4d6fd19569c6e8cd52` but different histories.
The result branch preserves the registered ancestry and leaves this
repository-wide history issue for integration. No transition waiver was applied.
