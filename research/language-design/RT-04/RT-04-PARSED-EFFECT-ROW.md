# RT-04 — Parsed guarded calls, lexical handlers and bounded effect rows

PLAN §§1.4.1 and 3.1 require a joined check of source calls, control flow and effect coverage. This pilot parses a small typed candidate grammar using the Python AST and an explicit checker. A closed recursive service writes when a Boolean input is true and otherwise returns an error. A caller acquires a resource, invokes the service under a lexical write handler and releases it within a `finally` block. The proof boundary is the exact observed candidate source grammar, with no adoption of Python syntax or its general execution semantics. [Existing handler alternatives](RESEARCH-SCENARIO-37-EFFECT-ROWS-HANDLERS-AND-OBSERVATION.md) · [Earlier profile cross-check](RT-04-RT-03-CROSS-PROFILE-TRACES.md)

An **effect row** is a set of permitted effect labels for the exported boundary, optionally plus an unknown extension. The fixture has four possible labels. Unification solves an equality over their finite sets, with an explicitly allowed upper bound for the extension. The ordered trace is separate from the row. A handled write is still recorded with its payload and a handled flag. The row records whether that write escapes to the boundary.

```mermaid
flowchart LR
    S["Closed parsed typed source"] --> G["Inventory direct call and conditional sites"]
    S --> E["Evaluate all Boolean and depth inputs"]
    G --> P["Compare reachable edges and predicates"]
    E --> P
    E --> T["Record ordered effects and handled writes"]
    T --> U["Solve finite exported effect-row constraints"]
    T --> R["Independent trace, error and cleanup oracle"]
```

The candidate parser admits direct calls with a Boolean and a bounded natural argument, three explicit branch predicates, a supported lexical handler and cleanup. Recursive calls decrease the depth argument. An evaluator checks the runtime budget and carries the active handler down the nested calls.

## Results

The [source fixture](PARSED-EFFECT-ROW-01/fixture.effect.py) runs with and without the handler. Eight inputs per variant exhaust the declared domain of one Boolean and depths zero to three. An independent non-parser oracle constructs the expected branch sequence, call counts, termination disposition, effect order and payloads. All 16 executions match. Both parsed call sites are exercised and all six predicate outcomes are observed in each variant. Success and error each retain exactly one release after acquire and any writes. Four success inputs per variant generate ten writes with payload seven. The handler accounts for all ten in its variant. The corresponding ten writes in the other variant escape to the public effect boundary.

| Policy | With write handler | Handler removed |
| --- | --- | --- |
| Closed export of acquire and release | One solution with empty tail | Refused |
| Open export constrained to a possible write addition | One solution with empty tail | One solution with tail `{write}` |
| Open annotation without checking | Can admit the handled run | Provides no evidence that the missing write is covered |

Three negative source cases refuse an unsupported handler, an incompatible call signature and a recursive call without a decreasing argument. The [machine-readable ledger](PARSED-EFFECT-ROW-01/evidence.json) preserves all effects, precise call and condition occurrences, and the finite row substitutions. Complete static call inventory is checked against every execution in the declared domain. Unknown external effects, arbitrary higher-order unification, unbounded recursion and production frontends need separate evidence. The test supports a checked visible row plus exact ordered observations before reusing handler evidence. The candidate row grammar currently has finite scope and finite-set semantics. Live concurrency and capability revocation remain in separately scoped studies.

## Reproduction

Use CPython 3.12.14. The [runner](PARSED-EFFECT-ROW-01/run.py) records both source digests and all oracle comparisons. Hash seeds 7 and 37 give the same bytes. The Mermaid diagram was checked against the separate parsing, observation and constraint stages. GitHub rendering remains unverified.

```sh
fixture=research/language-design/RT-04/PARSED-EFFECT-ROW-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" > parsed-effect-row.json
cmp "$fixture/evidence.json" parsed-effect-row.json
```
