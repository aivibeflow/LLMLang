# RT-33 LLMLang-hosted finite clause entailment

[SMT-07 and SMT-08](../../../plan-smt.md#b-independently-certified-checker) ask how a native LLMLang checker can validate certificate steps independently of solver search. The [bounded LRAT baseline](RT-33-LRAT-CHECKER-BASELINE.md) checks ordered LRAT propagation in Lean. This experiment implements the finite entailment rule in an LLMLang scalar function and exercises it on the same exact propositional formulas and certificate files. It tests the boundary between semantic entailment and the ordering of RUP hints, where RUP means reverse unit propagation.

## Rule and native boundary

A formula with at most three Boolean variables has at most eight valuations. Bit `i` of a clause mask is set when valuation `i` makes that clause true. For an addition step, the harness intersects the masks of its live hint clauses to form the premise mask. The native function accepts exactly when every bit set in the premise mask is also set in the proposed conclusion. The empty clause has mask zero. If all hints hold on every model of the original formula, an accepted addition also holds on every original model. Deleting a live identifier preserves that invariant for the remaining clauses. A final accepted empty clause therefore excludes all models in the finite valuation space. The [Lean model](LLMLANG-LRAT-MASK-01/Mask.lean) checks the digit extraction, bit correspondence, implication condition and empty-conclusion consequence. The host parser, live-clause table and composition argument remain part of the surrounding evidence boundary.

```mermaid
flowchart LR
  Frozen["Pinned DIMACS and LRAT input bytes"] --> Host["Host decoder and live hint table"]
  Host --> Mask["Eight-bit clause and premise masks"]
  Mask --> Native["Verified-range LLMLang scalar function"]
  Native --> Replay["Replay additions and require terminal empty clause"]
  Lean["Lean proof of mask entailment"] --> Compare["Exhaustive native truth-table comparison"]
  Native --> Compare
  Frozen --> Strict["Established ordered LRAT checker"]
  Replay --> Control["Check the permuted-hint control"]
  Strict --> Control
```

The [body](LLMLANG-LRAT-MASK-01/entails.body.json) tests digits with division and subtraction on I64 inputs in `[0, 255]`. A direct remainder operator control is refused by the pinned scalar frontend. The quotient-based body passes the normal Toolchain verifier and publishes through its local package flow. The production contract requires the input bounds and a return in `[0, 1]`. The stronger entailment property comes from the separate finite ABI comparison and Lean theorem, with each of the exact signed source identities and binaries bound in the receipt.

## Observations

| Check | Result |
| --- | --- |
| Complete native domain | All 65,536 pairs per optimization agree with the independent subset check. Each optimization accepts 6,561 pairs. O0 and O3 have identical observation digests. |
| Three original certificates | The LLMLang-backed semantic replay accepts the opposing units, two-variable exclusion proof and three-variable implication proof, including the original deletion actions. The established ordered checker accepts all three. |
| Nine archived negative controls | The semantic replay preserves all nine refusals, including the wrong formula, wrong premises, a deleted hint, incomplete ending and malformed text. |
| Permuted final hints | Placing a two-literal clause first in the final hint order makes the established checker refuse the proof. The finite conjunction of all three hints still entails the empty clause, so the LLMLang-backed semantic route accepts the step. |

The permuted-hint control distinguishes these interfaces. The implemented rule checks semantic entailment for this small universe. Ordered LRAT format validation remains with the established checker. A candidate full LLMLang checker still needs a qualified parser and live-clause implementation, ordered unit semantics and broader independent artifact correspondence. This study performs no SAT search, certificate-policy promotion or production verification change.

The [ordered LLMLang follow-up](RT-33-LLMLANG-LRAT-ORDERED.md) implements a bounded ternary propagation step and replays the exact reordered control with the expected refusal.

The raw O0 ELF differs across two runs in the GNU build-ID descriptor and the six-character temporary directory suffix in a diagnostic string in `.rodata`. The [observed ELF ledger](LLMLANG-LRAT-MASK-01/elf-observations.json) preserves the exact raw digests and half-open changed byte ranges. The replay receipt hashes all bytes after replacing only those two metadata regions when the string is present. It separately hashes the complete `.text` section. The O3 artifacts agreed byte for byte. Normalized image identity and exact runtime observations are recorded separately.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and the [pinned research Toolchain environment](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). It supplies the server, Boogie 3.5.5, Z3 4.13.3 and native build tools. The [runner](LLMLANG-LRAT-MASK-01/check.py) verifies previous source and fixture identities at LLMLang revision `1503de1957607137bdfb3ab724006845d3c5fdcd`. Its [receipt](LLMLANG-LRAT-MASK-01/evidence.json) retains the exact source and contract identity, executable digests, per-profile outcomes and Lean reports. The four theorem reports use `propext` and `Quot.sound`. The two original runs reproduced the normalized receipt. Use `--artifacts` with a new temporary subdirectory to retain full ELF files when checking byte differences. The diagram was checked against the verification routes. Hosted rendering was outside local validation.

The [original body and runner](https://github.com/aivibeflow/LLMLang/tree/e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c/research/formal-verification/RT-33/LLMLANG-LRAT-MASK-01) are preserved at `e6e13777`. The current runner reads `canonicalBody` from the [JSON record](LLMLANG-LRAT-MASK-01/entails.body.json). The hash in `input_sha256.native-source` covers the decoded UTF-8 bytes including the final line feed. The Toolchain receives the trimmed body. Changing JSON whitespace alone leaves the source identity intact.

The archive comparison below requires the original tool binaries. If a local rebuild changes their digests, compare the two fresh outputs with each other and inspect the full difference against the receipt. Report tool identity changes separately from any changes in the source, proofs, ELF observations or certificate results.

```sh
study=research/formal-verification/RT-33/LLMLANG-LRAT-MASK-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    --artifacts "$out/elf-$seed" > "$out/lrat-mask-$seed.json" || exit 1
done
cmp "$out/lrat-mask-37.json" "$out/lrat-mask-91.json" || exit 1
cmp "$study/evidence.json" "$out/lrat-mask-37.json"
```
