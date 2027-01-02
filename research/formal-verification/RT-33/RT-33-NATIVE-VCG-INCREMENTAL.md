# RT-33 incremental SMT contexts for frozen typed scalar obligations

[SMT-34](../../../plan-smt.md#e-integration-independence-and-certification) calls for testing effective context and reset behavior in persistent SMT sessions. The [earlier interval experiment](../RT-07/RT-07-INCREMENTAL-SOLVER-EVIDENCE-2026-11-25.md) showed why a `check-sat-assuming` command is insufficient to identify its context. This study tests the same separation on six exact typed scalar queries used by the [native VCG adapter](RT-33-NATIVE-VCG-DIRECT-SMT.md), across two solvers and explicit full resets. It asks whether scope reconstruction yields the same decisions and checked witnesses as a fresh process.

## Scope and method

All cases use one mathematical integer `n` and exact order for a domain assertion and a typed failure predicate. The runner separately validates the typed obligation against its frozen SMT-LIB tree. A single worker per solver declares `n`, opens a frame for the domain and a nested frame for the failure predicate, checks satisfiability, and pops both frames. Two full `reset` commands clear and redeclare the expected environment during the sequence. The first full context is recreated at the end. Each persistent result is compared with its own fresh process declared with the same two active assertions. Every SAT result must carry one integer that passes the typed formula and domain checks.

```mermaid
sequenceDiagram
  participant A as Typed query driver
  participant P as Persistent solver
  participant F as Fresh solver
  A->>P: Push domain then predicate
  A->>P: Run the scoped check
  P-->>A: Return status and witness when applicable
  A->>P: Pop both frames
  A->>F: Replay the full exact domain and predicate
  F-->>A: Return fresh status and witness
  A->>A: Compare statuses and replay each witness
```

The two workers are separate processes. The driver carries the full query identity when comparing their output. A command-only cache would treat every `(check-sat)` as the same lookup. The first retained UNSAT result would then collide with the immediately following SAT case whose separately checked witness is zero. Binding the declaration and active assertions distinguishes them. A fresh process for every result avoids residual session state at the cost of rebuilding the context. The matched test compares outcomes without measuring this process cost.

## Observations

Each of Z3 4.13.3 and cvc5 1.4.2 returned three SAT and four UNSAT replies in its seven persistent checks. The matched set of 14 fresh-process queries had the same statuses. All 12 model slots replayed against the exact typed formulas. Each solver returned zero for the changed guard and `I64_MAX` for the two overflow controls in both modes. The procedures recreated the initial scope after two full resets and got the same context identity and disposition. The independent command-only control compares the first two distinct scoped hashes and retains the conflicting status and witness.

This fixed cohort compares explicit protocol operations, binding and model outcomes. UNSAT status in this fixture remains a solver observation. The [independent scalar proof replay](RT-33-NATIVE-VCG-INDEPENDENT.md) separately rederives the selected refutations. Learned-clause retention, cancellation inside a shared process, arbitrary commands, quantified profiles and production incremental integration remain open. No elapsed time or process cost is reported.

## Reproduction

Use CPython 3.12.14, Z3 4.13.3-1, cvc5 1.4.2 and the cited Git history. The [runner](NATIVE-VCG-INCREMENTAL-01/check.py) reads exact typed queries and the [receipt](NATIVE-VCG-INCREMENTAL-01/evidence.json) preserves the complete persistent stream, exact scope and request digests, executable identities and fresh-versus-incremental results. Both tested hash seeds reproduced the receipt byte for byte.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-INCREMENTAL-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$Z3" "$CVC5" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The sequence diagram was compared with the explicit frames and reference run. Hosted rendering was outside local validation.
