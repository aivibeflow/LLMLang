# RT-33 signed DIMACS rows bound to the ordered LRAT checker

[SMT-08, SMT-10 and SMT-11](../../../plan-smt.md#b-independently-certified-checker) require an exact interpretation of the formula bytes supplied with a certificate. The [ordered certificate-stream proof](RT-33-LLMLANG-LRAT-TRACE.md) starts with an explicit list of encoded clauses. The preceding fixture runner compared the stored DIMACS and the encodings outside the kernel. This follow-up introduces a narrow Lean-owned input decoder and connects runtime LRAT acceptance to the truth of the original decoded signed rows.

## Exact input profile

The formula is ASCII, at most 1,024 bytes, with a single `p cnf` header, inclusive variable bound 1 to 3, declared clause count at most 32, and one complete clause per line. Decimal fields use their canonical spelling. A clause ends with one zero, includes each variable at most once and lists literals in increasing absolute variable order. The empty clause is a line with just zero. A formula with zero clauses has just its header. Every line ends in LF. Comments, CRLF, extra whitespace, noncanonical permutations and all words after the declared rows are refused. The certificate side retains the earlier bounds of 4,096 bytes and 64 actions and the ordered RUP-only trace profile.

```mermaid
flowchart LR
  Text["Exact ASCII DIMACS text"] --> Decode["Check header, rows, signed tokens and complete consumption"]
  Decode --> Rows["Retain decoded signed rows and clause IDs"]
  Rows --> Encode["Require the ternary encoding to decode to the same row"]
  Cert["Exact LRAT proof text"] --> Check["Check the ordered action stream"]
  Encode --> Check
  Check --> Unsat["Exclude every valuation satisfying the decoded signed rows"]
```

The proof uses the canonical row equality as a local witness relating the parsed literals to the bounded representation. The earlier finite truth theorem relates the ternary clause directly to evaluation of each signed literal. The wrapper builds initial clause IDs from the original row order. Its soundness theorem excludes any valuation satisfying the decoded rows if the proof checker succeeds. This preserves formula identity without making the solver's outcome a premise. General DIMACS-permitted spellings could be supported by a checked canonicalization and permutation theorem. The tested exact profile instead refuses everything it cannot interpret without normalization.

## Results

| Cohort | Check and result |
| --- | --- |
| Three header widths × 79 ordered distinct-variable rows | An independent Python grammar oracle predicts 39 accepted and 198 refused inputs. The Lean decoder matches the full projected signed-row results in every executable case. |
| Five exact archived formulas | Lean checks the exact five decoded results by kernel reduction, including satisfiable and wrong-formula controls. |
| Additional syntax and bound controls | The zero-clause and maximum-count formulas decode. The remaining 21 controls refuse and cannot use a genuine proof to pass the wrapper. The kernel also reduces five representative boundary checks. |
| Exact paired certificates | The three positive proofs pass, and all ten archived malformed, reordered or wrong-formula cases are refused through the combined text route. |

The [Lean decoder](LLMLANG-LRAT-DIMACS-01/Dimacs.lean) proves the binding for every accepted input of this profile. The independent finite oracle distinguishes byte-level profile coverage from the structural soundness theorem. The parse input is already a Lean string, so decoding arbitrary raw bytes into valid text, production resource ownership and refinement of the LLMLang host remain open. Earlier native ordered propagation results still bind the selected machine code at its finite boundary. The combined text replay uses Lean's established LRAT parser with the previous bounded action checker. General RAT, proof formats for additional theories and production admission remain outside the result. It is a scoped checkpoint for SMT-07–12, which remains open as a group.

## Reproduction

Use CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The [runner](LLMLANG-LRAT-DIMACS-01/check.py) reads exact prior inputs at LLMLang revision `9deb9f2dd51fc9dda63c299161dbda56015cb6ba`. The [receipt](LLMLANG-LRAT-DIMACS-01/evidence.json) preserves input hashes, decoded rows, dispositions and reported axioms. The proof and fixture results use only the reported standard Lean axioms. The diagram was compared against the parser and checker stages. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/LLMLANG-LRAT-DIMACS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "$out/dimacs-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/dimacs-$seed.json" || exit 1
done
```
