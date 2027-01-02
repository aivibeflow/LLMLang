# RT-33 — Learning and discharging Boolean clauses across scopes

**Registry study ID** `smt-13-19-sat-search` · SAT-TRAIL-01 · 2026-12-25
**Status** Partial, supported for the measured roster. Executable and abstract
proof evidence only. No admission change or decision under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and registration

Can a reusable decision-clause solver match fresh search even after an
interruption or a change in the assumptions justifying a learned clause?
The [two-variable study](../RT-33-DPLL-TWO-BOOLEAN-REFERENCE.md) measured
splitting. The [Boolean boundary](../RT-33-SAT-BOOLEAN-BOUNDARY.md) did
not expose learning inside an external session. This trial makes each
propagation reason and rollback observable in a research implementation.

Baseline research/registry-completion-wave-1 at
`1233bb1dc2c38873df7735e62ec8f39e9300a982`. The remote branch named
work prevented a nested branch name. On work-1098-sat-dec25, git ls-remote
matched the published [protocol](protocol.md) at
`1477385e34cd8c051a9141f3d43866b7ab00f8eb` before observation.
The first mutation harness addressed a nonexistent conflict on the empty
base. Moving those two controls to cold mask 192 let the audit finish,
but it counted zero assumption discards. The [added opposite-assumption
trial](amendment-protocol.md) at `fdb3acb5d43c89fa4ff05d3680a21e39b0c0cf7f`
exposed zero pop discards. The positive frame extension at
`4e513905ac6feac1f620a3fb8eff31689f23bc91` retained every earlier
case and gate. Both amendment tips matched ls-remote before their trials.
These are development reruns. Only the complete final roster is archived.
The integration branch still needs to retain this history.

## Checks and results

The [producer](run.py) enumerates all subsets of eight full three-variable
clauses, four guarded transformations of the pinned LRAT inputs and five
additional controls. Each of 265 bases has ten queries and the last has
six extra queries. [Independent replay](audit.py) reconstructs that order,
the exact active formulas and frame contents, and all satisfying valuations.
It rejects a mismatched verdict, invalid certificate, missing event prefix,
lost scope or unmet coverage gate. [Counts](counts.json) use queries or
events as indicated. Repeated queries are dependent, with no population
inference or performance comparison.

| Open criterion | Observation and independent check | Next discriminating test |
| --- | --- | --- |
| c1 · Reference DPLL and conflict-driven search, exactness, termination and limits | All 2,656 uncapped DPLL trees, fresh CDCL traces and warm CDCL traces agreed with enumeration. Each route gave 2,234 SAT and 422 UNSAT. All 2,656 exact warm budgets succeeded. | Prove executable refinement and progress for every admitted input, including explicit capped DPLL in this profile. |
| c2 · Learning, backtracking, optimizations and independent evidence | The audit checks complete models, both DPLL branches, unit reasons and resolution to the empty clause. It verified 92 nonempty warm learned clauses and three jumps skipping a level. | Compare watched propagation, restart and deletion with these transitions and certify the implementation. |
| c3 · Assumptions, scoped clauses and interruption versus fresh runs | Warm propagation used saved reasons 421 times. One temporary lemma and one frame lemma were dropped. All 9,238 shorter warm budgets returned UNKNOWN, including 264 after learning. Every retry matched the uncapped trace. | Exercise the native session with cancellation inside conflict analysis and independently replay restored state. |

On base 264, step 10, assuming +1 implies +2 by resolution. Step 11
assumes −1 and forces −2, so carrying the learned unit would incorrectly
refute a satisfiable request. Steps 13–14 repeat that distinction across
pop. This small pair supplies the only direct positive discharge observations.
The refusal suite also tests omission, duplication, order, stale pin, subject,
verdict, incomplete and wrong models, broken proof, false lemma, wrong
jump, missing assumption and injected stale clauses.

## Why search stops and what was proved

[Search](search.py) binds only free variables. DPLL has depth at most n,
and visits both polarities at a split. CDCL resolves in reverse trail order
until only decisions remain. A nonempty learned clause is false on the
trail and becomes unit at the retained prefix. The audit checks novelty,
the top decision and the jump level. With u unused non-tautological clauses
(out of at most 3^n) and f free variables, u(n+1)+f decreases on binding
or novel learning even if the jump frees every variable. Empty resolution
ends the run. Saved clauses are justified by previous proofs in the same
or a weaker parent context. The search copies the database per call and
commits only completed, assumption-free learning. Retries use copies of
the actual post-interruption state. The producer checks frame equality
directly and the independent audit checks prefixes, retries and persisted
clauses. An event is atomic, including its full resolution chain.

[Lean](Rules.lean) proves exactness for valid abstract DPLL trees,
resolution soundness, preservation by an entailed lemma and the length
bound for runs satisfying the structural premises. [Axiom output](lean.txt)
records the dependencies. Python traces are checked separately. There is
no kernel proof of their decoding, of general clause novelty or of a
production solver. The fixed roster excludes arbitrary CNFs and timings.

## Reproduction

Use source `71dd9a05da7e17dba5ad503090ab2dcac19dd2c2` with the archived
outputs in this report commit. CPython 3.12.14, Linux x86-64 Lean 4.36.0
commit `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`, executable SHA-256
`db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00`.
Set LEAN to that executable. The runner checks the LRAT archive digest.
[Raw JSON lines](attempts.jsonl.gz) contain protocol pin, base index,
step, width, active clauses, saved clauses, DPLL tree, cold and warm logs,
ordered stop/retry pairs starting at zero, exact-budget result and saved
clauses after commit. Uncompressed SHA-256
`bee33e22b1368daa70e44b8a187c23631566a0641ce63a0aae39f7b6afbb34be`.

~~~sh
set -eu
cd research/formal-verification/RT-33/SAT-TRAIL-01
out=$(mktemp -d)
gzip -dc attempts.jsonl.gz > "$out/raw"
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B run.py > "$out/$seed"
  cmp "$out/raw" "$out/$seed"
  python3 -B audit.py < "$out/$seed" > "$out/counts"
  cmp counts.json "$out/counts"
done
"$LEAN" Rules.lean > "$out/lean"
cmp lean.txt "$out/lean"
~~~
