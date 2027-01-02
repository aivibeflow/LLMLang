# RT-33 — Cold and warm checking of an ordinary record certificate

- **Registry study** `vcg-08-paired-benchmark`, criterion c4
- **Experiment** `VCG-RECORD-CHECKER-PHASE-01`
- **Baseline** Draft #1098, `6de89b69ef3b4bad73126441299ebdd29230b9ef`
- **Result** The stock Toolchain generated a complete proof and rechecked it on a warm request for the same revision. The strict changed claim failed with a source-confirmed witness.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)

## Question and prior comparison

Can a maintained source-to-checker route qualify a complete ordinary construction obligation and separate its checker cost from the solver work in cold and warm verification? The [paired phase benchmark](RT-33-VCG-PHASE-BENCHMARK.md) used detached Lean checking. The [certificate phase study](RT-33-VCG-CERTIFICATE-PHASE.md) timed Carcara on two point projections. The [composition study](RT-33-VCG-COMPOSITION-PHASE.md) distinguished checked contradiction evidence from cache reuse for invariant compatibility. The [recent ordinary construction receipts](VCG-ORDINARY-CONSTRUCTION-RECEIPT-PHASE-01/REPORT.md) measured a different U8 initializer and ordinary trusted-solver memo reuse. This follow-up uses a two-field constructor, a one-symbol claim change, and the maintained optional certificate lane. Its warm positive phase executes an actual checker.

The [protocol and source](VCG-RECORD-CHECKER-PHASE-01/) were published at `ab573578`. The precise observation code was published at `c4aeb76858d551e4e6089532e900def6138996c0` before qualification. The separately run [qualification transcript](VCG-RECORD-CHECKER-PHASE-01/qualification.json) and its [audited decisions](VCG-RECORD-CHECKER-PHASE-01/qualification-audit.json) were published at `905041697a0e65b1640cf7959dd2f9f9c1018040` before the timed batch. Git confirmed the remote registration before either run. The original published release binary supplied Carcara 1.2.0 at the digest used in the earlier certificate studies.

## Exact source and qualification

The ordinary constructor stores a U8 argument in `items` and initializes `reserved` to zero. The positive invariant is `items >= reserved`. The changed claim requires `items > reserved` with exactly the same authored body. An independent oracle enumerates all 256 U8 inputs. It predicts no positive violation and one strict violation at `items = 0`. The structural compatibility check reasons about independent fields and remains satisfiable for both claims. The negative concerns the exact constructed state.

The checker candidate contains the U8 range constraints and the negation of the full substituted invariant. The auditor independently resolves the stored record and typed rule and reconstructs those exact assertions. It compares them with the emitted Z3 assertion block and with the complete QF_LIA file passed to both cvc5 and Carcara. It reconstructs the certificate query key from the language registry identity and exact wire. The producer's complete payload, the checker input and the persisted successful obligation carry the same proof bytes.

| Qualification | Pinned Carcara result | Ordinary result |
| --- | --- | --- |
| Exact positive proof on its own construction query | Exit 0, `valid`, empty stderr | Certificate retained and publication succeeded |
| Same proof on the actual changed-claim query | Exit 1, `invalid`, original negated premise absent | Exact source at input 0 produced `(items, reserved) = (0, 0)`. Publication refused with `VerificationFailed`. |

The direct checker qualification uses the ordinary proof bytes and both exact assertion scopes without waived rules. The negative query comes from the actual Toolchain request. Its normalized checker input wraps the exact captured assertions in the same QF_LIA header and check footer as the production certificate lane.

```mermaid
flowchart LR
    S["Stored constructor and exact invariant"] --> V["Ordinary workspace proof preparation"]
    V --> Z["Compatibility and construction assertions"]
    Z --> C["Cold positive solves and exports Alethe"]
    C --> K["Carcara checks the exact query and proof"]
    Z --> R["Warm positive rebuilds checker input"]
    R --> K
    K --> P["Exact ordinary certificate and publication"]
    Z --> F["Strict claim gives witness at zero"]
    F --> J["Ordinary publication refusal"]
```

## Matched phases and cost

Six pairs per claim used a fresh local JSON catalog followed by a same-daemon repeat of the **exact revision**. Claim order alternated by pair. The qualification pair is separate. CPU affinity was CPU 0 on a shared Linux x86-64 host, with no OS page-cache flush. Both phases of each pair persisted the same construction obligation and context identity. All six positive cold requests started two Z3 checks, one cvc5 proof export and one Carcara check. The six warm positives showed one ordinary state verdict hit for compatibility and one checked local-history replay for construction. They started no Z3 logical checks or cvc5 exports. All six cold negatives started two Z3 checks. Their repeats reused compatibility but reran the rejecting construction check. The negative route issued no proof, and all six commits were refused.

Times are **median [min, max] milliseconds**, with six observations in each applicable cell. A dash indicates that phase did not run.

| Phase | Positive cold | Positive warm | Strict cold | Strict warm |
| --- | ---: | ---: | ---: | ---: |
| Total ordinary verify RPC | 519.81 [245.23, 599.32] | 112.95 [70.94, 158.27] | 226.69 [186.59, 322.66] | 36.14 [17.49, 66.29] |
| Workspace obligation preparation | 65.03 [30.62, 140.59] | — | 57.95 [34.69, 71.90] | — |
| Z3 request/reply spans | 36.43 [16.35, 104.35] | — | 39.56 [21.16, 45.92] | 4.95 [3.13, 7.40] |
| cvc5 solve and proof export | 22.31 [10.57, 32.74] | — | — | — |
| Carcara check | 8.06 [2.69, 9.11] | 6.29 [4.33, 11.03] | — | — |

![Elapsed-time medians and ranges by available phase](VCG-RECORD-CHECKER-PHASE-01/phases.svg)

The two chart panels use distinct scales. Preparation is the actual stock journal boundary for workspace obligations. The source encoder has no independent span for this route, even though the warm positive rebuilds the checker query. Native encoding time remains unmeasured. The Z3 span includes request/reply transport. cvc5 search and proof export share a command. Child timings include launch and parse startup. The independently measured RPC total includes all stock verification work and instrumentation overhead. These values are observed ranges, not claims about one engine's relative speed.

| Memory boundary, KiB | Positive cold | Positive warm | Strict cold | Strict warm |
| --- | ---: | ---: | ---: | ---: |
| Daemon high-water mark | 31,436 [31,056, 31,616] | 31,556 [31,056, 31,768] | 31,292 [31,132, 31,936] | 31,378 [31,192, 31,936] |
| Live Z3 high-water mark | 23,500 [23,496, 23,504] | 23,500 [23,496, 23,504] | 24,398 [24,392, 24,400] | 24,522 [24,516, 24,524] |
| cvc5 child peak RSS | 7,168 [7,168, 7,168] | — | — | — |
| Carcara child peak RSS | 5,692 [5,680, 5,780] | 5,692 [5,688, 5,692] | — | — |

Daemon and live Z3 memory are cumulative process peaks read at request exit. The positive warm Z3 memory is a retained process peak. Child RSS comes from `wait4` and covers each command lifetime. These separate maxima cannot be added to get a whole-tree simultaneous peak. There is no stock per-encoder peak RSS boundary.

The positive construction assertion block was 100 bytes. Its checker query was 138 bytes and its proof payload was 175 bytes, unchanged on warm replay. The strict query's assertion block was 99 bytes and the normalized input was 137 bytes. Cold compatibility assertion blocks were 204 and 203 bytes respectively. The [audit summary](VCG-RECORD-CHECKER-PHASE-01/summary.json) additionally reports transport lengths and the exact context identities. The [raw samples](VCG-RECORD-CHECKER-PHASE-01/samples.json.gz) preserve cache counters, child diagnostics and exact solver and checker inputs.

## Criterion boundary and reproduction

This experiment supplies a genuine paired checker phase for one complete ordinary construction obligation. **c4 remains open** for a separately observed stock encoding boundary and other applicable workload families. The smallest missing test for this route is a maintained measurement span around typed state-job-to-SMT serialization, including the warm re-encoding before certificate replay. The current evidence gives that boundary's byte length but no latency or independent memory figure. The cvc5 search/export split and whole-tree simultaneous peak were also unavailable in this observation. No product change was required for the reported certificate verification.

Use the exact executable hashes in the protocol, Python 3.12.14 and Linux x86-64. The server, library and dependency-lock trees match the pinned baseline. Obtain Carcara from the recorded official asset and verify its SHA-256 before running. The [capture runner](VCG-RECORD-CHECKER-PHASE-01/capture.py) qualifies the exact proof before entering timing mode, and the [auditor](VCG-RECORD-CHECKER-PHASE-01/audit.py) independently checks publication, solver transport, complete proof binding and stats. Supply absolute binary paths `SERVER`, `Z3`, `CVC5`, and `CARCARA`, plus a new local output directory `OUT`.

```sh
set -eu
study=research/formal-verification/RT-33/VCG-RECORD-CHECKER-PHASE-01
registration=c4aeb76858d551e4e6089532e900def6138996c0
mkdir -p "$OUT"
python3 -B "$study/audit.py" "$study/qualification.json" "$CARCARA" > "$OUT/qualification-audit.json"
cmp "$study/qualification-audit.json" "$OUT/qualification-audit.json"
python3 -B "$study/audit.py" "$study/samples.json.gz" "$study/qualification.json" "$CARCARA" > "$OUT/archived.json"
cmp "$study/summary.json" "$OUT/archived.json"
python3 -B "$study/chart.py" "$OUT/archived.json" "$OUT/phases.svg"
cmp "$study/phases.svg" "$OUT/phases.svg"
timeout 180s python3 -B "$study/capture.py" "$SERVER" "$Z3" "$CVC5" "$CARCARA" \
  "$OUT/replay.json" "$registration" --qualification "$study/qualification.json"
python3 -B "$study/audit.py" "$OUT/replay.json" "$study/qualification.json" "$CARCARA" > "$OUT/replay-summary.json"
```

The archived audit reproduced byte-for-byte under Python hash seeds 37 and 91 in a clean detached checkout. A [fresh clean replay](VCG-RECORD-CHECKER-PHASE-01/clean-replay.json.gz) repeated all six pairs per arm with identical qualified evidence and gate outcomes. Its timings are kept separate from the registered batch. The transition checker passed with zero new verdicts. The registry checker reported the pending study link (`new report has no study`). Timings and process RSS vary on a fresh run. The captured proof and checker acceptance are scoped to the exact workload. They do not establish general generator or checker soundness.

The subsequent [detached constructor encoding slice](CONSTRUCTION-ENCODER-SLICE-01/REPORT.md) timed the extracted assertion generator independently; it does not fill the missing maintained in-RPC encoding or memory boundary.
