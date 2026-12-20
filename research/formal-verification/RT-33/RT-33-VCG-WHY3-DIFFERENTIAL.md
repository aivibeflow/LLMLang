# RT-33 paired scalar conformance through Boogie, Why3 and direct SMT

VCG-08 asks whether independent verification routes find the same defect at a fixed source and contract. The [initial paired experiment](RT-33-NATIVE-VCG-PAIRED.md) captured full Toolchain outcomes and exact Boogie and typed SMT inputs for three reference and fault pairs. This follow-up adds a named WhyML verification condition and collects comparable elapsed CLI measurements. Its scope is one signed-I64 argument and a tagged return value or overflow. The fixture includes negative-guard selection, checked increment with a narrowed input interval and saturating addition at maximum I64.

## Comparison

The Boogie route selects the exact captured body conformance procedure. The Why3 route translates only the admitted source shapes to WhyML, uses mathematical integers and explicitly checks the I64 result bounds. Its postcondition requires a success tag and the same value as the matched scalar contract. The direct routes ask for an admitted input whose outcome differs from that contract. They use the previously emitted QF_LIA conformance request. Each measured invocation asks one body conformance question. Public refinement and publication diagnostics remain in the prior live Toolchain receipt.

```mermaid
flowchart LR
  Source["Same exact scalar body and contract"] --> Legacy["Captured Boogie body procedure"]
  Source --> Why["Independent WhyML fragment and named VC"]
  Source --> Direct["Exact typed direct conformance query"]
  Legacy --> Outcome["Compare checked goal or failed conformance"]
  Why --> Outcome
  Direct --> Outcome
  Why --> Export["Replay each exported Why3 goal through Z3"]
  Direct --> Replay["Check fresh SAT witnesses with the source arithmetic"]
```

A Why3 `Valid` result corresponds here to an UNSAT refutation request. `Unknown (sat)` records a SAT result without a Why3 witness. Boogie reports a failed postcondition for the same source fault, and the earlier Toolchain replay confirms its witness. A direct SAT value is independently replayed against an integer oracle over the exact input domain. The new run explicitly replays each raw Why3 goal export through Z3 outside the measured commands.

## Outcomes

| Cohort | Boogie | Why3 | Direct Z3 and cvc5 |
| --- | --- | --- | --- |
| Three reference bodies | One selected body procedure verifies in each case | All three named goals `Valid` | Three UNSAT requests per engine |
| Three fault bodies | Each named procedure reports a failed postcondition | Three `Unknown (sat)` diagnostics | Three SAT requests per engine and six freshly replayed witnesses |
| Division control | Published in the earlier live Toolchain cohort | Outside the matched WhyML translation profile | Explicit candidate refusal in the earlier public cohort |

All six Why3-exported queries give the same SAT or UNSAT disposition when separately replayed through Z3. The scoped arithmetic oracle confirms the guarded fault at the changed cut, a wrong value or overflow for addition by two, and lost saturation at maximum I64. These results add Why3 coverage to the paired scalar experiment and complete the initial VCG-08 differential cohort. Distinct diagnostic vocabularies carry distinct evidence. In particular, the Why3 SAT-derived diagnosis has no local model witness, and a raw solver UNSAT reply remains external evidence.

## Elapsed command time

There are six measured subjects and three invocations per route and subject, for 72 elapsed samples. Each variant runs as a fresh process on one Linux x86-64 executor. The first three cyclic orders of the four routes are used per subject. The measurement uses Python's monotonic `perf_counter_ns` around the complete subprocess invocation. WhyML export, separate export replay, generation of the source files and post-timing witness checks are excluded. The startup times include the .NET Boogie process and the Debian Why3 PRoot launcher. The two direct engines receive an already emitted request. The chart therefore measures the four command routes end to end from their respective inputs. It does not isolate verification-condition generation or solver compute time.

![Minimum, median and maximum elapsed command time in milliseconds for 18 invocations per route](VCG-WHY3-DIFFERENTIAL-01/elapsed.svg)

The median elapsed times were 494.7 ms for Boogie, 408.6 ms for the Why3 launcher, 18.5 ms for direct Z3 and 7.0 ms for direct cvc5. The [raw samples](VCG-WHY3-DIFFERENTIAL-01/timings.json) give all denominators and nanosecond values. The range reflects observed executions only. This is one host and one small fixed cohort, with no confidence interval or general performance ranking. Wider coverage, installed Why3 performance and a production cutover are separate work.

The [separate Boogie package replay](RT-33-BOOGIE-355-NUGET-REPLAY.md) checks public archive identity, the installed driver and byte agreement of the named SMT requests through the two entrypoints.

## Reproduction

The [runner](VCG-WHY3-DIFFERENTIAL-01/check.py) reads the paired inputs at LLMLang revision `dad3d6c90d8970cf5a1d31472eddd05ff473095d`. Use CPython 3.12.14, Why3 1.8.0, Boogie 3.5.5, Z3 4.13.3-1 and cvc5 1.4.2. For the Why3 packaging, use the exact Debian package and PRoot/libtalloc archive hashes in the [named goal study](RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md#reproduce). Set `WHY3_BUNDLE` to that package extraction root and `WHY3CONFIG` to a fresh config path there. Run the launcher with `config detect` with the pinned Z3 first on `PATH`. The runner selects `Z3,4.13.3,` and checks the resolved solver executable. The [stable receipt](VCG-WHY3-DIFFERENTIAL-01/evidence.json) retains the WhyML and exported SMT-LIB, goal dispositions, fresh witnesses and source and tool identities. Both hash seeds regenerate the stable receipt. The chart is reproduced from the retained seed-37 timing run. New timing samples may vary.

```sh
study=research/formal-verification/RT-33/VCG-WHY3-DIFFERENTIAL-01
launcher=research/formal-verification/RT-33/WHY3-BOOGIE-ADAPTER-01/why3-debian
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$launcher" "$BOOGIE" "$Z3" "$CVC5" \
    --timings "$out/timings-$seed.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/chart.py" "$study/timings.json" "$out/elapsed.svg"
cmp "$study/elapsed.svg" "$out/elapsed.svg"
```

The diagram was compared to the request and replay routes. The SVG was rendered and visually checked with Inkscape. Hosted rendering was outside local validation.
