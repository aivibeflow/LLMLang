# RT-36 — Local claim publication after withdrawal

**Study** [conditional-proof-authority, c2](../../../research-management/registry/stage-2.json)
remains open. **Experiment** LOCAL-CLAIM-LEDGER-01.
**Outcome** Supported for the local claim ledger on the tested scalar graphs.
No change to [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
or [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and scope

Can the operator withdraw approval of an exact implementation while preserving
the ordinary solver verdict and the historical receipt? Unlike the earlier
[signed policy experiment](../SIGNED-PREMISE-POLICIES-01/REPORT.md), this
trial used the [server client API](../../../../draft/build/server/premise_authority.py)
with persistent signed objections. An issuer is one local Ed25519 key, not a
human reviewer. The operator trusts the MCP server, its solver and the owner
of the SQLite store. The approval threshold applies to each call obligation
and each non-root body. Closure means enough active approvals for every role.
An objection can prevent publication even when closure holds.

~~~mermaid
flowchart LR
    D[Direct caller] --> L[Leaf returning 31]
    C[Chain caller] --> D
    U[Control caller] --> V[Leaf returning 73]
    A[Withdraw A] --> X[Recheck both related claims]
    B[Remaining B] --> X
    X --> Y[One approval suffices]
    X --> Z[Second approval missing until C signs]
~~~

The first three edges show actual implementation sharing across distinct
snapshots. The direct root also occurs as the middle implementation of the
chain. The control already used B and C. The remaining arrows explain the
policy difference immediately after withdrawal. This comparison tests
issuer retirement across whole claims. It cannot isolate an effect caused
solely by the shared leaf.

## Observations

Three fresh MCP sessions verified, committed and inspected three packages.
The [transcript](receipt/raw.json) retains the original requests, responses,
three Boogie inputs, public keys, signed ballots and observed receipt histories.
All 54 decisions refer to one of those three server verdicts. The local
result remained server-verified throughout. No additional proof was inferred
from any signature.

Each cell below gives the number of subjects out of three. The last column
pair counts successful requests, including reuse of an existing receipt ID.
No request was made in the preview-only and readback rows.

| Phase | Closed at 1 | Closed at 2 | Allowed at 1 | Allowed at 2 | Requests per policy | Success at 1 | Success at 2 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Missing | 0 | 0 | 0 | 0 | 3 | 0 | 0 |
| Stale | 0 | 0 | 0 | 0 | 3 | 0 | 0 |
| One approval | 3 | 0 | 3 | 0 | 0 | 0 | 0 |
| Both approvals | 3 | 3 | 3 | 3 | 0 | 0 | 0 |
| Early publication | 3 | 3 | 3 | 3 | 2 | 2 | 2 |
| A withdrawn | 3 | 1 | 3 | 1 | 3 | 3 | 1 |
| Replacement | 3 | 3 | 3 | 3 | 3 | 3 | 3 |
| Objection | 3 | 3 | 2 | 2 | 3 | 2 | 2 |
| Readback | 3 | 3 | 2 | 2 | 0 | 0 | 0 |

Each policy rejected 8 stale signatures and stored 26 ballots. Across
34 requests, 18 succeeded and 16 were refused as expected. The single
threshold admitted 10 of 17 and the double threshold admitted 8 of 17.
After retirement, the direct receipt using A was inactive in each store.
The pending chain could publish immediately with B alone at threshold one.
At threshold two both related subjects needed C as well. The control kept
its original receipt. B's signed objections later blocked only the chain.
Each final store retained four receipts, two active. Idempotent requests
explain why successful request counts exceed the number of distinct receipts.

## Registration, costs and independent checks

The [initial preflight](preflight-06b32a5f.json) failed before compilation
on `06b32a5fc61fc4e8d961017f2a23cb28e452663a`. The published
[amendment](protocol.md#amendment-1-before-collection) pinned the integrated
MCP client. The sole registered run used clean commit
`f39a53009429b1346b453f3884873a2be4c6ee68`, tree
`c9594d0491ee61f50d9a3e58a33076bccb2480d3`. All 13 checksums matched.
See [preflight](receipt/preflight.log) for executable hashes, disk, memory
and versions. The separate native build shared the machine. The native
fixed-toolchain cache variable was unset. Cargo used an offline copy of
the dependency cache and a fresh target. Rust 1.85.1, Boogie 3.5.5 on
.NET 8.0.22, Z3 4.13.3, CPython 3.12.16, SQLite 3.55.0 and cryptography
50.0.0 were used.

| Command receipt | Elapsed seconds | Budget seconds | Exit |
| --- | ---: | ---: | ---: |
| [Build](receipt/build.json) | 1108.246 | 1800 | 0 |
| [Collection](receipt/collect.json) | 58.748 | 600 | 0 |
| [Audit](receipt/audit.json) | 2.056 | 60 | 0 |

Total outer command time was 1169.049 seconds before rounding individual
rows. The collector's internal timer covered 55.326 seconds. No missing
units, retries or paid runners. Seven [compiler warnings](receipt/build.stderr)
were retained. The prior failed preflight was separate and its original
duration is unknown. These paired cases share inputs and keys. They provide
no statistical estimate of field reliability or performance.

The [independent audit](audit.py) derived the fixed source chains, checked
the exact query digests, native obligations, preview runs and signatures,
and compared every event and receipt with a separate phase table. It
rejected all six planned edits covering omission, duplication, wrong
subject, changed eligibility, erased history and stale vote acceptance.
No planned falsifier occurred. The checker trusts the server transcript
and shares Python and cryptography. It cannot establish compiler soundness
or authenticate the archive independently of its published revision.

For a fresh reproduction use the [registered commands](protocol.md#execution-after-publication-only)
on the named protocol commit. Fresh signatures and workspace IDs will differ.
For the archived result run the following from this report's directory.
The first command checks file integrity. The second tabulates observations
and compares them with the [audit counts](receipt/counts.json).

~~~sh
sha256sum -c receipt.sha256
python3 -B summarize.py
~~~

## Remaining obligation

The package was already committed before ledger publication. No withdrawn
endorsement reversed a package commit, changed a production proof policy or
invalidated a separately checked theorem. To test those boundaries, add a
production admission consumer that rechecks issuer status in the transaction
publishing the package, then withdraw the consumed issuer between preview
and commit and again after commit. Compare fresh and incremental resolution
for both shared consumers and the disjoint control. Until then c2 stays open.
