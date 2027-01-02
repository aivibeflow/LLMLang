# RT-33 — Countdown termination support and missing obligation history

- **Registry study** `vcg-04-modular-generation`, c3 and c4
- **Experiment** `VCG-TERMINATION-ADMISSION-01`
- **Integrated baseline** PR #1098 head `177bc554cf9553ba13c4c1878bf10200becc8f9f`
- **Outcome** Stock verification regenerated required functional obligations after history loss. The tested ordinary U8 profile refused the countdown during authoring.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)

## Question and registration

Can an ordinary Toolchain workspace express a source-bound rank for a finite countdown, and can it distinguish a missing required obligation or an older verified body receipt from current verification evidence?

The [protocol](VCG-TERMINATION-ADMISSION-01/protocol.json), [bodies and contracts](VCG-TERMINATION-ADMISSION-01/fixtures.json), and integrated baseline were published on the study branch at `b01a33b723665a25d791a0430fbce0c355050da3`. The ordinary runner was published at `b82ccf4acc4e0e5b2470b532ef4c1f6dca5cd112` before both initial seeds. Git independently confirmed each registration on the remote before its observations.

The initial straight-line control used a bare expression the scalar front end refused. The initial stale receipt also pointed to a function absent from the test workspace. At `2c5e287d5db4f32b7b53c67e4678a93bf83c20d9` the protocol registered an explicit scalar return, moved the opaque termination predicate to that otherwise valid body, and added matched controls in which both function revisions are present. Both seeds were repeated. The resource response exposes the deletion precondition as `content_hash`. The runner initially used the row identity, although schema validation stopped before checking that value. At `3ba17e561e4652fe0203e536b22fbb47aaaa2cb2` the runner used the returned content hash, froze the prototype, and repeated the ordinary batch on both seeds. The raw archives retain all three attempts per seed.

The preceding [RT-33 modular wave](RT-33-VCG-MODULAR-WAVE.md) exercised an iterator's combined first-observation query and tested exact self-call authoring. The [loop rule study](RT-33-NATIVE-VCG-LOOP.md) distinguishes finite-exit correctness, progress and well-founded decrease. This batch exercises a separate scalar loop authoring boundary and stock admission over a fixed ordinary functional obligation, including a selective deletion with the exact current source retained.

## Ordinary U8 authoring and verification

Each arm used a new ordinary workspace on the pinned Toolchain. The correct countdown sets `remaining = n`, decrements on each positive head, and returns `remaining` when the guard becomes false. The stutter control leaves `remaining` unchanged. The wrong-exit control uses the same decrement and returns one at the exit. None of the loop subjects was executed.

| Probe | Observed boundary |
| --- | --- |
| Straight-line `return 0u8;` with `result == 0` | Authoring, preview and commit succeeded. The stored obligations were body conformance and public refinement. |
| Countdown, stutter and wrong exit with `result == 0` | The scalar body front end refused the mutable local at line 1, column 7. All three workspaces stayed at revision zero. |
| Explicit `decreases` rule with `remaining` | The public operation schema rejected the unknown rule kind before body translation. |
| Straight-line body plus `ensures terminates(n)` | Ordinary authoring refused the invalid scalar contract expression. |

The five refusal arms sent no solver query and reached neither preview nor commit. The stock scalar profile exercised here has no admitted source-bound termination obligation for these subjects. This identifies a concrete entry-point prerequisite before a checked rank can be compared to an emitted obligation. It does not establish that every edition or internal lowering route refuses every loop.

## Ordinary admission after selective history loss

The separately supported control was a pure F64 function with a singleton precondition, the bit representation of 1.0. The reference returns its argument. The negative returns positive zero. The result must match its original argument exactly. The auditor derives the reference result and the counterexample independently from the stored body and the one admitted input. It checks the obligation identities, public binding, reported before/after history, and the actual Z3 requests.

The public `remove_object` request used the exact row identity and the content hash read from the ordinary resource endpoint. The ordinary schema returned `InvalidArguments` for the derived `verification_obligations` table, leaving the obligation and linked run records present. To exercise the verification boundary after a loss, the capture runner used disposable copies of the server's JSON catalog. It removed the selected derived body row and its linked runs and left all source, selection, contract and other table contents unchanged. The fresh server then processed standard MCP inspection, preview and commit. Each fault copy started without a proof cache or owner-private provenance. The old positive receipt remained under its original identity wherever present.

```mermaid
flowchart LR
    A["Ordinary authored source and recorded body history"] --> B["Public deletion probe"]
    A --> C["Disposable JSON catalog copies"]
    B --> D["Derived table rejected by the edit schema"]
    C --> E["Intact, omitted, or older body history"]
    E --> F["Stock verify and commit"]
    F --> G["Match source bindings, queries and disposition"]
    H["Registered scalar source and independent oracle"] --> G
```

In the retained-source cases, both functions had the same contract and remained in the workspace. Only the negative body supplied the public implementation. The older positive history was therefore structurally valid evidence for its own stored function, while the negative publication still required checking its separately selected body.

| Cold control | Current body history at start | Preview observation | Commit |
| --- | --- | --- | --- |
| Exact reference | Present | Verified after five Z3 queries | Published |
| Reference with omission | Absent | Regenerated the original body identity and verified on the same five query bodies | Published |
| Negative with omission | Absent | Regenerated the negative body identity and confirmed the counterexample after five queries | `VerificationFailed` |
| Negative with dangling reference history | Older verified row present, its exact caller absent | Validation refused the dangling caller before any query | `ValidationFailed` |
| Negative with retained older caller and intact current history | Present | Confirmed the counterexample after seven queries | `VerificationFailed` |
| Same retained-source negative with current history omitted | Older verified row and exact caller present | Regenerated the current negative body identity and refused it on the same seven query bodies | `VerificationFailed` |

The retained-source preview also checked the older body as a separate verified subject. The fresh previews did not reuse package or locally trusted runs. This comparison distinguishes structural rejection of a dangling caller from a structurally valid older result coexisting with regeneration of the required current result. Reference cold and omitted histories each sent five queries, and the retained-source matched calls each sent seven. The normalized request comparison removes only timeouts from the check packets. Raw streams retain the original limits and commands. This tests behavior under local JSON history fault injection and standard verification RPCs. The public edit route still refuses direct removal.

## Isolated countdown prototype

The [prototype](VCG-TERMINATION-ADMISSION-01/prototype.py) recognizes the three exact loop templates in a narrow grammar. Its role identities bind the source bytes, language version, exact signature, functional contract, rank selection and one of four role labels. A finite checker separates an enabled body's representable step, a nonnegative rank, strict decrease at the step, and the value at a functional exit. The checker ranges over all 256 U8 states. In this restricted model an enabled subtraction is representable, and the body step has no call, side effect or unmodeled failure.

| Source and measure | Decisive role outcome |
| --- | --- |
| Countdown, `remaining` | All four roles verified and the prototype admitted the receipt set. |
| Countdown, `255 - remaining` | Strict decrease failed at state 1. |
| Stutter, `remaining` | Strict decrease failed at state 1. The enabled body still has a representable step. |
| Wrong exit, `remaining` | Both rank roles verified. Functional exit failed at state 0. |

The strict prototype gate refused a missing role, a duplicate, stale rank, stale body and changed verdict on unchanged inputs. These checks rederive the complete inventory and compare each receipt against its freshly computed local rule outcome. The separate [Lean rules](VCG-TERMINATION-ADMISSION-01/Rank.lean) establish countdown exit, representability and decrease on an active head, the rank bounds, and each counterexample. Five statements report no axioms. The general decrement statement uses Lean's reported standard axioms. The proof covers the mathematical model. The source recognizer, prototype harness, ordinary Toolchain translation and compiled machine execution are different evidence boundaries.

## Remaining criteria

| Criterion | Supported evidence | Smallest remaining test |
| --- | --- | --- |
| **c3** Emitted modular call, loop and recursion obligations | Ordinary tooling accepted the straight-line control and surfaced a concrete syntax and contract boundary for the countdown. The prototype distinguished progress, decrease and functional exit. | Support a source-bound loop input and rank in ordinary authoring, then compare each emitted entry, progress and rank obligation against an independent checker on the same stored loop. Repeat the comparison with exact recursive occurrences under a maintained recursive profile. |
| **c4** Invalidation after changed or missing obligations | Stock floating-point verification rederived the selectively omitted required body obligation with the same source, profile and expected inventory. The retained older function's exact receipt did not replace the current negative result. | Once the ordinary termination route exists, remove its required rank role or present older rank evidence after a source or measure change. Check that the required ordinary gate regenerates and checks the new role or refuses admission. Prototype results are local evidence for the proposed rule. |

Both criteria remain open. The experiment keeps the existing production build and admission policies.

## Reproduction

Read [the archived audit](VCG-TERMINATION-ADMISSION-01/audit.json) and the [prototype decisions](VCG-TERMINATION-ADMISSION-01/prototype.json). The [experiment directory](VCG-TERMINATION-ADMISSION-01/) contains both seeds for the initial, amended and final runs, and [Lean's output](VCG-TERMINATION-ADMISSION-01/lean.txt). The auditor compares final receipts against the authored shapes and derives expected outcomes independently of their reported summaries. It also compares matched exact query transcripts and checks that each rejected body has the expected observed witness. Timings, transient workspace IDs and per-run receipts are preserved in raw data where present and omitted from the repeat comparison.

Use Linux x86-64, Python 3.12.14, Lean 4.36.0, Z3 4.13.3 and Boogie 3.5.5. The pinned server was built with Rust 1.85.1 for the preceding study. The server, library and locked build inputs are byte-equivalent between that build's source and the integrated baseline. The relevant executable SHA-256 values and Git tree pins are in the protocol. Supply absolute paths for `SERVER`, `Z3`, `BOOGIE`, and an output directory `OUT` outside the checkout. Use the pinned Lean toolchain.

```sh
set -eu
study=research/formal-verification/RT-33/VCG-TERMINATION-ADMISSION-01
registration=3ba17e561e4652fe0203e536b22fbb47aaaa2cb2
mkdir -p "$OUT"
lean "$study/Rank.lean" > "$OUT/lean.txt"
cmp "$study/lean.txt" "$OUT/lean.txt"
python3 -B "$study/prototype.py" > "$OUT/prototype.json"
cmp "$study/prototype.json" "$OUT/prototype.json"
for seed in 37 91; do
  python3 -B "$study/audit.py" "$study/raw-$seed.json.gz" "$OUT/prototype.json" > "$OUT/archived-$seed.json"
  cmp "$study/audit.json" "$OUT/archived-$seed.json"
  PYTHONHASHSEED="$seed" timeout 180s python3 -B "$study/capture.py" \
    "$SERVER" "$Z3" "$BOOGIE" "$OUT/raw-$seed.json" "$registration"
  python3 -B "$study/audit.py" "$OUT/raw-$seed.json" "$OUT/prototype.json" > "$OUT/audit-$seed.json"
  cmp "$study/audit.json" "$OUT/audit-$seed.json"
done
```

The two archived audits, two fresh seed replays, prototype decisions and Lean output reproduced from a clean detached checkout. The transition checker verified zero new criterion verdicts against the pinned integrated head. The registry checker reported the pending study link (`new report has no study`).

Q1 and Q2 are supported by the preregistered inputs and full observed roster. Q3 has an independent source/result audit and Lean model checks. Q4 is partial under the unchanged criteria. Q5 provides the branch report and raw evidence for the integrating wave. Registry linking and the interim Sol Medium review belong to the integration owner. The diagram was checked against the recorded request boundaries.
