# RT-11 — Native build verification after a consumed state-contract edit

- **Registry study ID:** `compiler-invalidation` · c2
- **Research item:** RT-11 / `CONSUMED-STATE-BUILD-VERIFICATION-01`
- **Status:** Reproduced bounded experiment. The criterion remains open.
- **Outcome:** Normal build rechecks the changed state input. Same-version proof reuse leaves native compilation and the exact archive unresolved as separate concerns.
- **Decision status:** No decision requested.
- **Baseline:** `49759f5d61aa5b67f3c2facf296bab3777e38148`, with server source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`.
- **Evidence type:** Executable
- **Updated:** 2026-12-20
- **Normative boundary:** Existing authoring, verification and build operations. No proposed cache or verification policy is adopted.

## Problem and hypotheses

A contracted provider can change a predicate that the native builder consumes
without changing the source that updates the state. The question is whether
a normal build of the repinned caller treats the amended premise as fresh,
which intermediate work it reuses, and whether the resulting translation
and native behavior agree with a fresh catalog. This matters to the
LLMLang compiler cache because a build-time proof hit and a compiler action
hit have different dependencies and different artifact guarantees.

The [preregistered protocol](CONSUMED-STATE-BUILD-VERIFICATION-01/protocol.initial.json)
expected a distinct selected rule, normal scoped verification and a fresh
comparison. The [amended protocol](CONSUMED-STATE-BUILD-VERIFICATION-01/protocol.json)
preserves the original falsifiers and records why it varies a different
predicate. The same-version repeats are positive reuse controls. Missing
selected-input correspondence, unqualified proof reuse after the edit or
divergent fresh and warm native behavior would refute the corresponding
hypotheses.

## Prior art and alternatives

The [projected state migration](../RT-20/RT-20-PROJECTED-STATE-CALLER-MIGRATION.md)
tests changed caller obligations and native runtime behavior under changes
to both the provider rule and writes. This comparison fixes the writes and
isolates the state predicate within an ordinary build. The
[consumed-contract native action](RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md)
and [generated C header comparison](RT-11-GENERATED-HEADER-INVALIDATION.md)
observe different invalidation inputs. The
[verified consumed action](RT-11-VERIFIED-CONSUMED-ACTION-REUSE.md)
uses an experimental action wrapper. These routes answer complementary
questions. A direct compiler replay is used below only to diagnose archive
bytes. It cannot tell which verification work the ordinary Toolchain reused.

## Formal model and assumptions

The consumer updates an exclusive reference to a nested provider leaf.
Write order is `upper = 2`, then `lower = 1`. The owner requires
`lower ≤ 1` at writes and holds an independent field `reserve = 7`. Both
provider versions require `lower ≤ upper` on operation exit, `upper ≤ 2`
at writes and `upper_before ≤ upper_after` on exit. The only declared
state-rule change loosens the provider's exit invariant from `lower ≥ 0`
to `lower ≥ −1`. The nominal leaf type and the scalar required contract
remain equal. The exact contract, imported leaf and callable pins change as
expected. The independent fixture comparator reads the published contract
rows and checks that only the lower-bound literal changes. It checks the
resolved call, component projection, write order and caller obligation
subjects before importing either publication into builder catalogs.

In the initial preregistered case the edited provider weakened
`upper ≤ 2` to `upper ≤ 3`. The unchanged writes then failed the unchanged
upper monotonicity rule, with `upper_before = 3` and `upper_after = 2`.
Ordinary workspace verification rejected that candidate before any build.
The raw replays preserve this result separately. The revised comparison
tests a valid ordinary edit, so the experiment can observe the intended
build prerequisite.

```mermaid
flowchart LR
  A["Publish provider and caller v1"] --> W["Warm catalog: build v1, then repeat"]
  B["Publish provider and caller v2 with lower-bound edit"] --> E["Same catalog: build v2, then repeat"]
  W --> E
  B --> F["Independent catalog: build v2"]
  E --> V["Compare build verification and rustc journals"]
  F --> V
  E --> X["Compare archives, member bytes and separately linked probe"]
  F --> X
  X --> P["Recompile exact edited source at controlled physical and remapped paths"]
```

The fresh catalog starts with the exact same package snapshots as the warm
edited build. The direct compiler control below holds translation bytes and
output path fixed. It is outside the ordinary Toolchain flow.

## Completion criteria and evidence

| Criterion and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| `compiler-invalidation/c2` · Edit a consumed dependency contract, compare partial recomputation with a fresh build | Distinct selected provider rule and build-appropriate verification. Exact edited translation and probe outcomes agree with fresh. | Ordinary builds rechecked the changed premise. Same-version repeats reused all observed proof verdicts. Every build invoked rustc. Ordinary archives and both member payloads varied even for unchanged repeats. | [Seed 37](CONSUMED-STATE-BUILD-VERIFICATION-01/replay-37.json), [seed 91](CONSUMED-STATE-BUILD-VERIFICATION-01/replay-91.json) and [independent recomputation](CONSUMED-STATE-BUILD-VERIFICATION-01/summarize.py). | Exercise admitted production compiler action reuse with an explicit artifact environment and enough action identity to compare false hits, avoidable misses and full cost. |

## Experiments and method

**Fixture:** [Protocol and falsifiers](CONSUMED-STATE-BUILD-VERIFICATION-01/protocol.json).
The pinned input digests in each raw run bind the existing canonical body
records, authoring harness, verification implementation and compiler journal.
The runner asserts that server and library code and Cargo lock agree
between the source baseline and the study revision.

**Tool versions:** Linux x86-64, CPython 3.12.14, Rust 1.85.1, GNU ar
2.44, Z3 4.13.3 and Boogie 3.5.5.0. The raw runs identify the exact
server, Rust compiler, ar and runner bytes.

**Expected output:** Successful ordinary builds after genuine accepted
authoring, published records for both selected versions, request-local
proof counters and exact native outputs. The independent summarizer compares
the raw per-seed results while physical build paths can vary.

The ordinary comparison consists of five `build_package` calls per seed.
The two repeats start with an existing archive from the same snapshot.
Only the valid provider and consumer are installed in the independent
fresh edited catalog. The build verification journal samples the scoped
proof path used by [`native_output_for`](../../../draft/src/server/lib.rs).
A pass-through [compiler observer](CONSUMED-STATE-BUILD-VERIFICATION-01/trace_compiler.py)
captures input bytes and records source and output placement before
delegating with unmodified arguments. GNU ar extracts the Rust metadata
and native relocatable object. An independently compiled Rust application
links each archive and reads the owner fields before and after the update.

For the amended pathname diagnostic, run rustc on the exact edited input
using the same common output path. Put `package.rs` under each of two
separate roots and run with CWD equal to that root, as the normal compiler
does. Repeat using the compiler's `--remap-path-prefix` option with both
roots mapped to `/selected-build`. This contrasts the paired physical
input and working-directory paths with a shared logical path. It differs
from the prior [fixed-layout pathname controls](../../formal-verification/RT-33/RT-33-EXACT-RUST-METADATA-PATH.md)
by using the edited caller source and observing differences in the native
object as well as metadata.

## Results and evidence classification

The following counts are per request in **each** of two hash-seed runs.
Generation entries and verdicts are separate journal counters. Direct
Z3 checks count work started, including multiple checks behind a verdict
miss. The catalog is primed by its preceding rows.

| Ordinary build | Generation hits/misses | Verdict hits/misses | Direct Z3 checks started | Observed rustc calls |
| --- | ---: | ---: | ---: | ---: |
| Initial v1 in the warm series | 1 / 2 | 0 / 4 | 19 | 1 |
| Same v1 repeat | 3 / 0 | 4 / 0 | 0 | 1 |
| Edited v2 after v1 | 1 / 2 | 0 / 4 | 19 | 1 |
| Same edited v2 repeat | 3 / 0 | 4 / 0 | 0 | 1 |
| Edited v2 in fresh catalog | 1 / 2 | 0 / 4 | 19 | 1 |

Both versions publish ten selected caller state obligations at authoring.
All build receipts are `unchecked`. The scoped diagnostic still records
build prerequisite checks. Its certificate and verification history
counts are zero. Identical requests in the same process show 19 fewer
direct solver checks, with the same number of Rust compiler invocations.
The edited warm and fresh build each record one generation hit, so that
hit alone does not show reuse of old v1 proof context. The retained archive
on each repeat is replaced, with a new inode and different bytes.

| Compared pair | Emitted Rust | Complete archive | Rust metadata | Native object | Linked probe |
| --- | --- | --- | --- | --- | --- |
| Original warm v1 vs v1 repeat | Equal | Different | Different | Different | Equal |
| Warm v1 vs edited warm v2 | Different | Different | Different | Different | Equal |
| Edited warm v2 vs edited repeat | Equal | Different | Different | Different | Equal |
| Edited warm v2 vs fresh edited v2 | Equal | Different | Different | Different | Equal |
| Direct edited input at two physical paths | Equal | Different | Different | Different | Outside control |
| Direct edited input at two remapped paths | Equal | Equal | Equal | Equal | Outside control |

In each matched ordinary build the separately linked probe observes
`(lower, upper, reserve): (0, 0, 7) → (1, 2, 7)`. Categorical
comparisons are reported as tables. No elapsed time is used as evidence
of skipped work.

| Claim ID | Claim | Primary class | Scope and evidence |
| --- | --- | --- | --- |
| C-01 | Selected edit changes exactly one rule predicate and the ordinary primed build does the same scoped work as fresh. | Bounded experimental result | One projected exclusive call, source/version pins, both journals and published caller obligation subjects. |
| C-02 | Same-version verdict reuse avoids direct solver checks while ordinary native compilation still runs. | Bounded experimental result | Both repeated versions and hash seeds. The local proof and compiler journals are separately observed. |
| C-03 | Changing physical source and working-directory context is sufficient for byte differences on all three compiled surfaces, and the direct remap eliminates them. | Bounded experimental result | One captured edited input, four direct invocations per seed. No identification of individual bytes or separation of the two physical path axes. |
| C-04 | The initial upper-bound relaxation violates the retained transition. | Experimental negative result | Ordinary publication verification rejects on the exact captured before/after values. |

## Limitations and decision boundary

The exact compiled artifact for a normal request still carries physical
path differences in this sample. The controlled remap supplies a sufficient
environmental explanation for observed variability on the edited input.
It does not establish that every ordinary byte difference has the same
cause or change ordinary emitted flags. Probe equality covers one
state transition and cannot substitute for exact archive identity or
general native semantic equivalence. No native-code cache action admission,
independent proof checking, historical certificate reuse or deployment was
exercised. The scope is one provider dependency, one projected call and
one target/profile. The experiment counts proof and compiler work rather
than timing it. A physical path-dependent input belongs in the comparison
whenever the claimed artifact is a byte-exact Rust archive.

## Draft impact and traceability

This narrows [the Stage 3 compiler-invalidation criterion](../../../PLAN.md)
and leaves its production compiler-action claim open. A further test
needs an ordinary action-cache entry point with authorization, complete
effective inputs including path context, observed actions on an edit and
a clean artifact and cost comparison. Existing gates and
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) apply.

## Reproduction and quality-gate review

Run at the repository root. Set `LLMLANG_SERVER` to the locked ordinary
server matching the protocol and retain its ordinary pinned solver
environment. Put the pinned Rust compiler and ar on PATH.

```sh
study=research/toolchain-and-collaboration/RT-11/CONSUMED-STATE-BUILD-VERIFICATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$LLMLANG_SERVER" --rustc "$(command -v rustc)" > "$out/replay-$seed.json" || exit 1
done
python3 -B "$study/summarize.py" "$out/replay-37.json" "$out/replay-91.json" > "$out/summary.json"
cmp "$study/summary.json" "$out/summary.json"
```

The raw physical artifact digests can differ on replay. The
[comparison receipt](CONSUMED-STATE-BUILD-VERIFICATION-01/summary.json)
captures the exact counter and equality outcomes shared across the two
recorded seeds. The solver logs and the executed probe are separate
oracles with a shared ordinary Toolchain and pinned compiler.

Q1–Q5 checks covered scope and falsifiers, exact input traceability, two
seed runs and independent summary recomputation, comparison claims versus
raw counts and artifact bytes, and the unchanged decision boundary. The
diagram was checked against the observed route order. Hosted diagram
rendering and independent external review were not performed.
