# RT-00 — Independent Q3 review of four closure records

The [research quality protocol](../QUALITY-REVIEW-PROTOCOL.md) asks whether a conclusion stays within the evidence that supports it. This audit reviews the ten criterion records for four studies closed in a2bdd534 and 3794e115. It independently recomputes the decisive observations behind the five newly closed criteria. The [earlier six-closure review](RT-00-REGISTRY-COMPLETION-EVIDENCE.md) is outside this batch. The [preregistration](LATEST-Q3-CLOSURE-01/preregister.json) freezes exact written criteria, reports, revisions and falsifiers.

## Disposition

| Study and scope | Q3 observation | Disposition |
| --- | --- | --- |
| [Contract clause mutations](../../formal-verification/CONTRACT-CNL-FULL-FORM-MUTATIONS.md), c1–c4 | The independently enumerated 60 shapes have 120 baseline receipts, one per format. The new ledger covers 7,992 separate mutations with the correct applicable axes. All 200 malformed or unsupported packets refuse both the reader and renderer. All 7,792 parseable changes differ at the exact roster gate. Independent three-state vectors distinguish 4,974, of which 154 admit at least one previously refuted row. The inherited authored set gives 66 altered packets with 62 semantic distinctions and the new receipt covers 12 format damage cases. | Retain the closure at the finite research grammar and the exact source scenarios. |
| [Bidirectional translation](../../compiler-and-translation/RT-30/RT-30-OWNED-LIFECYCLE-ROUNDTRIP.md), c1–c2 | Reconstructed bytes and entry spans of both originals, exports and returned sources in both receipts. Independently derived 512 state/event outcomes per each of eight artifacts in two runs, yielding digest agreement for 8,192 outcomes. Both same-return controls leave a live slot after the refused transfer. Recomputed all 160 timing samples as wall nanoseconds per transaction with different denominators for busy dispatch and full lifecycle. | Retain the closure for the bounded C/LLMLang/Rust caller profile over one unchanged serialized provider. |
| Fragment composition, c1–c2 | Independently recomputed all 2,170 [CF-007 finance observations](../../formal-verification/CONTRACT-FORMALIZATION-CORPUS/CF-007-NATIVE-COMPOSITION.md) and all 5,186 [CF-008 staged pipe observations](../../formal-verification/CONTRACT-FORMALIZATION-CORPUS/CF-008-NATIVE-PREFIX.md). The floor-fee change differs in 160 historical rows and 240 detailed rows. The early-success variant differs in exactly 836 short writes. The two normal candidates agree with their finite references. | Retain the closure for finite lowered traces under their explicit foreign premises. |
| [Provider selection races](../../semantic-representation/RT-35/RT-35-PROVIDER-TARGET-ORDER.md), c1–c2 | The audit confirms 48 ordinary successful query requests, ten stale refusals, six of 16 candidate-only agreements and the earlier exact Linux observations of 42 and 44. The current-revision path supplies actual authoring and commit. Retained selection reads the immutable original snapshot. Candidate-only selection produces model rows and does not drive an authoring or binding request. | Retain c1. Reopen c2 under its written requirement to interleave binding under each policy. |

## Provider policy gap

The criterion requires interleaving selection, contract edits and binding under each policy. The exact [target-order protocol](../../semantic-representation/RT-35/PROVIDER-TARGET-ORDER-01/protocol.json) names current workspace revision, retained immutable snapshot and candidate-only reference. The [maintained runner](../../semantic-representation/RT-35/PROVIDER-TARGET-ORDER-01/check.py) submits its current-revision change, refuses the obsolete second request, reruns the current read, applies refreshed operations and commits. It reads the older snapshot through an immutable scope. The cached rows feed a comparison field only. They do not select the implementation sent to a later binding boundary.

```mermaid
flowchart LR
    H[Two edit and bind histories] --> C[Current workspace revision]
    H --> R[Retained snapshot]
    H --> M[Candidate-only reference]
    C --> B[Actual refreshed bind and commit]
    R --> Q[Read published snapshot]
    M --> O[Compare cached candidate in memory]
    Q --> G[Binding consequence remains untested]
    O --> G
```

The diagram distinguishes routes that reach authoring from routes that only produce a selection observation. A retained snapshot need not become mutable to test the missing consequence. The relevant test would carry its selected implementation to a permitted consumer binding or observe that exact submission being refused after a newer edit. For the candidate-only policy the Linux x86-64 edit-first case preserves a compatible provider at 42 even though current resolution finds a tie with 43. The missing result is what the binding boundary does when presented with that candidate after the interleaved edit. The [earlier native binding report](../../semantic-representation/RT-35/RT-35-PROVIDER-REVISION-BINDING.md) checks a stale request, an ambiguity and a different incompatible provider at 41. Its evidence does not execute either untested policy route. The earlier compatibility model does distinguish missing evidence from ambiguity, and the 35-case SQLite receipt covers its own freshness and split controls.

## Scope retained by the other closures

The contract study separates round-trip fidelity, exact-roster equality and scenario sufficiency. Ambiguously adequate finite behavior cannot validate an altered contract, and the 154 typed-but-permissive cases show why the exact and scenario gates remain distinct. This audit independently recomputes verdicts from the archived finite subjects. The readers' exact rendering and diagnostic strings remain recorded producer observations.

The lifecycle receipts preserve selected raw native traces and full-run digests. The audit reproduces digests from independently reconstructed traces and verifies the retained samples against those reconstructions. It does not rerun native libraries. The earlier c1 records cover twelve cross-target wrapping routes, 48 provenance graphs and 1,152 serialized ownership scenarios. Neither study translates the whole provider or isolates a language-wide timing cost.

The fragment study records four assumed symbols for CF-007 and five for CF-008. The ordinary builds say unchecked and the verifier receipts say assumptions recorded. The Lean observations concern mathematical models and declared boundaries. The pipe read/write tape and the finance risk provider are staged, so the experimental result establishes bounded correspondence and leaves real syscall behavior, byte-slice ABI correspondence and unconditional compiler proof outside the closed criterion.

## Reproduction

Use Git and CPython 3.12.14 with both exact revisions available. The [checker](LATEST-Q3-CLOSURE-01/check.py) reads Git blobs only. It expands compressed observations in memory, uses independently implemented state and selection checks, and writes the [receipt](LATEST-Q3-CLOSURE-01/evidence.json) with exact report digests, recomputed counts and route distinctions. Hash seeds 37 and 91 reproduce the same evidence. No deployment, timed compilation, participant trial or live remote environment is used.

```sh
study=research/research-management/RT-00/LATEST-Q3-CLOSURE-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" > /tmp/llmlang-four-closure-review.json
cmp "$study/evidence.json" /tmp/llmlang-four-closure-review.json
```
