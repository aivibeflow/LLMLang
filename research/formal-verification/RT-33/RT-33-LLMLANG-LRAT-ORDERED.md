# RT-33 ordered RUP propagation in a bounded LLMLang checker

[SMT-07 and SMT-08](../../../plan-smt.md#b-independently-certified-checker) require a native certificate checker and checked semantics. The [earlier native entailment pilot](RT-33-LLMLANG-LRAT-MASK.md) checked which Boolean valuations survive a set of hint clauses. It exposed a hint-order control that the semantic rule accepts and the established LRAT checker refuses. This follow-up implements the ordered propagation rule itself in LLMLang for clauses over up to three variables, with at most one polarity per variable in a clause. It tests the exact archived certificate cohort, including the reordered control.

## Mechanism

The partial assignment and each clause have three ternary digits. Assignment digits mean unassigned, false and true. Clause digits mean absent, negative and positive. A hint literal is eligible if it occurs in the clause and its variable is unassigned or already has the matching value. The [LLMLang function](LLMLANG-LRAT-ORDERED-01/propagate.body.json) returns a new assignment when exactly one literal is eligible, including unchanged state for a satisfied unit. It returns separate conflict and non-unit markers for zero and multiple eligible literals, respectively. The host starts by negating the proposed clause, resolves the ordered live hint identifiers and calls the native rule once per usable hint, stopping at the first conflict or non-unit result.

```mermaid
flowchart LR
  Text["Exact DIMACS and LRAT fixtures"] --> Decode["Bounded text decoder and live clause table"]
  Decode --> Negate["Assign the negated proposed clause"]
  Negate --> Hint["Consume the next live hint in order"]
  Hint --> Step["Native ternary propagation"]
  Step -->|One eligible literal| Hint
  Step -->|Conflict| Accept["Accept this addition"]
  Step -->|Non-unit or exhausted hints| Refuse["Refuse this addition"]
  Accept --> Ending["Require one terminal empty clause"]
```

The numeric implementation extracts ternary digits using division and subtraction. For assignment and polarity digits `a` and `p` in `{0,1,2}`, the quotient `((a-p)^2+3)/4` is zero when the digits agree and one otherwise. Combining that test with the corresponding zero test on `a` computes the eligible polarity. The [Lean model](LLMLANG-LRAT-ORDERED-01/Ordered.lean) compares this arithmetic implementation with a literal-based rule over all 729 partial-assignment and clause pairs. It also proves the finite one-hint property over 5,832 assignment, clause and complete-valuation triples. A satisfying valuation compatible with the incoming assignment remains compatible after an accepted step, and a conflict excludes every such valuation. An invalid hint gives a refusal rather than imposing a new assignment.

## Results and remaining scope

Native Toolchain verification and publication succeeded for a bounded I64 contract. The ABI replay covers all 729 pairs at each of O0 and O3, and both levels return the same results as the separate literal interpreter. The [receipt](LLMLANG-LRAT-ORDERED-01/evidence.json) binds the exact source and ELF code/outcome digests. The production verifier establishes the declared I64 input and result bounds. The stronger ordered property is checked by the finite Lean rule and exhaustive ABI comparison.

The three original certificates pass the new replay. The nine original negative controls refuse at the same stages as the established checker. The reordered final proof now refuses because its first hint in the final addition is non-unit under the empty assignment. This closes the known order discrepancy in the admitted profile. The host enforces live identifiers, the terminal empty addition, at most 64 actions and printable ASCII up to 4,096 bytes. Within this profile the ordered native step handles no duplicate variable occurrences. Full LRAT parsing, RAT steps, arbitrary clause and assignment widths, the proof of the host's action-stream composition, and production checker admission all remain open.

The [bounded stream proof](RT-33-LLMLANG-LRAT-TRACE.md) checks the abstract action composition and exact accepted fixtures for this native replay. Host implementation refinement remains a separate obligation.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and the [pinned research Toolchain environment](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](LLMLANG-LRAT-ORDERED-01/check.py) checks exact fixture and helper inputs at `f1347aa72a414223383bac524d60f6dc222686ac`, compiles the proof, runs the established Lean checker on the same text and uses the ordinary local Toolchain to build both optimizations. Its two Lean results report `propext`. ELF identities use the [previous normalization rule](RT-33-LLMLANG-LRAT-MASK.md#observations) for the GNU note and the diagnostic scratch suffix. Both original seed runs produced identical receipts. The flowchart was checked against the replay and terminal scopes. Hosted rendering was outside local validation.

The [original body and runner](https://github.com/aivibeflow/LLMLang/tree/e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c/research/formal-verification/RT-33/LLMLANG-LRAT-ORDERED-01) are preserved at `e6e13777`. The [JSON record](LLMLANG-LRAT-ORDERED-01/propagate.body.json) retains the entire original body, including its final line feed. As in the original replay, `native_source_sha256` covers the trimmed UTF-8 body submitted to the Toolchain.

The ordered runner uses the ELF reader from the [mask runner](LLMLANG-LRAT-MASK-01/check.py). It checks that the only changes from the pinned helper are the switch to the JSON record, extraction of `canonicalBody` and hashing of the decoded source. The receipt records the actual helper digest in `inputs["mask-check.py"]`. The comparison below verifies the historical digest, substitutes the current digest in memory and requires all other fields to match. This final comparison assumes the original tool binaries. If a local rebuild changes tool digests, inspect and report those differences separately.

```sh
study=research/formal-verification/RT-33/LLMLANG-LRAT-ORDERED-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/lrat-ordered-$seed.json" || exit 1
done
cmp "$out/lrat-ordered-37.json" "$out/lrat-ordered-91.json" || exit 1
python3 -B - "$study" "$out/lrat-ordered-37.json" <<'PYTHON'
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

study, replay = map(Path, sys.argv[1:])
expected = json.loads((study / "evidence.json").read_bytes())
helper = study.parent / "LLMLANG-LRAT-MASK-01/check.py"
original = subprocess.check_output(["git", "show", f"{expected['revision']}:{helper}"])
assert sha256(original).hexdigest() == expected["inputs"]["mask-check.py"]
expected["inputs"]["mask-check.py"] = sha256(helper.read_bytes()).hexdigest()
assert json.loads(replay.read_bytes()) == expected
PYTHON
```
