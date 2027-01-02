# RT-33 paired obligations and ordinary construction encoding

**vcg-08-paired-benchmark · VCG-FAMILY-MATRIX-01 · partial c3 and c4 · 2026-12-25**

The stock and instrumented Toolchain agree on the stored Tray constructor,
proof and rejecting witness. Warm verification still encodes the claim.
All three optional projections separated the same 16 valid and 20 faulty
claims, with different diagnostic strengths. This supports a narrow
construction result under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and ADR-083. No product or cutover decision follows.

## Protocol and independence

The baseline is #1098 at `9e3bb2b35b58a4df4dd5627b1d60a0aa1af069af`.
[Protocol](protocol.md), [fixed inputs and witnesses](cases.tsv) and
[span definitions](instrument.py) were pushed to work-1098-vcg-benchmark-dec25
at `846f56e924f696d2fe9b202d988ce494d7e5fd3f` and confirmed by git
ls-remote before observation. The first disposable build omitted embedded
docs, examples and RFC and failed compilation. Commit
`3b8ab245dde8b35cf0de0a4bc3cb81f2989592e6` includes those build inputs
and the collectors. No probe observations preceded the repair. Stock capture
and optional projection collection began after registration and before the
collector publication. No fixture, limit, decision rule or span changed.

The [prior ordinary study](../RT-33-VCG-RECORD-CHECKER-PHASE.md) supplies
the exact stored operation, MCP client, stream observers and independent
source, proof, witness and publication auditor. The two measured server
binaries derive from the same locked sources. One has three extra Rust
timing calls in a disposable source copy. For each build an excluded
qualification pair precedes six alternating positive/strict pairs, each
arm with fresh catalog and exact same-revision repeat. The ordinary
auditor enumerates U8, reconstructs the actual assertions and certificate
key, checks the stored evidence, and reruns Carcara on the exact and
changed claims. [Negative tests](negatives.py) reject missing, repeated,
stale, wrong-subject and verdict-flipped ordinary records.

## c3 · matched scope and omissions

[Raw exports and CLI replies](matrix.gz) contain 36 single-obligation
interval claims × 3 routes × 2 passes. The hand-authored first failing
input or absence of one is independently checked by exhaustive Python
evaluation. The oracle found 20 failures, including 255 for U8 increment
and 0 for strict construction. [Recomputation](verify.py) checks roster,
order, commands, exact regenerated exports and raw diagnostics. A [separate parser](decode.py) evaluates each emitted claim and checks
the full set of failing inputs against Python, including domain bounds.
The serializer is shared for byte regeneration. All three routes use Z3 and share one
projection, so agreement cannot detect every translation fault.

| Scope | Observed contrasts | Unverified boundary |
| --- | --- | --- |
| Local, 15 | Assertions, input restrictions, assignment branches, add, divisor, narrowing, error coverage and infeasible bounds | Full arithmetic error execution and source extraction |
| Composition, 7 | Good and faulty provider, stronger precondition, changed result, preserved or unconstrained field and missing premise | Linked provider selection, actual dependency and foreign evidence changes |
| Control, 9 | Initiation, preservation, exit, descent, stuttering and partial invariant | Full loop generation and total correctness. Missing invariant and recursive source are unsupported on all three adapters, six planned abstentions without CLI attempts |
| Generation, 3 | Dead/live path and width limit | Actual production omission detection |
| Deployment, 2 | Same U8 range and substituted Tray claim in each CLI, plus both ordinary arms | Managed tools masked by proot. No clean machine image or external publish path |
| Admission | Ten local inputs on a real ordinary proof | No production injection or external policy implementation |
| Incremental | Exact ordinary replay and nine local cache scenarios | No production edit sequence or rebuilt dependency graph |

Per route and pass 36/36 projections were emitted, zero missing or extra,
zero unexpected dispositions, false admissions or observed false rejections.
Each pass returned 16 successes per route. Direct Z3 returned 20 sat,
Boogie gave 20 failed assertion diagnostics and Why3 gave 20 Unknown (sat).
There were no command errors, timeouts or cold/warm disposition changes.
Unknown and failed proof diagnostics do not certify a counterexample.
The independently enumerated witnesses establish scope only for the given
intervals. No external certificate or native production count is inferred
from these 216 commands. The [summary](summary.json) gives all witnesses,
counts and byte and time ranges. The 756 rejected manifest mutations
cover seven changes per distinct export, including missing/duplicate
records, quantifier and polarity metadata, subject, wire and numeric
bound. This checks exact equality in the harness. A wrong generated
claim consistent with its own manifest could still pass.

[Local evidence and cache raw results](controls.json) show one admission
out of ten. Carcara accepted the original, refused corrupt, truncated,
other-claim and changed-assumption inputs. The local policy refused absent
proof, stale subject and injected unknown, timeout and crash before checking.
One of nine lookups hit. Seven single-field metadata edits invalidated
the receipt, and the poisoned payload failed replay. The 17 fresh cvc5
exports and checks include eight fallback solves and nine rebuild controls.
All recovered the same proof on the fixed query. The edits change cache
identity only. They cannot demonstrate a changed program or checker.

## c4 · measurements

[Stock](stock.gz) and [probe](probe.gz) each contain 24 timed verify RPCs.
Every positive commit succeeded and every strict commit was refused with
VerificationFailed and a verification witness at items = reserved = 0.
Cold runs performed two Z3 checks. Warm runs reused compatible state,
then rechecked the positive certificate without solving or repeated the
strict Z3 construction query. Positive/strict construction blocks were
100/99 bytes and compatibility blocks 204/203 bytes. The positive
138-byte checker input and 175-byte proof stayed identical.

Median milliseconds from six samples per cell follow. The [full summaries](summary.json)
include minima, maxima, counts and process high-water marks in KiB. A dash
means no call. The stock encoder has no independent timer.

| Probe | Workspace generation | Construction encoding | Z3 RPC | cvc5 search + export | Carcara | Total RPC | Daemon peak KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Positive cold | 56.74 | 0.09452 | 58.44 | 27.26 | 30.36 | 4305.92 | 33116 |
| Positive warm | — | 0.09033 | — | — | 22.11 | 332.20 | 33166 |
| Strict cold | 70.47 | 0.10292 | 82.24 | — | — | 3745.79 | 32982 |
| Strict warm | — | 0.11602 | 13.52 | — | — | 69.82 | 33064 |

The encoder sum includes argument and field preparation, predicate
substitution and negated assertion formatting. It excludes certificate
packaging and compatibility encoding. Total includes other server work
and observers, excluding commit. Daemon and live Z3 peaks are cumulative.
Child wait4 peaks are separate lifetime observations. These are neither
per-stage allocation peaks nor a simultaneous tree peak. The optional
matrix times Python obligation preparation, serialization, command and
total independently. CLI peak is wait4, external generation and solving
inside each verifier are inseparable, and repeats start fresh processes.
No persistent external hit is claimed. No OS cache flush. Probe collection
overlapped CLI jobs on the same lowest allowed CPU. Avoid interpreting
stock/probe differences as instrumentation cost. These descriptive ranges
cover a fixed census with repeated measurements of only two ordinary
subjects. They give no population speed estimate.

The optional medians below cover 36 commands per row. Size is the
exported file range. Peak includes process launch and can reflect the
parent footprint before exec. It cannot isolate the solver.

| Route and pass | Generation µs | Encoding µs | Command ms | Total ms | Peak KiB | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Z3 cold | 59.63 | 19.76 | 29.20 | 30.55 | 32896 | 93–115 |
| Z3 repeat | 41.74 | 15.75 | 24.52 | 25.03 | 32896 | 93–115 |
| Boogie cold | 37.02 | 14.34 | 824.57 | 825.49 | 48056 | 69–101 |
| Boogie repeat | 73.71 | 20.93 | 741.35 | 742.31 | 48004 | 69–101 |
| Why3 cold | 59.65 | 20.34 | 495.95 | 497.30 | 41560 | 84–115 |
| Why3 repeat | 60.73 | 19.50 | 574.69 | 575.52 | 41554 | 84–115 |

**Both criteria remain open.** Next run the same named cases through an
ordinary source generator with an independently pinned obligation roster
and paired edited and rebuilt workspaces. Observe real cache admission,
compatibility and checker serialization boundaries, solver-only and
process-tree peaks across those routes. Test deployment on a fresh image
with managed runtimes absent. The separate construction spans answer the
prior timing question only on the instrumented route.

## Reproduction

Use the protocol versions on Linux x86-64. The gzip JSON archives record
the executable digests, CPU, replies and timings. Use the prior study's
Carcara asset at /workspace/carcara, Debian Z3 and static cvc5 matching
its SHA-256 pins. The CLI tools use the cloud venv Z3 and Boogie with
.NET 8.0.34. Extract Debian trixie why3 1.8.0-2+b1 to /workspace/why
with /workspace/root pointing there, and proot 5.1.0-1.3+b1 and
libtalloc2 2:2.4.3+samba4.22.11+dfsg-0+deb13u1 to /workspace/proot.
[Isolation script](isolated.sh) lists the exact machine paths.
Use a clean checkout with the provisioned Cargo cache and an empty
output directory. From the experiment directory run the archived audit
first. New measurements are separate from archived evidence.

```sh
set -eu
python3 -B verify.py > "$OUT/recomputed.json"
cmp summary.json "$OUT/recomputed.json"
python3 -B negatives.py
cargo build --locked --offline --manifest-path ../../../../draft/build/server/Cargo.toml --bin llmlang-server
python3 -B instrument.py "$OUT/probe-build"
server=draft/build/server/target/debug/llmlang-server
timeout 600 sh isolated.sh "$OUT/stock.gz" "$(realpath ../../../../$server)"
timeout 600 sh isolated.sh "$OUT/probe.gz" "$OUT/probe-build/$server"
export WHY3_BUNDLE=/workspace WHY3CONFIG=/workspace/w.conf
../WHY3-BOOGIE-ADAPTER-01/why3-debian config detect
export PYTHONPATH="$PWD"
cd "$OUT"
cp "$PYTHONPATH/cases.tsv" .
timeout 600 python3 -B "$PYTHONPATH/matrix.py"
timeout 600 python3 -B "$PYTHONPATH/controls.py"
python3 -B "$PYTHONPATH/verify.py" > fresh.json
```

A clean detached checkout at `c2832b5209a5b776ebf72271ddefeb60775f4693`
recomputed the archive byte-for-byte and repeated the ordinary commands
sequentially using the same binaries. The first replay audit interpreted
an absolute stock output prefix as a probe. The corrected filename check
passed on the unchanged [stock](clean-stock.gz) and [probe](clean-probe.gz)
captures. No timing samples were pooled. Recheck them from this directory.

```sh
python3 -B - <<'PY'
import verify
for name in ('stock', 'probe'):
    assert verify.ordinary('clean-'+name)['qualification'] == verify.ordinary(name)['qualification']
PY
```
