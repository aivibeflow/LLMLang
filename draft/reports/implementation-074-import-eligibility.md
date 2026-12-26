# U035 and U009 imported call evidence

The [prior dependency replay](implementation-074-named-dependencies.md)
found 275 imported triples, of which 134 had a stored local
`call_compatibility` row. This check covers the remaining **141**.
It counts (caller implementation, selected implementation, required
contract) once per owning selection. It excludes the 602 historical
labeled rows and does not touch the archived bootstrap stdio package.

The [test](../build/server/tests/named_import_eligibility.py) imports
the seven affected selections and their exact providers into separate
File and SQLite catalogs and calls ordinary MCP `verify_workspace`.
It enumerates canonical package reference locations independently and
matches each to the exact target, provider version and imports, binding,
signature, retained and public contract rules, implementation and
callable boundary. It recalculates each dependency verification v3
context, excluding the diagnostic fields added after hashing. The
[ledger](implementation-074-import-eligibility.json) commits to the
ordered site and context digests. The optional details output lists
each triple. A verified history row or graph edge alone cannot pass.

Both stores matched all seven roots. The exact receipt is
`af175b0e94d1a9d32dbece601cc389bd88ebd954abef0a560fb10f28016ea64b`.
The two scalar example roots returned VERIFIED. Both bootstrap roots
and the three stdlib selections returned PARTIALLY_VERIFIED. All 141
triples carry separate dependency compatibility evidence. Zero relied
solely on a historical run or were exempt from dependency admission.
No missing required check or production defect was observed in this set.
The 63 pairs that depend on the abort premise remain conditional.

## Classification

| Separate dependency evidence | Triples | Canonical references | Scope |
| --- | ---: | ---: | --- |
| Boogie provider and public refinement | 9 | 9 | Scalar application helpers |
| Z3 sequence checks without primitive assumptions | 69 | 246 | Extend, push and bounded append |
| Z3 sequence checks depending on abort | 47 | 194 | Vector clone |
| Registered terminal primitive | 16 | 25 | Trap |

The 474 references yield 487 target-specific checks per store. The
portable diagnostic helper has 14 registered target checks. All other
sites are scoped to Linux x86-64. These are source checks. No other
platform was executed. Repeated uses of a reference table entry in
dispatch steps do not create additional contract sites.

* The nine scalar triples use the exact retained public declaration
  for the modular caller proof. The dependency gate checks the selected
  implementation and identical scalar contract IR. Both the caller body
  and public refinement passed. Typed source analysis excluded all five
  scheduling effects. These functions use scalar inputs and outputs.
  They confer no syscall, buffer or descriptor authority.
* The four exact sequence signatures distinguish borrowed clone inputs,
  mutable vector outputs, a moved element and exclusive bounded allocation
  append. The checker requires both body conformance and public refinement
  on the selected provider, matching the contract, rule and predicate.
  Clone retains the abort assumption. A sequence proof does not certify
  a general scheduling summary, allocator, runtime or escaping loan.
* The trap interface has an empty public contract. Verification constructs
  the abort call in a temporary proof view and records the selected
  primitive boundary as ASSUMED. The required effect is process termination
  with the sole outcome `aborts_process`. The check rejects success without
  the exact primitive assumption. The terminal primitive itself is unproved.

## Caller coverage and controls

Counted by triple, 99 have separate caller sequence checks, nine
have modular scalar checks and 33 have empty caller contracts without
behavioral postconditions. The last group comprises 30 compiler pairs
and three decimal Text abort pairs. These dependency checks do not
establish the complete behavior of the compiler or of decimal formatting.
No evidence was taken from the old bootstrap stdio snapshot. The earlier
stale stdio import remains outside these seven roots.

In both stores, reversing the real pipe caller's creation test left the
dependency check successful and rejected the caller proof. Independently
replacing the selected scalar pipe result implementation with a constant
zero failed its own proof. Both commits were refused in each store.
The independent checker also rejects changed provider version, boundary,
site, target and contract with an old context, and one family-specific
omission per root (missing sequence proof, effect exclusion or abort
assumption).

## Run

From the repository root on Linux x86-64 with the branch's configured
verification tools, run

```sh
(cd draft/build/server && cargo build --locked --features unified-conformance --bin llmlang-server)
python3 -B draft/build/server/tests/named_import_eligibility.py draft/build/server/target/debug/llmlang-server --details /tmp/import-triples.json
```

The focused run combined the preceding exact MCP graph captures with
14 fresh verification responses from clean Git imports. The script
performs both steps in one session per root and store. The combined
path was additionally replayed for pipe_frame on both stores. Six
independent receipt mutations per root and store gave 84 refusals.
The receipt digests are exact for the tested registry, selected versions
and verifier inputs. The comparison reuses accepted tool evidence where
the verifier allows it. It never interprets historical solver status as
a current proof. No catalog, runtime, cache or target policy changed.
