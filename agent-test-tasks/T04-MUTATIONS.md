# T04 · Checking the helper on its full domain

**Bounded Python experiment.** Can every permitted call to [T04's public quote function](examples/T04-capped-member-discount.md) collectively exercise the full rebate rule? A deliberately premature cap escapes even this exhaustive public check. The helper admits a gross amount that the caller cannot supply.

## Experiment

Following the [RT-01 reference workload](../research/language-design/RT-01/RT-01-REFERENCE-WORKLOADS.md) approach, compare three Python implementations against a separate decision table. For a nonmember, the rebate is 100 cents from 1,000 cents of gross onward and zero below. For a member, it is 100 cents at gross 1,000–1,211, 250 cents from 3,000 onward and gross divided by 12 rounded down elsewhere. Subtract the rebate once to compute the net quote.

The reference takes the larger of the ordinary and capped member offers. Each mutant changes one rule. The first rounds the member offer to the nearest cent with ties rounded up. The second applies the cap at 2,999 cents.

Each cell gives **mismatches / inputs**. A table keeps the lone discrepancy visible alongside the thousands of rounding errors. All three checks use the same implementations. The six public examples are a subset of the quote domain.

| Python variant | Public examples | All quote inputs | All rebate inputs |
|---|---:|---:|---:|
| `reference` | 0 / 6 | 0 / 80,040 | 0 / 80,002 |
| `nearest_half_up` | 0 / 6 | 4,191 / 80,040 | 1,398 / 80,002 |
| `early_cap` | 0 / 6 | 0 / 80,040 | 1 / 80,002 |

The first rounding discrepancy is `quote(1, 6, true)`, which returns 5 instead of 6 cents. The corresponding `rebate(6, true)` returns 1 instead of 0. The early cap changes only `rebate(2999, true)`, returning 250 instead of 249. No integer quantity from 1 through 20 divides 2,999 with an integer unit price at most 2,000.

A contract requiring the exact rebate on the full helper domain excludes both mutants. A bound of 0–250 admits both. For a later LLMLang trial, require evidence of a violation at the helper for each mutant. Count each seeded defect once even if it causes thousands of mismatches. This enumeration used no LLMLang verifier or live agent. Whether the verifier detects these defects and how often agents introduce them remain open.

## Reproduction

The [input revision](https://github.com/aivibeflow/LLMLang/blob/3ca090fc97cff242a948ab04642076c3039a711e/agent-test-tasks/examples/T04-capped-member-discount.md) specifies all bounds. The [script](t04_mutations.py) visits quote inputs in ascending order of unit price (0–2,000), quantity (1–20), then membership (false, true). It visits helper inputs by gross (0–40,000) then membership. Both ranges include their endpoints. These are exact finite counts with no sampling or seed. The [archived JSON](examples/t04-mutations.json) retains counts and the first mismatch per check.

Run from the repository root with Python 3.10 or later. The recorded run used CPython 3.12.16 and script SHA-256 `249f432e65c308ff659d4894fe20a74d12ef42df40c593a93a9b21f73fe77547`.

```sh
python3 -B agent-test-tasks/t04_mutations.py | diff -u agent-test-tasks/examples/t04-mutations.json -
python3 -B agent-test-tasks/t04_mutations.py --table
python3 -B -m unittest discover -s agent-test-tasks -p test_t04_mutations.py
```

## Toolchain qualification

The [native LLMLang replay](../research/language-design/RT-01/RT-01-T04-NATIVE-QUALIFICATION.md) verifies the reference and refuses both faulty bodies under the exact helper contract. The compiled range-only variants reproduce all original finite counts and independently replay both verifier witnesses. Agent and human performance remain unmeasured.
