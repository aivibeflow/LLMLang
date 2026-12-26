# RT-33 — Replay of joint state witnesses at workspace preview

**SMT-COMPOSITION-REPLAY-01** · `smt-20-31-theory-combination` · **c4 remains open**.

The opt-in verifier accepted all six valid previews and blocked all twenty
previews with altered joint receipts. This result covers two specific
layouts of `shared_state_fixture.Outer` on Linux x86-64. No default
configuration or language decision changed.

## Registration and execution

The coordinator confirmed and approved the [protocol](protocol.md),
[collector](exercise.py), [audit](audit.py) and
[typed checker](../../../../draft/src/server/state_solver/composition_model.rs)
at [2fc57ba82fcdae85c15de49a04a18c64f70fc4a2](https://github.com/aivibeflow/LLMLang/commit/2fc57ba82fcdae85c15de49a04a18c64f70fc4a2)
before measurement. Its parent was `a059d732f4d629e09a2e4cf010a732895e943311`.
The clean detached checkout matched tree
`2a271dc326121083c63fdfa373bb5a9e7250f3d0` before execution and remained
clean. The [command record](evidence/run.sh) and [run log](evidence/run.log)
give the input and tool digests, roster, commands, budgets and exit codes.
Rust and Cargo 1.85.1, Python 3.12.14 and Z3 4.13.3 ran locally.
The [locked offline build](evidence/build.log) with
`checked-state-composition` took 139.079 s of 600 s and emitted seven warnings.
The [server digest](evidence/binary.sha256) matched before and after collection.
Two private catalogs and two local daemons took 1.535 s of 180 s for the
[collection](evidence/collect.log). The [audit](evidence/audit.log) took
0.307 s of 30 s. All three commands exited zero. No omitted units, retries,
amendments or paid services.

## What the gate checked

The [protocol diagram](protocol.md#decision-and-scope) shows where replay
receives fresh SAT rows and cached positive rows. Both layouts used the same
Leaf revision twice. The [embedded input](evidence/raw/embedded/input.json)
uses two fields. The [parent input](evidence/raw/parent/input.json) inherits
the left component. The [embedded](evidence/raw/embedded/authored.json) and
[parent](evidence/raw/parent/authored.json) authoring responses identify
distinct roots. Each unsigned byte amount makes its flag true exactly when
at least one. Inactivity forces the left amount to zero. Adding two forces
the right amount to two and the right flag to true. Both fresh witnesses
matched that unique assignment.

| Preview in each catalog | Embedded | Parent | Reused checks per preview |
| --- | --- | --- | --- |
| Fresh | [Verified](evidence/raw/embedded/fresh.json) | [Verified](evidence/raw/parent/fresh.json) | 0 |
| Warm | [Verified](evidence/raw/embedded/warm.json) | [Verified](evidence/raw/parent/warm.json) | 3 |
| Ten independent edits | [10 UNKNOWN](evidence/raw/embedded/) | [10 UNKNOWN](evidence/raw/parent/) | 2 |
| Original restored | [Verified](evidence/raw/embedded/restored.json) | [Verified](evidence/raw/parent/restored.json) | 3 |

Each edit started from the original receipt with a recomputed digest.
Changing the flag, exchanging occurrences, substituting a Boolean for zero,
exceeding the byte domain, removing or adding a field, crossing an origin,
changing the rule or root, and duplicating a row each produced the replay
refusal and overall false. For example, the [range edit](evidence/raw/parent/range-input.json)
preserves the arithmetic and flags with −1 and 1. The [response](evidence/raw/parent/range.json)
blocks verification while retaining both individual checks. The error reason
groups mismatches and budget exhaustion together. It cannot independently
identify a particular failed subcheck.

## Evidence boundary and next decision

The [audit](audit.py) compared the frozen fixtures and raw responses, checked
exact edits and digests, and used direct arithmetic for its expected model.
It shares the fixture constructor and trusts authoring identities and fresh
rule hashes. These are designed functional cases with repeated previews,
so no population estimate follows. Verify file integrity from the evidence
directory with `sha256sum -c ../manifest.sha256` against the [manifest](manifest.sha256).
The saved JSON and the table above give exact counts for each layout.

The registered result supports a separately approved next test of altered
fresh solver output and commit_workspace refusal. This run altered cached
positive rows only. It establishes no UNSAT proof checking, translation
equivalence, general combination correctness, or publication behavior.
Keep the feature opt-in and c4 open.

## Repository checks outside the experiment

The registry check passed against the registered parent of this results
commit. A comparison to main at `3ea0cc1181545f2a4d770d5d7ec8cc3eccb81a89`
flags the later Sail studies absent on the frozen branch. The transition
checker also requires history replay tip `ec377bbf2cb269464512750c9e751e181ce18ccf`
to precede HEAD. Its merge base with the pin is
`abf934939bd80d6f4644ace3f989ca4da67f3c85`, so that check failed even
against the registration base. The historical manifest and other studies
were left unchanged. Resolve these integration checks before any merge.
