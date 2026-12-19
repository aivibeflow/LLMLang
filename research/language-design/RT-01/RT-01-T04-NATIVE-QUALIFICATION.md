# T04 rebate rule through the LLMLang verifier and native compiler

The [T04 workload](../../../agent-test-tasks/examples/T04-capped-member-discount.md) defines a full helper domain of gross prices from 0 to 40,000 cents, with a Boolean membership input. The public quote reaches a smaller set of gross values through multiplication of admissible unit prices and quantities. The [original Python experiment](../../../agent-test-tasks/T04-MUTATIONS.md) finds one early-cap failure outside that public reach. This study asks whether the actual Toolchain Server detects both deliberate defects and whether its diagnostic witnesses agree with native execution. An exact contract that admits either defect, or a verified witness that produces the expected correct value in the exact native body, would defeat that qualification.

## Fixed subject and comparison

Author three LLMLang helper bodies through MCP. The reference computes the larger of the ordinary threshold rebate and the capped floor quotient. The rounding mutant uses `(gross + 6) / 12`. The cap mutant returns 250 cents from gross 2,999 onward. Integer arithmetic runs over a stated nonnegative input domain. No additional precondition is introduced. For each body, compare identical domain clauses and two postcondition strengths.

- **Exact** gives the nonmember threshold and the member quotient, threshold crossover and cap across disjoint input ranges. The two quotient regions constrain `12 × result ≤ gross < 12 × (result + 1)`, using Euclidean floor on these nonnegative inputs.
- **Range only** requires that the result be in 0–250 cents. It checks an output bound and permits behavior that violates the exact rule.

The accepted weak versions are compiled as native C-callable exports. Their quote functions pin the exact helper and the caller-required bound contract. All native outputs are compared against the original separately defined Python interval oracle. The quote has a checked input domain and does not carry the full exact quote proof in this fixture. This test treats the prover's clause check, publication and native caller outcomes as different observations.

```mermaid
flowchart LR
  H["One fixed domain, three exact helper bodies"] --> C["Exact postcondition or range-only postcondition"]
  C --> V["Check each version through MCP and Boogie/Z3"]
  V --> P["Publication admits verified revision or refuses"]
  P --> N["Build range-only providers and pinned C-callable quotes"]
  N --> O["Compare all bounded inputs with interval oracle"]
  V --> W["Replay the two exact witnesses in native bodies"]
  N --> W
```

## Results

| Source body | Exact verification and publication | Range-only verification | Public examples mismatched / 6 | Public domain mismatched / 80,040 | Helper domain mismatched / 80,002 |
| --- | --- | --- | ---: | ---: | ---: |
| Reference | Verified and admitted | Verified | 0 | 0 | 0 |
| Rounding | Rejected and refused | Verified | 0 | 4,191 | 1,398 |
| Early cap | Rejected and refused | Verified | 0 | 0 | 1 |

All 480,144 bounded calls reproduce the archived discrepancy counts across the three native providers. The server replays a body-postcondition witness for each rejected exact version and records both as confirmed at source. The rounding witness is gross 1,206 for a member, expected 100 and actual 101. The early-cap witness is gross 2,999, expected 249 and actual 250. They both replay across the generated C ABI. The witnesses need not be the first mismatches under ascending enumeration. Both refused commits leave their workspaces at the candidate revision with no published snapshot. The initial exact reference and both mutant contracts report inhabited public and provider domains.

This experiment qualifies detection of these two seeded defects when the assignment's exact helper scope is represented. The range-only result illustrates successful verification against a weaker contract. Direct helper checking is required for the isolated cap error because no admitted public call supplies gross 2,999. An independently checked equivalent exact contract that permits either faulty body, or a verifier reporting an inapplicable counterexample on the matched source, would require narrowing this conclusion. The test does not measure autonomous authoring, human review, model performance or a general contract adequacy rate.

## Reproduce

The [runner](T04-NATIVE-QUALIFICATION-01/run.py) and [receipt](T04-NATIVE-QUALIFICATION-01/evidence.json) retain the revision, exact predicates, identities, diagnostics, source-replayed values, build scope and independent native outcomes. Use the locked server build, Boogie 3.5.5, Z3 4.13.3-1, CPython 3.12.14 and rustc 1.85.1 on Linux x86-64. Reproductions should agree on proof dispositions, refusal classes and counts. Fresh publication may produce different verification-history identities.

```sh
fixture=research/language-design/RT-01/T04-NATIVE-QUALIFICATION-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > /tmp/llmlang-t04-qualification.json
```
