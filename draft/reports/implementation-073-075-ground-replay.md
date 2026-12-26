# U135 · Ground proofs on the twelve selected Linux packages

The [previous checkpoint](implementation-073-075-copy-replay.md) left eight direct stdlib import queries and six direct framing workspace queries. This change independently certifies nine. **Direct Z3 starts fell from 21 to 16 per clean store** across the selected twelve packages. Four checks moved into framing import. The [paired measurements](implementation-073-075-ground-replay.json) separate solver starts, certificate attempts and successful rechecks.

## Exact scope and publication

BASE is `78279221a10e0e457a26949893947dfcaa1835c1`. NEW is `c45a4f9fc02db54fd8d96bc7ea248524c117c80e`. The same two refreshed histories were read by both versions on both stores. The profile covers 153 functions and 149 selected bindings. The historical libm UNKNOWN, broader catalog, CI counts, foreign authority and final matrix are outside this measurement.

An isolated SQLite MCP session imported builtin, syscalls, stdlib and framing from BASE and committed each of the latter two workspaces. The publisher checked that all old rows remained identical and only the two verification_runs files changed per package. No proof table was added. Active stdlib went from 135 to 178 rows (130 VERIFIED), framing from 1,398 to 1,648 (1,636 VERIFIED). Stdlib now contains nine certificates for seven wires. Framing contains 53 for 50. In addition to nine new wires there are new copies of the 169-byte UTF-8 append proof and 67-byte shared framing proof. A generated provider proof is outside the framing owner's publication. The nine new payloads total 16,772 bytes including their 64-byte keys. All fit the existing local writer preference. Replay does not impose that size preference on imported certificates.

| Package | Query prefix | Predicate | Checked family or reason for solver fallback | Bytes |
| --- | --- | --- | --- | ---: |
| stdlib | 9fe78684 | clones_sequence | Element congruence | 377 |
| stdlib | 19b0cbe7 | append_initialized_byte | Conditional result and equal opaque stores | 93 |
| stdlib | feee615c | owns_c_string | Sequence search, length and separate provider discharge | — |
| stdlib | 44581003 | appends_clones_in_order | Element congruence | 507 |
| stdlib | 0564c2d5 | appends_bytes_within_capacity | Conditional updates | 159 |
| stdlib | 13051dc7 | writes_trimmed_record_suffix | 23,835-byte array script with select and store | — |
| stdlib | b096200c | moves_to_vector_tail | Element congruence | 82 |
| stdlib | abad8e8a | first_byte | Quantified array search with eleven quantifiers | — |
| framing | 640ab87e | frame_header_le | Fixed-width shifts and concatenation | — |
| framing | a948853c | sha256_bytes | Unsupported bit-vector terms | — |
| framing | 4e9086e5 | decimal_bytes | Typed local definitions and cases | 866 |
| framing | 864d9bd1 | literal_record_json | Typed local definitions and cases | 3,205 |
| framing | 57fe5aeb | recognize_record | Discriminator cases and residual | 1,641 |
| framing | b54ac41a | bundle_iteration_status | Typed local definition and cases | 9,842 |

## Why a proof works

Selector 4 in the existing fragment format selects a bounded case tree. Earlier readers decline it. The verifier derives the current typed query and uses the existing obligation, premise, provider selection, manifest and provenance checks. It expands nonrecursive definitions with lexical parameters. Every model of the script induces a model on the finite observed values. Element and array values can be assigned integer codes preserving equality within each sort. The typed grammar prevents arithmetic on those codes. Identical function arguments imply equal results. Store is opaque and no read, injectivity or extensionality law is assumed.

Small scripts exhaust up to two Boolean inputs. Large discriminator scripts split the integer x1 into 0 through 18 and a residual class. Only equality tests with those tags are false by construction in the residual class. Substitution into later terms uses asserted equalities. Every original satisfying assignment survives those substitutions. A split of a negated conjunction must cover every alternative that did not reduce to false. A leaf may omit premises, which weakens its assumptions. All selected premises come from the current script or derived congruences. Each leaf replays the existing checked arithmetic cuts to a contradiction. No external assertion, solver result or cached status supplies a premise.

Limits include 16,384 input bytes, syntax depth 48, term and DAG depth 64, 8 parameterized definitions, 32 reachable applications, 8,192 nodes, 65,536 units of term fuel per case, 20 cases and a shared traversal budget of 1,024. Unsupported terms, exhausted budgets, malformed or incomplete trees and trailing data decline the proof. The existing solver route remains available. The SAT oracle is only in tests.

## Clean public path

Each isolated arm imports, opens, verifies twice and commits each of the twelve packages. A new daemon opens and verifies each package again. All four arms use byte-identical input archives. The comparison retains imported run IDs, versions, functions, selected bindings, import maps, publication projections, sequence statuses and rule hashes, full dependency report digests and check counts. Private run IDs contain timestamps, so comparison retains their obligation and source instead of comparing private timestamps.

| Per store | Direct Z3 BASE → NEW | Boogie batches | Package rechecks BASE → NEW | Local history hits BASE → NEW |
| --- | ---: | ---: | ---: | ---: |
| Import (ten build reports) | 10 → 9 | 1 | 12 → 42 | 0 → 0 |
| First verify | 11 → 7 | 3 | 48 → 57 | 0 → 0 |
| Warm verify | 0 → 0 | 0 | 48 → 57 | 6 → 2 |
| Commit | 0 → 0 | 0 | 48 → 57 | 6 → 2 |
| Restart verify | 0 → 0 | 0 | 48 → 57 | 6 → 2 |

Import counts come from build journals, while workspace counts come from outer reports. Both report one avoided solver check per successful certificate replay. Repeats across requests and independent output checks are counted separately. NEW has 270 such rechecks across these reports, covering 57 distinct package keys. The workspace lookup counters additionally see nested output validations. Across 505 workspace lookups, hits go from 260 to 409, misses from 245 to 96. Timed checker attempts include rejected certificates in BASE. Neither attempts nor history hits measure the net change in solver starts.

The traced stdlib import went from eight to three direct starts. Framing import went from zero to four. The four exact provider wires are 9fe78684, 44581003, 0564c2d5 and b096200c. Earlier direct stdlib solves established local solver receipts. Replaying portable proofs in stdlib does not create those receipts. The separate provider checks have no owner history in that path, so the solver runs. No provider proof was silently promoted. Framing first verify went from six to two. Every other phase and package kept its direct count. The unchanged direct starts include libc and compiler import, two linux_net and three stdlib first-verify checks. Existing partial and assumption statuses remain in the per-request data.

## Validation and adverse results

The first producer and trial reader at `d8ebfa2bf4e0f04c110ec9c4b063b115be121faa` issued new certificates even in standalone provider checks with no owner history. This added proof fields to dependency reports whose full contents bind verification-context hashes. Seven report digests changed on each store. The JSON retains those differences and both discarded timing totals. The discarded SQLite arm took 596.53 s wall and 365.85 s CPU versus 573.41 s and 343.19 s in BASE. The final reader restricts new issuance to history-bearing checks. It retains all prior proof routes in standalone checks. The comparison still demands exact full dependency report hashes. BASE measurements are the original fresh arms.

The nine captured queries and exact edits are in [ground_cases.json](../build/server/tests/fixtures/ground_cases.json). Tests check the original keys, independent replay, malformed, truncated and trailing bytes, missing Boolean or discriminator cases, scope and type errors. Z3 independently returns UNSAT for each original and SAT for each mutation. In disposable publications the damage fixture swaps two complete witnesses and damages the others without changing run IDs. Both stores restore the original eight stdlib import starts and six framing first-verify starts, with exactly the original solved keys and unchanged projections. The public verdict-only receipt control now uses quantified search because byte append has a portable proof. The byte-append mutation remains a separate rejection test.

The final producer repeated issuance from the unchanged BASE archives. Across all eleven newly issued rows the obligation hashes, query keys, proof bytes, sizes and formats match the original publication. The paired readers consumed the original publication throughout. Both sets of run IDs and archive digests are preserved in the JSON.

All 45 focused Rust tests passed, including the four new ground-checker tests, history input and rule mismatches, receipt and certificate integrity, imported verdict refusal, retention, concurrent replacement and recovery. The public record, Alethe, package certificate, generation and reuse targets passed. Each store rejected three stale provider selections. Unified coverage passed. During development the old three-match assertion failed because eight stdlib obligations now match seven wires. The corrected test demands all eight, with incomplete selected inputs, changed rule, contract, implementation or query rejected for each.

## Timing limits

| Store and reader | Requests | Server CPU s | Wall s | Direct Z3 time s | Checker calls | Checker time ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| File BASE | 84 | 335.92 | 573.28 | 2.556 | 442 | 167.35 |
| File NEW | 84 | 282.44 | 347.78 | 1.433 | 445 | 478.62 |
| SQLite BASE | 84 | 343.19 | 573.41 | 1.934 | 445 | 255.52 |
| SQLite NEW | 84 | 277.86 | 344.58 | 1.628 | 445 | 417.37 |

Both corrected arms measured less server CPU and wall time. Checker time rose on both stores. These are single runs under different concurrent loads. The BASE arms overlapped two trial arms and compilation. The NEW arms overlapped each other, compilation and targeted controls. The time differences far exceed the solver time saved, so they cannot be attributed to the new proofs. CPU is daemon time excluding child solvers. Wall totals sum the 84 measured requests per arm, excluding startup and intervening inspections.

## Reproduction

Use the [Wave 6 archive recovery and build flags](implementation-073-075-wave6-reuse.md). Set BASE and NEW to absolute paths to separate conformance binaries, archives to the recovered inputs and work to an empty directory. Use pinned Z3, Boogie and checker tools. Run from NEW with Bash. The committed publications are the inputs for all consumers. Reissuing from BASE makes fresh timestamps and run IDs.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
t="$tests/stdlib_certificates_target.py"
src=draft/packages/profiles/linux-framing/stdlib
frame=draft/packages/bootstrap_spg_framing
mkdir -p "$work/prior" "$work/paired" "$work/traced" "$work/framing"
git archive 78279221a10e0e457a26949893947dfcaa1835c1 \
    draft/packages/profiles/linux-framing "$frame" | tar -xf - -C "$work/prior"
python3 -B "$tests/ground_certificates_target.py" "$NEW" "$work/publish" \
    --previous "$work/prior/draft/packages"
deps=draft/build/server/target/release/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
    --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
"$work/damage" "$src" "$work/bad-stdlib" --ground
"$work/damage" "$frame" "$work/bad-framing" --ground >"$work/framing/changed"
roots=(balance_ops calculator_ops linux_net builtin syscalls libc
    0009-syscall-hello-world stdlib bootstrap_scalar_stdio
    0001-hello-world bootstrap_spg_framing bootstrap_rust_compiller)
for store in file sqlite; do
    for mode in baseline consume; do
        bin="$NEW"
        opts=()
        if [ "$mode" = baseline ]; then bin="$BASE"; opts=(--previous-reader); fi
        python3 -B "$t" "$mode" "$work/traced/$store-$mode" --store "$store" --binary "$bin"
        arm="$work/paired/$store-$mode"
        LLMLANG_CI_CACHE_JOURNAL="$arm.ci" python3 -B "$tests/verification_maintained_cache.py" \
            "$bin" "$archives" "$arm" --wave6 --store "$store" "${opts[@]}" "${roots[@]}"
    done
    python3 -B "$t" damaged "$work/traced/$store-damaged" --store "$store" \
        --binary "$NEW" --source "$work/bad-stdlib"
    python3 -B "$tests/framing_certificates_target.py" damaged "$NEW" \
        "$work/framing/$store-damaged" "$work/bad-framing" --store "$store"
done
python3 -B "$t" compare "$work/traced"
python3 -B "$t" catalog "$work/paired"
python3 -B - "$work" <<'PY'
import sys
from pathlib import Path
from framing_certificates_target import compare_damaged
root = Path(sys.argv[1])
compare_damaged(root / "framing", root / "paired")
PY
```
