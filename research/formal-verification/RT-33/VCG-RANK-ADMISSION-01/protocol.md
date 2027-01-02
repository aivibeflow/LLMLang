# VCG-RANK-ADMISSION-01

Prospective study for RT-33, `vcg-04-modular-generation`, c4.
Baseline `c107936a2f5c8c96790c904a16f6380bc592e89c`. The registration is
the **published** commit containing this protocol and its complete file pins.
No results or criterion transition here. Before first publication, the coordinator integrated the independently developed first-event inventory and lexical owner gates; the pins cover the resulting combined source. The reviewed-rank protocol, roster and expected outcomes are unchanged. No registered measurement preceded this integration.

## Question and boundary

Does an opt-in native MCP commit reject a missing obligation or a stale
obligation after changing the exact provider, ordered write path or rank,
even if the ordinary verdict stays VERIFIED? The
[previous rebind study](../VCG-MODULAR-REBIND-01/REPORT.md) tested external
copies. Here the running server consumes the roster before publication.
Reuse the [state fixture constructor](../VCG-MODULAR-WAVE-01/capture.py)
and its independent finite oracle with different write values. Development
MCP tests and smoke checks use separate sources or catalogs and are excluded.

The slice recurrence has an immutable length bounded by 2^64 − 1. For
each continuing path check initiation and the guard/body obligations of
the original traversal, preservation, original forward progress, natural
domain of both measures, strict decrease and exit. The measure is
`len - cursor` or twice that difference over mathematical integers. Each
SMT query asks for a failed claim. Only UNSAT discharges it. A satisfiable
abstract VC need not be an executable counterexample. The entire legacy
disjunction and all ordinary commit gates remain required.

```mermaid
flowchart LR
  A[Exact workspace] --> B[Native verification and run history]
  B --> C[Review with separate rank goals or state roster]
  C --> D[Retain preview and exact client pin]
  D --> E{Intact preview and supplied roster?}
  E -->|No| R[Refuse publication]
  E -->|Yes| F[Ordinary verification and regenerated review]
  F --> G{Verified and same IDs?}
  G -->|No| R
  G -->|Yes| H[Existing admission and publication]
```

This tests a finite slice loop and projected local exclusive calls. It
does not establish exact recursive call admission, termination of arbitrary
iterators, general VCG completeness, portable certificates, remote authority,
or a change to ADR-082/083. No default enforcement. The local preview is a
concurrency pin under trusted storage. An unguarded caller still uses
ordinary verification. The prior scalar cycle admission blocker remains
outside this c4 slice. Leave c3 separate.

## Fixed design and predictions

Use `inputs.json` verbatim. One JSON catalog per arm in file order below,
language 2.5.8.1.1, version 1, no process cases. Share one tracing Z3
wrapper across catalogs so its digest cannot distinguish treatments.
Run two reviewed previews per arm, then the following fixed ballots.

| Arm | Intervention | Prediction |
| --- | --- | --- |
| single | source, remaining | Three run identities and seven UNSAT goals |
| double | same source, double_remaining | Only rank_domain and rank_decrease goal identities change |
| stall | no observation, zero advance | Only progress and rank_decrease SAT |
| wrong | return successor | Only body SAT |
| reference | base, write | All fifteen projected state checks verify |
| provider | replace, write | Same verdict, different provider and call context |
| path | base, redirect | Same verdict, different last caller write |

For each of the five valid previews omit each ID once, append a duplicate,
reverse the roster and zero the subject. For double, provider and path
also substitute the full matched reference roster and then just its first
foreign ID at that position, retaining the current subject. For single
and reference stop the daemon, remove respectively the persisted strict
decrease goal or first active run from this disposable JSON store, restart
and present the complete pin. Preserve the damaged workspace in raw,
then stop and restore exactly the original bytes. Finally commit the intact
pin after restart. For stall and wrong try the supplied pin and then ordinary
commit. Inspect workspace state after every ballot. No additional trials.

Expect 65 individual client omissions, 15 duplicate/order/subject challenges,
six cross-arm substitutions, two storage omissions and four invalid-program
denials. All 92 refusals must retain open state. Require ObligationReviewFailed
except for the two ordinary VerificationFailed controls. Require five successful
publications with exactly the active verified obligation set. Total 97 commits,
14 previews, seven catalogs. A refusal due to an unrelated error is a failure.

## Reproduction and budget

Wait for independent publication confirmation of exact SHA and tree. From
a clean isolated checkout use Linux x86_64, CPython 3.12.16 without optimization,
Rust and Cargo 1.85.1, local Z3 4.13.3 with SHA-256 checked by collect.py.
Use a new external OUT with at least 1.5 GiB free and 2 GiB available memory,
offline Cargo home, absolute Z3 and BOOGIE paths, no cache overrides,
no external issuer policy or credentials. Set SHA to the published commit.
Record versions, paths, environment switches, disk, memory, hashes, exit
codes, wall and CPU time, peak RSS, stdout and stderr separately per command.
Use a local process supervisor to capture costs and enforce timeouts.

```sh
P=research/formal-verification/RT-33/VCG-RANK-ADMISSION-01
test "$(git rev-parse HEAD)" = "$SHA" && test -z "$(git status --porcelain)"
sha256sum -c "$P/inputs.sha256"
export CARGO_TARGET_DIR="$OUT/build" CARGO_PROFILE_DEV_DEBUG=0
cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server -j2
python3 -B "$P/collect.py" "$SHA" "$CARGO_TARGET_DIR/debug/llmlang-server" "$OUT/raw.json"
python3 -B "$P/audit.py" "$OUT/raw.json" "$SHA"
```

One default build up to 2700 s, one collection up to 1200 s with 45 s
MCP timeout and server split budget 10 s per review, one offline audit
up to 180 s. No retries, substitution, paid services or remote calls.
Keep partial observations, errors and missing arms, including attempted
commands that fail. Archive raw JSON in original key order, optionally
gzip losslessly, and publish checksums. Never archive daemon credentials.
A failed preflight blocks collection. A crash, timeout or missing evidence
leaves the claim unresolved.

## Independent audit and falsifiers

The offline checker imports no server or collector. It reconstructs the
legacy disjunction from split wires, checks actual solver input streams,
query, run, obligation, goal and preview identities and both rank terms.
It evaluates boundary steps including maximum length and a wrong-answer
witness. It reuses the separate finite oracle over lower and upper from
−1 through 3 and reserve from −1 through 1, checking every ordered state
row, projection and exact callee. Compare cold and warm rosters, requests,
refusal codes, damaged records, state after each attempt and published
history. Four altered copies independently change role, verdict, wire and
subject implementation. All must fail the checker. A stale success, omitted
or duplicate row, changed wire without matching identity, erroneous role
polarity, missing publication or accepted audit mutation falsifies the
corresponding prediction. Report observations and limitations even on
failure. Any repair needs separate preregistration before new measurement.
