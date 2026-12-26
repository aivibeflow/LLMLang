# POB-018 exact nearest-even half-grid rounding through the ordinary Toolchain

- **Registry study:** `contract-corpus-routing`, criterion c3.
- **Experiment:** POB018-NEAREST-EVEN-01.
- **Baseline:** `173e7ecd67c28ca9717d7d94750e199bdf6d7bc9`.
- **Evidence:** Exact stored source and Boogie procedures, ordinary publication and finite native observation.
- **Decision status:** No arithmetic mode or verifier policy adopted.

## Question and profile

[POB-018](cases/POB-018.json) specifies exact mathematical halves
from −7/2 through 7/2. A nearest integer must be even when two
integers are equally close. The [preregistered experiment](POB018-NEAREST-EVEN-01/protocol.json)
represents a half by its signed numerator and compares two actual I64
implementations. The [reference](POB018-NEAREST-EVEN-01/bodies.json)
uses a truncating quotient by two and checks whether it is exact or
even. On an odd tie it adjusts one unit in the sign direction. The
mutant always adjusts on a tie, including when the nearer-to-zero
choice is already even.

The public and provided clauses require −7 ≤ `n` ≤ 7, doubled
result within one unit of the numerator, and either exact equality
or an even result. The known finite range permits spelling the
even choices as −4, −2, 0, 2 and 4. The independent oracle instead
minimizes exact rational distance over a surrounding integer
interval and uses parity only as the tie breaker. It has no
dependency on the quotient and branch sequence in the source.

| Check | Observed result | Scope |
| --- | --- | --- |
| Bind the exact body, contract and emitted procedures. | The normal source verifier checks the reference body and public refinement. Both [captured inputs](POB018-NEAREST-EVEN-01/captured/) include the signed quotient, doubled result and finite even disjunction. | Ordinary Boogie route and exact selected SPG rows. |
| Invoke the reference native output at O0/O3 for every stated numerator. | Thirty observations per replay agree with the rational oracle. | One signed native ABI, no floating-point operation. |
| Exercise the actual away-from-zero variant under the same claim. | The verifier reports a source-confirmed witness `n=5`, returning 3 where nearest-even requires 2. The commit refuses. The independent counterexample set is −5, −1, 1 and 5. | The changed body does not produce a published artifact. Public refinement of equal declarations still verifies. |

```mermaid
flowchart LR
    A["Exact signed numerator and stored contract"] --> B["Ordinary body and public refinement checks"]
    B --> C["Verified reference and native C export"]
    B --> D["Source-confirmed away-from-zero refusal"]
    E["Independent rational distance and parity"] --> C
    E --> D
```

The exact query uses the emitted signed quotient convention and
separate result/error slots. The finite native output follows the
same observed signed arithmetic. The experiment does not mix
floating-point rounding modes with the mathematical half-grid, and
the published artifact's verification status remains `unchecked`.

## Reproduction and evidence limits

Use the [runner](POB018-NEAREST-EVEN-01/check.py), CPython
3.12.14 and the [ordinary benchmark environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts).
The pinned prepared Toolchain source is
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The
[seed 37](POB018-NEAREST-EVEN-01/raw-37.json) and
[seed 91](POB018-NEAREST-EVEN-01/raw-91.json) replays retain exact
tool identities, solver bytes and native results. The
[comparison](POB018-NEAREST-EVEN-01/evidence.json) confirms identical
captured queries, finite results and dispositions. Whole O3 ELF
identity matches; O0 digest varies at the same artifact length.
The cause was not isolated.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB018-NEAREST-EVEN-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/captured-$seed" > "$out/$seed.json" || exit 1
  diff -qr "$study/captured" "$out/captured-$seed" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" > "$out/evidence.json"
```

This supplies one finite route and a checked counterexample for
[the benchmark criterion](../../research-management/registry/stage-1.json).
General floating-point rounding, a formal source-to-artifact
correspondence, other benchmark cases and separate technical review
remain open. No timings were measured. The diagram was checked
against actual decision paths without hosted rendering.
