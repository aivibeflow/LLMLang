# POB-033 — Ordinary proof of finite undo-journal observations

**Registry study ID:** contract-corpus-routing · c3

**Research item:** POB-033-ORDINARY-JOURNAL

**Status:** Completed for the exact bounded source transition, ordinary claims and archived local correspondence

**Decision status:** Exploratory

**Baseline:** f26265f06552d5b84cd64d3db69ffda442ce066d, with ordinary Toolchain source a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1

**Evidence type:** Executable ordinary Toolchain, actual Boogie inputs, bounded hosted observations and exact archived file-history join

**Updated:** 2026-12-20

## Problem and hypotheses

[POB-033](cases/POB-033.json) asks whether an undo record supplies the exact prior value before a tentative increment and whether failed updates restore that value. Successful updates must preserve one increment. Can the ordinary Toolchain check those two obligations independently when the source exposes the prepared value, current store, pending undo and reply separately?

The ordinary verifier admits the reference with both claims. Two bodies preserve exact prior preparation but fail the completed rollback guarantee. The ignore-undo body leaves the tentative value and clears the undo. The return-only body returns the old value while leaving the tentative value and an outstanding undo. An independent wrong-prior mutation fails preparation alone. The exact ordinary requests, finite ABI observations and earlier detached process histories can be compared without combining their guarantees.

## Formal model and assumptions

The exact state is one old integer in {0, 1, 2}, a potential increment, a Boolean journal-availability assumption and a success/failure case. The stage selector exposes snapshots before preparation, after preparation, after tentative update, after commit, after restoring the old value with undo still present, and after clearing it. It also exposes both completed request outcomes. The commit checkpoint requires success and the two recovery checkpoints require failure. The full ordinary claim admits 33 combinations. Six missing-availability probes observe the source's ordinary refusal outcome without falling inside the claimed domain.

The encoded return contains the prepared prior, preparation marker, pending marker, store value and optional update reply. The prior field records what was prepared even at a later stage with the journal cleared. The encoding assigns independent digits to these observations, allowing the audit to check O1 without requiring agreement on the reply or terminal store. O2 specifies the complete observation at every checkpoint.

```mermaid
flowchart LR
    A["Observe old state before prepare"] --> B["Prepare exact old value"]
    B --> C["Observe tentative increment with undo present"]
    C --> S["Success clears undo and preserves increment"]
    C --> F["Restore old state while undo is present"]
    F --> E["Finish rollback with undo cleared"]
    C --> I["Ignore undo leaves increment and clears undo"]
    C --> R["Return-only replies old while tentative state remains"]
```

These are logical stages within the authored transition, selected by an input to inspect the corresponding observation. The diagram also identifies the same field distinctions in the independent local process receipt. The ordinary source performs no durable file mutation.

## Prior art and alternatives

The [detached undo-journal experiment](POB033-JOURNAL-RECOVERY.md) observed actual synced state and undo files before and after process exits. Its evidence includes 30 exact histories and no ordinary proof-route results. A related [commit-marker experiment](POB-037-COMMIT-MARKER.md) observes a different protocol in which a staged value need not overwrite the old one before publication. A pure result alone can be adequate for the historical POB-033 value projection. To distinguish actual rollback from reporting the old value while recovery remains pending, this source returns observed store state and undo state alongside the reply.

## Experiments and method

**Fixture:** [Protocol](POB-033-ORDINARY-JOURNAL/protocol.json), [canonical source records](POB-033-ORDINARY-JOURNAL/bodies.json), [ordinary runner](POB-033-ORDINARY-JOURNAL/check.py), [actual captured Boogie files](POB-033-ORDINARY-JOURNAL/wire/), [independent audit](POB-033-ORDINARY-JOURNAL/audit.py), and the [earlier process receipt](POB033-JOURNAL-RECOVERY-01/evidence.json).

**Tool versions:** CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. The raw receipts pin exact executable and source bytes.

**Expected output:** Exit zero, reproducible audit and submitted query bytes, matching native values and separately retained image digests.

The ordinary authoring runner reads back the exact body and contract identities, captures generated body and refinement procedures, and preserves the saved obligation records. The independent checker interprets those captured procedures within their finite arithmetic fragment and compares their admitted domain against the independent checkpoint table. For every admitted input it evaluates the actual postcondition on each carrier integer from −1 through 1,024 with both success and error tags. This separates O1's prior-value requirement from O2's exact state and reply. A normal hosted C artifact exercises the three published bodies at each of O0 and O3, one image at a time.

The historical join validates the older case, protocol, worker and receipt identities and recomputes canonical file hashes. It compares observed store, live undo and update reply for all 30 histories. For 12 with pending undo, the logical terminal recovery checkpoint supplies the prior value for comparison with the archived fresh recovery readbacks. Three interrupted recovery views also match the restored-value checkpoint with undo still present. Terminal snapshots with no pending undo are checked against an unchanged value. No local process operation was relaunched in this study.

## Completion criteria and observations

| Scoped subject | Result in ordinary verification | Agreement and witness |
| --- | --- | --- |
| Exact reference, O1/O2 | Body conformance and public refinement both verified. Required commit succeeds. | Zero failures across all 33 admitted observations. |
| Ignore undo, full claim | Body rejects. Public refinement of the equal declared contracts verifies and required commit refuses. | O1 holds on 33/33 and O2 fails on all three completed-failure values. With old zero, stored and returned values remain one and undo is absent. |
| Return old only, full claim | Body rejects. Public refinement verifies and required commit refuses. | O1 holds on 33/33 and O2 fails on all three completed-failure values. With old zero, the reply is zero while store remains one and undo remains pending. |
| Both rollback controls, exact unchanged bodies under O1 alone | Both body and public roles verify. The narrowed claims publish. | Separately admitted negative bodies provide the hosted comparison. Their O2 failures remain visible in the audit. |
| Wrong saved prior, exact O1 only | Body rejects. Equal-contract refinement verifies and required commit refuses. | All 27 observations after preparation violate O1. The source-confirmed cut immediately after preparation stores prior one for old zero. |

Each native mode contributes 39 carrier values per variant, with 33 admitted and six outside-assumption probes. All 234 rows per seed agree with the independent candidate semantics and both artifacts report unchecked. This finite count describes the exposed observations. It does not measure physical effects or failure probabilities. The [audit ledger](POB-033-ORDINARY-JOURNAL/audit.json) and [seed 37](POB-033-ORDINARY-JOURNAL/evidence-37.json) and [seed 91 receipts](POB-033-ORDINARY-JOURNAL/evidence-91.json) retain raw hashes, exact witnesses and the separate history mapping.

## Limitations and decision boundary

The ordinary checker verifies the authored scalar state projection, including O1 before tentative observation and O2's distinction between completed rollback and a pending recovery. The archive records actual local process exits, exact store and undo contents, and 60 completed recovery invocations under its own fixture. Matching fields establishes the shape correspondence. No compiler or proof result here establishes persistent storage semantics, write ordering across interruption, multiple writers or behavior after power loss. The [Stage 1 criterion](../../research-management/registry/stage-1.json) remains open for the corpus under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Reproduction and traceability

Run from the repository root with the recorded binaries and .NET and Z3 runtime libraries. The exact O3 image repeats. The O0 digests differ and are retained independently. Their difference was outside the audit.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-033-ORDINARY-JOURNAL
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/$seed-wire" > "$out/$seed.json" || exit 1
  PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$out/$seed-wire" \
    > "$out/$seed-audit.json" || exit 1
  cmp "$out/$seed-audit.json" "$study/audit.json" || exit 1
  diff -r "$out/$seed-wire" "$study/wire" || exit 1
  diff -u <(jq -S 'del(.native[].elf_sha256)' "$out/$seed.json") \
    <(jq -S 'del(.native[].elf_sha256)' "$study/evidence-$seed.json") || exit 1
done
```

Both seeds reproduced exact submitted files, the finite audit and the archive join. The diagram was checked against the stages and witnessed state. Hosted Mermaid rendering and independent human peer review were not performed.
