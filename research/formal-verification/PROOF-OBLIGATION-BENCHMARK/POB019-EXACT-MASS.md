# POB-019 exact output mass through four ordinary verified calls

- **Registry study:** `contract-corpus-routing`, criterion c3.
- **Experiment:** POB019-EXACT-MASS-01.
- **Baseline:** `173e7ecd67c28ca9717d7d94750e199bdf6d7bc9`.
- **Evidence:** Exact source, actual Boogie procedures, native observations and finite measure arithmetic.
- **Decision status:** No random or probabilistic language feature selected.

## Question and hypotheses

[POB-019](cases/POB-019.json) assumes a uniform four-element input
space and asks whether a deterministic coin mapping assigns
one-half of the input mass to each bit. The
[preregistered protocol](POB019-EXACT-MASS-01/protocol.json) separates
the mapper's local table from the composition claim about all four
inputs. The [ordinary source](POB019-EXACT-MASS-01/bodies.json)
implements a low-bit pattern, a high-bit pattern and a biased
pattern. The caller invokes the exact mapper with all four
arguments and returns their integer sum.

Under the stated uniform measure the output-one mass is that
sum divided by four. Since the mapper always returns a bit,
the output-zero mass is one minus the output-one mass. If the
registry drops one occurrence or the caller calls a different
provider, the local contract proof is not sufficient for the
expected sum. The same applies if deployment changes the declared
input measure.

| Observable test | Outcome | Boundary |
| --- | --- | --- |
| Verify each exact mapper and check the composed claim through ordinary authoring. | All three mappers verify their own tables. Low and high paths both verify and publish the exact tally of 2. The biased caller fails body conformance; its unchanged public refinement still checks. | Four distinct source and backend call occurrences for each caller. The exact SPG hashes retain one dependency pair because all four occurrences share it. |
| Invoke the two admitted native mapper and tally exports. | Both map the complete ordered input roster as specified and return a tally of 2. Ten native observations per replay agree with the independent oracle. | Two Linux x86-64 O3 artifacts. They are separately marked `unchecked`; ordinary proof concerns the published source. |
| Detect the biased scope and a different input measure. | The ordinary verifier confirms a source tally of 1 and refuses publication. The independent rational calculation gives one-quarter output-one mass. With weights [1/8, 3/8, 1/8, 3/8], the unchanged low pattern instead gives three-quarter output-one mass. | Exact arithmetic over explicit sample weights. No empirical sampling or linked random source. |

```mermaid
flowchart LR
    F["Exact mapper table and provider pin"] --> C["Four stored call occurrences"]
    C --> V["Ordinary tally proof and native observations"]
    M["Declared finite measure"] --> R["Compute weighted mass independently"]
    V --> R
```

The [actual captured procedures](POB019-EXACT-MASS-01/captured/)
contain all four arguments in the tally. Reading the exact
dependency table alone would lose that occurrence distinction.
The biased mapper illustrates why four separately legal calls are
also insufficient without the caller's combined result clause.
The Python reference computes rational mass directly from the
input declaration and does not consult the Toolchain verdict.

## Reproduction and limits

Use the [runner](POB019-EXACT-MASS-01/check.py), CPython 3.12.14
and the [ordinary benchmark environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts)
with the exact prepared server built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The
[ledger](POB019-EXACT-MASS-01/evidence.json) preserves the tool and
scope identities, native outputs, masses and actual body
diagnostic. It and all submitted Boogie files reproduced
byte-for-byte at seeds 37 and 91.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB019-EXACT-MASS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/captured-$seed" > "$out/$seed.json" || exit 1
  diff -qr "$study/captured" "$out/captured-$seed" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

This is exact mathematical counting for one deterministic finite
program and an explicit premise. It supplies no source of entropy,
sampling independence, runtime distribution guarantee or general
probabilistic proof. The
[corpus-wide routing criterion](../../research-management/registry/stage-1.json)
remains open. No timing or statistical sampling was performed.
Diagram and route trace were checked locally; separate technical
review and hosted rendering remain pending.
