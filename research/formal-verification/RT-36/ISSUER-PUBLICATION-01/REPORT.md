# RT-36 — Signed premise review at package publication

**Study** [conditional-proof-authority, c2](../../../research-management/registry/stage-2.json).
**Experiment** ISSUER-PUBLICATION-01.
**Outcome** Supported on the registered local scalar call graphs.
**Decision** No policy adoption. The Cargo feature remains opt-in.

## When can the caller claim be used?

All 24 commit attempts had a local `VERIFIED` result. Only 14 published a
package. Within this profile the owner can rely on the caller verdict for
the selected implementation when the current source, revision, query,
toolchain and every required role match, enough active issuers approve each
role and no active issuer objects. On a later build the original approvals
must still supply a quorum. The ordinary artifact status remains `unchecked`.

[Earlier work on c1](../RT-36-TOOLCHAIN-VERDICT-REPLAY.md) distinguished
assumptions from local verification. The [two-edge Lean study](../../RT-32/RT-32-TWO-EDGE-PREMISE-AUTHORITY.md)
checked conditional composition for a separate example. The [local ledger](../LOCAL-CLAIM-LEDGER-01/REPORT.md)
recorded claims only after package publication. Here the [server](../../../../draft/src/server/issuer_admission.rs)
recomputed the policy decision inside `commit_workspace` after the ordinary
verification gate. It reserved the owner database through publication.
[The integration](../../../../draft/src/server/lib.rs) also checked the
committed report on `build_package`. No earlier Lean theorem was transferred
to these subjects. The local verdict trusts the legacy verification route.

~~~mermaid
flowchart LR
    S[Single caller] --> L[Leaf 61]
    D[Dependent caller] --> S
    P[Pending caller in another workspace] --> S
    U[Unrelated caller] --> F[Leaf 83]
    A[Withdraw A] --> R[Only C still approves leaf 61]
    R --> O[Quorum one allows pending and both rebuilds]
    R --> T[Quorum two refuses pending and both rebuilds]
~~~

The direct root implementation also served as the intermediate implementation
in the two-edge packages. A and C approved only the shared leaf's body role
in each affected subject. B and C approved the other roles. Votes were scoped
to individual subjects. The control had no role relying on A.

## Local verdict, closure and publication

Four fresh JSON state directories crossed two thresholds with two daemon
lifecycles. Each subject had an unsigned and a signed preview. All 24
unsigned previews were locally verified with incomplete closure and denied
eligibility. No commit was requested at this preview. All 24 signed previews
had closure. Four carried a signed objection and were ineligible. The
[raw events](receipt/raw.json) include the 132 submitted ballots, four
withdrawals, daemon process IDs, catalog and package directory checks,
verification replies, query bytes and tool fingerprints.

At commit, each table entry gives successes over attempts. Closure requires
enough active approvals on every non-root body and distinct call pin. A veto
blocks publication separately. The unchanged first three cases each had
four successful commits.

| Commit case | Local verified | Closure | Published |
| --- | ---: | ---: | ---: |
| Direct, dependent and control before withdrawal | 12/12 | 12/12 | 12/12 |
| Conflicting signed objection | 4/4 | 4/4 | 0/4 |
| Stale signatures after version change | 4/4 | 0/4 | 0/4 |
| Pending after withdrawal, one required | 2/2 | 2/2 | 2/2 |
| Pending after withdrawal, two required | 2/2 | 0/2 | 0/2 |
| **Total** | **24/24** | **18/24** | **14/24** |

The two pending refusals were missing the second active approval on one
transitive role. This isolates missing evidence from the stale case, where
the version edit changed the entire signed subject. All ten refusals were
`AdmissionDenied`. Neither a catalog entry nor a new package directory was
observed for those attempts. The post-collection [tabulation](summarize.py)
also compared every signed source table with the inspected package wire,
accounting for casing, omitted empty fields and predicate encoding. All
14 matched. The original [independent checker](audit.py) separately matched
commit-time runs and obligations to published snapshots.

## Withdrawal after publication

All 14 immediate builds produced artifacts. The other 24 build requests
revisited already published snapshots after withdrawal, once with the
current daemon and once after restarting it in each store.

| After withdrawal | One required | Two required |
| --- | ---: | ---: |
| Direct caller | 4/4 | 0/4 |
| Transitive dependent | 4/4 | 0/4 |
| Unrelated control | 4/4 | 4/4 |

All eight build refusals retained historical catalog entries. Across both
phases 30 of 38 builds succeeded. The one-signature policy preserved access
through C. The two-signature policy required a second active approval and
blocked all affected builds. Neither policy erased an earlier package or
removed a distributed artifact.

## Reuse and independent replay

The two lifecycles agreed on all 12 paired commit outcomes and 19 paired
build outcomes. The 10 unchanged same-process commits had five generation
hits and no misses each. Their 10 restarted counterparts had one hit each
and six or seven misses. The four edited commits were excluded from this
cache comparison as planned. This contrast concerns generation, not solver
verdict caching. These linked, deterministic cases share implementations
and issuer decisions. They support a bounded comparison with no estimate
of population rates.

The [protocol](protocol.md) was published at
`a4480321f73a33f28c6e7c49bdee5002e99080df`, tree
`71eff8a661c0d84a3184d47927953576312dbca3`. All 17 [input hashes](inputs.sha256)
matched. One clean feature build used an empty target and a private offline
dependency cache. The [environment record](receipt/preflight.log) includes
Rust 1.85.1, Boogie 3.5.5 on .NET 8.0.22, Z3 4.13.3, Python 3.12.16,
cryptography 50.0.0, SQLite 3.55.0 and the unset native cache flag.

| Registered operation | Elapsed seconds | Budget seconds | Exit |
| --- | ---: | ---: | ---: |
| [Feature build](receipt/build.json) | 365.824 | 2400 | 0 |
| [Live collection](receipt/run.json) | 320.136 | 3600 | 0 |
| [Independent check](receipt/audit.json) | 0.962 | 180 | 0 |

The outer total was 686.922 seconds, including refusals. The collection's
internal timer was 318.650 seconds. No retries, unavailable units, paid
runners or human issuer decisions. [Build stderr](receipt/build.stderr)
retains seven warnings. Development used separate inputs and is outside
these timings. The local ephemeral private keys were never serialized.

The checker imported no producer or administration modules. It reconstructed
the exact graph and signer roster, verified signatures and five distinct
query inputs, checked stored run identities and compared observed outcomes
with a separate phase table. All seven planned corruptions were detected.
No registered falsifier occurred. The verifier and auditor share the OS,
MCP transcript and trust in capture. The signing client and auditor use
Python cryptography while the server checks Ed25519 in Rust. This evidence
does not independently validate solver soundness.

For fresh collection use the [pinned commands](protocol.md#commands-after-publication-only)
at the protocol revision. The archived audit command from this report's
directory and its [output](receipt/counts.json) follow. The fields are
quorum, operation, success and count.

~~~sh
sha256sum -c receipt.sha256
python3 -B audit.py a4480321f73a33f28c6e7c49bdee5002e99080df receipt/raw.json
python3 -B summarize.py
~~~

~~~json
[[1, "build", true, 20], [1, "commit", false, 4], [1, "commit", true, 8], [2, "build", false, 8], [2, "build", true, 10], [2, "commit", false, 6], [2, "commit", true, 6]]
~~~

## Lessons and limits

1. Show local verdict, closure and authorization separately. The veto
   cases would otherwise look publishable even under the stronger quorum.
2. Revalidate at both publication and use. A signed preview alone would
   miss the loss of quorum on pending publication. Historical success
   alone would miss both ineligible consumers after restart.
3. Preserve exact evidence outside the package. The operator must protect
   the private state against substitution and rollback. For a wider claim,
   repeat across imported dependencies with an independently administered
   issuer, simultaneous withdrawal and interrupted journal recovery.

This answers c2 for the exercised local graph and competing owner policies.
It does not establish remote authority, admission of general imports,
distributed file revocation or executable correctness. The boundaries of
[ADR-031](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/031-llmlang-server-mcp-package-authoring.md),
[ADR-069](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/069-package-verification-run-history.md),
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
remain unchanged.

```research-verdict
{
  "study": "conditional-proof-authority",
  "criterion": "c2",
  "protocol": {"commit": "a4480321f73a33f28c6e7c49bdee5002e99080df", "path": "research/formal-verification/RT-36/ISSUER-PUBLICATION-01/protocol.md"},
  "observations": ["research/formal-verification/RT-36/ISSUER-PUBLICATION-01/receipt/raw.json"],
  "independent_check": "research/formal-verification/RT-36/ISSUER-PUBLICATION-01/audit.py",
  "controls": "Unsigned previews, stale revision, signed veto, missing second leaf vote and unrelated caller under two thresholds.",
  "paired_analysis": "All 12 commit pairs and 19 build pairs agreed across same-process and restarted commit modes.",
  "cost": "686.922 seconds across one build, collection and audit, including all refusals. No retries or paid services.",
  "outcome": "All 24 local verdicts verified. Eighteen had closure and fourteen published. Withdrawal prevented all eight affected rebuilds requiring a second signature while preserving control access.",
  "limitations": "Opt-in in-package scalar graphs and trusted local owner state only. No remote authority, general imports, proof of executable behavior or withdrawal of distributed files."
}
```
