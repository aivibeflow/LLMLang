# RT-08 · Which T04 helper inputs can a caller exercise?

**Status:** Completed for the finite T04 Python model. The coverage reporting question remains open.

**Baseline:** [main at be347c58](https://github.com/aivibeflow/LLMLang/tree/be347c582717020759c73394784dc86ec78c85f4)

**Evidence type:** Executable finite enumeration

## Question and existing evidence

Can checking every valid quote establish coverage of the rebate helper? The
[T04 assignment](../../../agent-test-tasks/examples/T04-capped-member-discount.md)
requires exact results for both functions. The [seeded cap experiment](../../../agent-test-tasks/T04-MUTATIONS.md)
found a one-cent error that escapes all 80,040 quote inputs. This study counts
the helper inputs the caller can reach, including inputs on which both
implementations agree.

## Model and results

For either membership flag, `quote(u, q, member)` passes `(u × q, member)`
to `rebate`. Integer prices span 0–2,000 cents, quantities 1–20 and helper
gross amounts 0–40,000 cents, all inclusive. Different purchases can send
the same input to the helper.

**RT08-T04-1.** Across both flags, the 80,040 quote inputs reach **36,508 of
80,002 distinct helper inputs** (45.63%). The remaining 43,494 are unreachable
through this caller. The table counts each flag separately. Both flags have
identical reachability because membership passes through unchanged.

| Gross cents | Quotes per flag | Distinct reachable per flag | Missing per flag |
|---|---:|---:|---:|
| 0–2,000 | 7,209 | 2,001 | 0 |
| 2,001–2,998 | 2,589 | 828 | 170 |
| 2,999 | 0 | 0 | 1 |
| 3,000 | 10 | 1 | 0 |
| 3,001–40,000 | 30,212 | 15,424 | 21,576 |
| Total | 40,020 | 18,254 | 21,747 |

**RT08-T04-2.** For each flag, only a price of 1,499 and quantity of two
reach 2,998 cents. Ten price and quantity pairs reach 3,000. None reach
2,999. Only the member case at 2,999 differs under `early_cap` (250 instead
of 249). The nonmember rebate is 100 in both implementations. Exactly one
of the 43,494 unexercised inputs distinguishes this mutant.

**Independent check.** A separate agent constructed a bit mask of multiples for each quantity and took their union. For a gross ceiling `g`, summing `min(2000, floor(g / q)) + 1` over quantities `q` counts purchases including zero. Differencing these totals at interval boundaries reproduced the purchase counts. All ten CSV rows agreed. Both methods assume the same T04 bounds and call mapping. The table keeps the flags, exact intervals and distinct denominators visible.

## Method and reproduction

**Fixture:** [T04 Python control](../../../agent-test-tasks/t04_mutations.py), digest checked below.

**Tool versions:** CPython 3.12.14 on Linux x86-64. No sampling or random seed.

**Expected output:** Exit zero and the CSV below on standard output.

From the repository root, enumerate purchases and independently invert the
mapping for every gross amount. A quantity contributes exactly one purchase
if it divides the amount and the resulting price is within bounds. The two
checks share the declared bounds. The control compares the mutated rebate
with a separate interval oracle. Each incorrect rebate changes the net price
by the same magnitude, so the CSV counts all affected quotes by weighting
each helper error by its number of purchases. A direct run of the original
control checks the resulting witness and total quote error count.

```sh
PYTHONOPTIMIZE=0 python3 -B - <<'PY'
from collections import Counter
from hashlib import sha256
from pathlib import Path
from runpy import run_path

source = Path("agent-test-tasks/t04_mutations.py")
assert sha256(source.read_bytes()).hexdigest() == "249f432e65c308ff659d4894fe20a74d12ef42df40c593a93a9b21f73fe77547"
control = run_path(str(source))
trial = control["measure"]("early_cap")
assert trial["quote"]["total"] == 80040 and trial["quote"]["failures"] == 0
assert trial["rebate"]["first_mismatch"] == dict(inputs=[2999, True], expected=249, actual=250)
counts = Counter(u*q for u in range(2001) for q in range(1, 21))
for g in range(40001):
    assert counts[g] == sum(g % d == 0 and g // d <= 2000 for d in range(1, 21))
assert (counts[2998], counts[2999], counts[3000]) == (1, 0, 10)
print("member,first_cent,last_cent,quotes,reachable,missing,helper_errors,quote_errors")
for m in (False, True):
    errors = {g for g in range(40001)
              if control["rebate"](g, m, "early_cap") != control["expected_rebate"](g, m)}
    assert errors == ({2999} if m else set())
    for lo, hi in [(0, 2000), (2001, 2998), (2999, 2999), (3000, 3000), (3001, 40000)]:
        gross = range(lo, hi + 1)
        hits = sum(g in counts for g in gross)
        failures = errors.intersection(gross)
        print(int(m), lo, hi, sum(counts[g] for g in gross), hits, len(gross)-hits,
              len(failures), sum(counts[g] for g in failures), sep=",")
PY
```

```csv
member,first_cent,last_cent,quotes,reachable,missing,helper_errors,quote_errors
0,0,2000,7209,2001,0,0,0
0,2001,2998,2589,828,170,0,0
0,2999,2999,0,0,1,0,0
0,3000,3000,10,1,0,0,0
0,3001,40000,30212,15424,21576,0,0
1,0,2000,7209,2001,0,0,0
1,2001,2998,2589,828,170,0,0
1,2999,2999,0,0,1,1,0
1,3000,3000,10,1,0,0,0
1,3001,40000,30212,15424,21576,0,0
```

## Alternatives, recommendation and limitations

Should a coverage report distinguish the inputs exercised by callers from
those covered by a helper's own contract? For [CQ06](../../../plan-contract-quality.md#cq06-define-the-compiler-and-server-coverage-report),
report both. A caller check measures integration. A single direct test of
`rebate(2999, true)` catches this mutation cheaply but leaves other gaps.
For this finite task, compare every direct helper result with the independent
rule and retain both sides of the cap as regression cases. Larger domains
may need a proof over the declared inputs.

## Draft impact and next check

No architecture decision follows from this result. The counts depend on these
bounds and this call mapping. A new caller or changed price limit requires
recomputation. See [DEP-013](../../research-management/RESEARCH-DEPENDENCY-MAP.md#3-directed-dependency-register) for the observation and coverage boundary.

The next experiment should check whether the LLMLang verifier rejects
`early_cap` under the exact contract while a range-only contract admits it.
No live agent, compiler or LLMLang verifier ran in this comparison.
