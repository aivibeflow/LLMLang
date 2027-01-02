# Authenticated Git receipt recovery after a lost response

**Study** `toolchain-workspace-recovery/c3` · **Experiment** `AUTHENTICATED-GIT-RECEIPT-01` · **Baseline** `ad8b3581c1f4bf499921d878af320ab6bb0d26ca` · **Status** Partial.

## Question and result

The [joint RT-19 replay](RT-19-TRACKED-JOINT-SYNC.md) tested real local ref updates and durable workspace recovery. It did not give the Git actions separately authenticated subjects. The [ordinary permission review](RT-19-WORKSPACE-PERMISSION-CONTEXT.md) identified the single-bearer native Toolchain boundary. This follow-up checks whether real authenticated Git reads and writes preserve attribution after a lost HTTP response, a different authenticated writer's branch move and revocation of the publisher. Both receipt-backed trials recover the exact target from its real remote ref. Both branch-only trials leave the target unresolved. A fresh ordinary Toolchain catalog imports validated fetched snapshots. [Preregistration](AUTHENTICATED-GIT-RECEIPT-01/scope.md)

## Actual transport and authority

The unchanged ordinary r12 publisher creates two exact release pairs of the tracked consumer and dependency, for fixture seeds 37 and 91. Each Git strategy uses the same commits in a fresh disposable bare repository. The competing advance is a child of the intended new release commit and contains the known valid old release tree. The Git client is stock Git. All discovery, upload-pack and receive-pack requests use the maintained `git http-backend`. A small loopback research CGI gateway delegates Git behavior to that backend. Its explicit local Basic-auth fixture recognizes separate publisher, competing writer and read-only observer accounts. The observer may discover and fetch available refs. Both writers may push while configured. All accounts and credentials belong to the disposable loopback fixture.

~~~mermaid
sequenceDiagram
    participant P as Authenticated publisher
    participant G as Stock Git HTTP backend
    participant W as Separately authenticated competing writer
    participant O as Read-only observer
    participant T as Fresh ordinary Toolchain
    P->>G: Push branch with lease, optionally atomic receipt
    G--xP: Persistent ref change, response dropped
    O->>G: Independently verify resulting ref values
    W->>G: Advance branch with same expected current commit
    Note over G,O: Replace listener, keep repository, revoke publisher
    O->>G: Read current branch and optional receipt
    O->>G: Fetch actual branch and resolved receipt only
    O->>T: Import independently read Git snapshots
~~~

The publisher's stock Git command receives no response from the accepted receive-pack request and exits unsuccessfully. The test closes the response after the backend process returns and independently confirms the stored ref values before permitting the competing push. The listener is then replaced, retaining the bare repository. Backend requests run in fresh CGI processes. The replacement gateway no longer accepts the original publisher. For the branch-only strategy, the observer uses the current branch as the recovery evidence. For the atomic strategy, it independently resolves the operation ref from the authenticated remote advertisement.

| Test outcome | Branch only | Atomic branch and receipt |
| --- | ---: | ---: |
| Actual publication commits with no HTTP response bytes | 2 | 2 |
| Independently authenticated competing advances | 2 | 2 |
| Read-only observer's stock push refused before publication, branch unchanged | 2 | 2 |
| Retired publisher HTTP 401 on subsequent discovery | 2 | 2 |
| Observer write discovery HTTP 403 on replacement gateway | 2 | 2 |
| Intended publication recovered after branch move | 0 of 2 | 2 of 2 |
| Fresh ordinary imports of the observer-fetched current branch | 2 | 2 |
| Fresh ordinary imports of the separately fetched receipt target | 0 | 2 |

All remote readbacks preserve the competitor at the current branch. The receipt, where present, retains the exact intended commit. The fresh observer checks each fetched commit, Git object source, package snapshot and dependency pin independently before accepting the semantic comparison. The branch-only trial leaves the intended target absent in its clean Toolchain catalog. No out-of-band commit lookup supplies a target when the recovery strategy is unresolved. [Machine-readable replay](AUTHENTICATED-GIT-RECEIPT-01/replay.json) · [Independent comparator](AUTHENTICATED-GIT-RECEIPT-01/compare.py)

## Exact remaining distinction

This is an actual authenticated Git protocol exchange and a configured distinction between fixture subjects at the Git boundary. Loopback HTTP and the research CGI gateway are the tested environment. They do not establish managed-host TLS, external identity, institutional authorization policy or personal identity. Git refs and the Toolchain catalog are observed separately. The clean Toolchain imports use the normal single local bearer. No ordinary native Toolchain operation exercised here simultaneously authorizes, writes and recovers both semantic state and a Git service ref. RT-19 `c3` remains open for that coordinated evidence and independently authorized native workspace subjects. No production policy was changed.

## Reproduction

Use the pinned normal RT-19 Toolchain server and its existing verifier environment, Git 2.56.1 with its standard HTTP backend, Python 3.12 and the existing MCP Python SDK. The exact Git and Toolchain fixture sources are pinned in the raw observations. Every writable resource is disposable and the service binds only to loopback. Timing and physical device crash recovery are outside this experiment. The diagram was checked against request order. Hosted rendering was not tested.

```sh
study=research/toolchain-and-collaboration/RT-19/AUTHENTICATED-GIT-RECEIPT-01
python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" > /tmp/rt19-authenticated-git.json
python3 -B "$study/compare.py" --ledger /tmp/rt19-authenticated-git.json
```
