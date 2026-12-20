# RT-33 public Sudoku SMT-LIB submission replay

The [SMT benchmark protocol](SELF-HOSTED-SMT-RESEARCH.md#required-solver-and-checker-benchmark-cohort) calls for a sourced SMT-LIB subset with independent oracle labels. The [frozen evidence cohort](RT-33-SMT-EXACT-COHORT.md) covers other fixtures. This study adds three public, non-incremental QF_LIA submissions and verifies their exact formulas. QF_LIA is quantifier-free linear integer arithmetic. The subset tests signed ordering, affine bounds and status metadata through two archived executables and a separate Lean oracle.

## Source and scope

The [SMT-LIB benchmark page source](https://github.com/SMT-LIB/SMT-LIB.github.io/blob/800f6432de3a1ffe50c6f970d858bba4ae4dddaa/benchmarks.shtml) identifies [Zenodo](https://zenodo.org/communities/smt-lib) for official releases from 2023 onward and [StarExec](https://www.starexec.org/starexec/secure/explore/spaces.jsp?id=239) for historical releases. The current executor saw CONNECT 403 and curl exit 56 for HEAD probes to each. An origin HTTP response was unavailable. The [SMT-LIB submission repository](https://github.com/SMT-LIB/benchmark-submission-2022/tree/81a39628827f61fbd74c6f3e67feb5c1b740d2f0/non-incremental/QF_LIA/20220307-SMPT/Sudoku-PT-AN01) provides accessible Git blobs at an exact revision. Submission provenance and official release membership require different evidence. Only the former was verified for these three files.

Nicolas Amat, Bernard Berthomieu, Silvano Dal Zilio and Didier Le Botlan generated the fixtures with SMPT for reachability queries on Sudoku-PT-AN01 from the Model Checking Contest 2021. Each unchanged file retains its source, status and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) metadata. The selected siblings share the same small base constraints and give two SAT witnesses and one UNSAT refutation. The selection was based on formulas short enough for complete human review and a common structure, so agreement on these three cases cannot estimate corpus-wide behavior. The sample totals 3,091 source bytes.

## Independent labels and replay

Each script asserts nonnegative integers for `Cells_0_0`, `Columns_0_0`, `Rows_0_0`, `Board_0_0_0` and `a1`. Columns and rows equal cells, and board plus cells equals `a1 = 1`. The last assertion gives the case-specific guard. The runner verifies every source byte before matching the declarations, ordered assertions, check command and logic to the independent [Lean formalization](SMT-LIB-SUBMISSIONS-SUDOKU-01/Oracle.lean). This exact structural correspondence is implemented in Python and reviewed against the Lean statement. The theorem checker trusts Lean's kernel and imported definitions. The two finite witnesses use no axioms. The two unbounded integer refutations report `propext` and `Quot.sound`.

```mermaid
flowchart LR
    Repo[Pinned submission commit and Git blobs] --> Files[Three unchanged SMT-LIB scripts]
    Files --> Match[Exact command and operand match]
    Match --> Lean[Lean witnesses and refutations]
    Files --> Z3[Z3 4.13.3]
    Files --> CVC[cvc5 1.4.2]
    Lean --> Receipt[Receipt records separate verdicts and checked labels]
    Z3 --> Receipt
    CVC --> Receipt
    Files --> Swap[One derived guard operand swap]
    Swap --> Match
    Swap --> Z3
    Swap --> CVC
```

The diagram shows parallel evidence paths for each admitted query. The derived control follows the same structural and solver replays, carries its own byte identity and retains the original SAT annotation to test a metadata disagreement.

| Case | Guard and independent label | Z3 and cvc5 |
| --- | --- | --- |
| [RC-02](SMT-LIB-SUBMISSIONS-SUDOKU-01/RC-02.smt2) | `¬(2 ≤ cells)` means `cells < 2`. SAT with `(cells, columns, rows, board, total) = (0, 0, 0, 1, 1)`. | Both return SAT and exit 0. |
| [RC-04](SMT-LIB-SUBMISSIONS-SUDOKU-01/RC-04.smt2) | `3 ≤ board` and `cells ≥ 0` force the sum to be at least 3. UNSAT. | Both return UNSAT and exit 0. |
| [RF-03](SMT-LIB-SUBMISSIONS-SUDOKU-01/RF-03.smt2) | `cells ≥ 1`, `columns ≥ 1`, `rows ≥ 1`. SAT with `(1, 1, 1, 0, 1)`. | Both return SAT and exit 0. |
| Derived operand swap | `¬(cells ≤ 2)` forces `cells ≥ 3`; `board ≥ 0` conflicts with the sum of 1. UNSAT under Lean's refutation, with inherited SAT annotation. | Both exit 1. Z3 prints UNSAT followed by an annotation error. cvc5 prints an error naming both expected SAT and computed UNSAT. |

All three upstream status fields match their independent labels. Both solvers report the derived annotation disagreement as a failed process. This matters for LLMLang because source metadata, mathematical oracle and transport status must each survive ingestion. Z3's first output line alone would classify this failed process as a regular UNSAT result. The external runs give differential verdicts. The Lean statements supply concrete models or full integer refutations for this fixed slice, with the Python source match linking each statement to the exact script. No formal model of the Python correspondence or general SMT-LIB parser is provided. General release acquisition, a representative licensed split, certificate admission, and independent review of the benchmark cohort remain open.

## Reproduction

Use CPython 3.12.14 and the exact archived Linux x86-64 Z3, cvc5 and Lean executables identified in the [machine receipt](SMT-LIB-SUBMISSIONS-SUDOKU-01/evidence.json). The [runner](SMT-LIB-SUBMISSIONS-SUDOKU-01/check.py) verifies SHA-256, Git blob IDs, the query-to-oracle correspondence and each tool's exit and output. With `--fetch`, it compares each vendored script against the pinned public raw URL. Offline replay uses the same byte checks against the vendored files. To reproduce the transient source-access observation, issue `curl -sSI --max-time 8 -o /dev/null -w '%{http_connect} %{http_code} %{exitcode} %{url_effective}\n'` for each release link above. The observed CONNECT, origin and exit fields were `403 000 56` for both.

```sh
study=research/formal-verification/RT-33/SMT-LIB-SUBMISSIONS-SUDOKU-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$Z3" "$CVC5" "$LEAN" --fetch \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

Both hash seeds produced byte-identical receipts. The result is a finite replay table with no performance measurements. The diagram was compared against the runner and evidence, with hosted rendering outside local validation.
