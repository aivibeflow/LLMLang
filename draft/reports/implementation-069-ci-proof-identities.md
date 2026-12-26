# Bounded verification identity diagnostics

Base `ff162311b6e9958822490dad504417c65d84d5d5`. This extends the existing
optional [CI history journal](implementation-069-ci-history-misses.md).
[ADR 069](../adr/069-package-verification-run-history.md) still governs
every proof decision. The server never consults a journal for admission.
No changes to CI gates, solver settings or the MCP response schema.

## How to read a key

Equality requires the route and all three SHA-256 fields. Fields are
route-specific. Only the sequence and state history events use SPG
obligation identities. A solver can serve multiple obligations. Matching
its input alone cannot establish applicability.

| Route | Obligation | Context | Toolchain or checker |
| --- | --- | --- | --- |
| z3 | Assertions | Submitted script including tactics, core mode and actual timeout, plus requested model values | Configured executable, version and loaded image fingerprint |
| boogie_batch | Generated source | Procedure filters | Boogie proof scope |
| boogie_receipt | Versioned proof input including premises | Exact local receipt key | Boogie proof scope |
| floating | Full selected job | Language and registry, bound premises, direct and summarized bodies, primitive assumptions | Floating receipt scope |
| sequence | Current rule obligation | Verification context including query and projection | Sequence receipt scope |
| boolean_certificate | Current rule obligation | Same current context | Server and checker identity |
| alethe_certificate | Current state obligation | Current scoped context including exact query | Configured certificate tool identities |

The conservative receipt scopes include environment inputs. Changed
fingerprints can split otherwise similar work. Backend observations
measure wire or batch submissions, independently of later verification
and provider gates. Boogie completion is a process result. Local partial
restoration can leave procedures to solve. The floating decision reports
the job-level result, which can include subordinate checks. History
misses distinguish absent candidates, candidates without usable evidence
and unsuccessful certificate paths. A certificate miss can include an
incompatible format. It does not imply that a checker process ran.
The history counters remain the source for successful rechecks.

A workspace tag hashes a process instance and the local workspace ID.
No tag is assigned to build-only operations. Later events require a
previous operation in that same job and workspace. Cross-job keys count
identities observed in more than one input job. Neither statistic measures
permission to reuse. Decisions and outcomes are counted separately.
Legacy and truncated journals provide lower bounds. The summarizer
excludes malformed optional details while retaining valid counters and
marks missing or failed jobs through its existing coverage fields.
Only fixed labels and digests are emitted in events. Digests can reveal
equality and are unsuitable for hiding guessable inputs from an adversary.

## Focused Linux example

The [exact summary](implementation-069-ci-proof-identities.json) uses
three local journal inputs. Authoring contains package certificate,
scalar reuse and the sequence marker scenario. Numeric contains a
public provider rebind and one F80 sign-copy scenario. Numeric-repeat
is an independent fresh invocation of that F80 scenario used to test
cross-job accounting. This is a controlled local comparison. Historical
Required CI journals contain no identities to reconstruct.

The 41 operations started 160 direct checks and 11 Boogie batches.
Seven of 54 history lookups were admitted, including two checked
package certificates. Of the 47 misses, seven had no candidate, 40
had unadmitted candidates and two were discharged by secondary receipts.
The 32-event operation cap omitted 34 observations from the clean stdlib
import and 36 from its damaged counterpart. All counters were retained.
The following table covers the 279 retained observations.
| Route | Events | Keys | Repeated keys | Cross-job keys | Later events in same workspace | Of these, reported reuse |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| boogie_batch | 9 | 6 | 2 | 0 | 0 | 0 |
| boogie_receipt | 23 | 11 | 4 | 0 | 4 | 4 |
| boolean_certificate | 2 | 2 | 0 | 0 | 0 | 0 |
| floating | 51 | 37 | 9 | 0 | 4 | 4 |
| sequence | 45 | 35 | 3 | 0 | 4 | 4 |
| z3 | 149 | 59 | 46 | 9 | 0 | 0 |

Nine Z3 keys crossed the numeric job boundary. The F80 verifier jobs
have distinct environment-bound toolchain scopes across those isolated
runs. No cross-job admission follows. Within one workspace the original
two jobs reappeared at commit with two receipt hits and zero direct
starts. Both deliberately incorrect implementations had different job
keys and source-confirmed failures. Mixed daemons remain unspecified.
Only the dedicated stdlib cold and damaged daemons declare test intent.

* The exact sequence obligation
  `13c813596694bf279c4393316faf3352422ffd597604e857a68f4c0d0bc5ba0b`
  and its context were compared with the ordinary MCP resources. Across
  five operations the same key produced a cold solve, local hit, separate
  workspace receipt hit, local commit hit and an unchecked import requiring
  a fresh solve.
* In the damaged stdlib case both formerly admitted obligation/context
  pairs went through certificate misses. The ordinary Z3 input capture
  independently observed both exact wires. Carcara was unavailable, so
  the Alethe instrumentation compiled but was not exercised here.
* Boogie preview and commit restored all present procedures without a
  second batch. A changed body or premise changed keys. A changed solver
  executable kept the obligation stable and changed its toolchain.
* A compatible public provider rebind used two public receipts under
  new selected premises. Incompatible refinement failed. Changing the
  public premise prevented that reuse. A solver environment change kept
  all five job/context pairs fixed and changed the toolchain. Restoring
  it restored the five receipt hits.

Seven paired fresh F80 runs had identical counters with trace disabled
and enabled, including 5, 0 and 10 direct starts for preview, commit
and mutant commit. Median elapsed times were 318.08 and 321.57 ms
(+1.1%). Child CPU medians were 206.95 and 212.29 ms (+2.6%).
The three journal entries grew from 1,642 to 8,803 bytes. The sample
does not estimate CI-wide latency. Before changing reuse, inspect
repeated inputs with the same applicable premises and toolchain inside
one owner store, excluding isolated recovery and counterexample tests.

## Reproduction

From `draft/build/server` run the following in the Linux test environment
with the standard solver dependencies. The paired sample uses separate
fresh stores, the same executable and original assertions, alternating
which setting runs first. Wall and child CPU include daemon startup and
shutdown. They are small-sample measurements, without a performance gate.

```sh
export CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=128
cargo build --locked --bin llmlang-server --features unified-conformance
binary="$PWD/target/debug/llmlang-server"
D=$(mktemp -d)
unset LLMLANG_CI_CACHE_TRACE
LLMLANG_CI_CACHE_JOURNAL="$D/fixed.pkg" python3 -B tests/package_certificates_target.py "$binary"
LLMLANG_CI_CACHE_JOURNAL="$D/fixed.boogie" PYTHONPATH=tests python3 -B - "$binary" <<'PY'
from pathlib import Path
import sys, tempfile
from verification_reuse_target import check_scalar_verification_reuse, shutdown_suite_daemons
with tempfile.TemporaryDirectory() as directory:
    try:
        check_scalar_verification_reuse(Path(sys.argv[1]), Path(directory))
    finally:
        shutdown_suite_daemons()
PY
python3 -B tests/verification_proof_trace.py "$binary" "$D/proof" --pairs 7 --authoring "$D/fixed.pkg" "$D/fixed.boogie" >$D/proof.log 2>&1
cat "$D/fixed.pkg" "$D/fixed.boogie" "$D/proof/sequence/journal.jsonl" >"$D/authoring"
cat "$D/proof/rebind/journal.jsonl" "$D/proof/on-0/journal.jsonl" >"$D/numeric"
python3 -B ../../../tools/ci_cache_statistics.py --job authoring="$D/authoring" --job numeric="$D/numeric" --job numeric-repeat="$D/proof/on-1/journal.jsonl" --output "$D/example.json" >$D/example.md
python3 -B ../../../tools/test_ci_cache_statistics.py
```
