# RT-35 concurrent provider writes across three local stores

**Study** provider-selection-races/c2 · **Experiment** RT35-CONCURRENT-WRITES-01 · **Updated** 2026-12-25
**Outcome** Conditional executable evidence. The criterion stays open. No design decision.

**A current discovery hit could still violate the current public contract.**
In 27 drafts the architecture-specific body guaranteed 42 while get
required at least 43. A fallback guaranteed 46. Discovery returned 42
in all 27 and did not silently substitute the fallback. Nine forced
exact writes reached publication. All nine failed verification, with
model and source both returning 42. Checking only the revision would
have missed this incompatibility.

## Question and method

The [registered test](../../../research-management/registry/stage-6.json)
requires interleaving selection, contract edits and binding under each
policy and comparing against exhaustive resolution on the active revision.
The [earlier published races](../PUBLISHED-RACES-01/REPORT.md) exercised
serial schedules and downstream consumers. Here two local HTTP clients
actually overlapped calls, with both serial orders as controls. [ADR-020](../../../../draft/adr/020-immutable-objects-and-implhash-calls.md)
defines exact pins and [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md)
defines target priority. The three [client policies](../RT-35-PROVIDER-POLICY-ADAPTER.md)
remain research choices. RT-25 addresses allocator choice separately.

Each store used a fresh daemon state directory. Each case reopened
published v1 and changed the public contract and bindings at revision 1.
The writer then attempted to raise the bound to 44 and replace the rows.
The other client tried an explicit exact binding, a retained branch or a
read on a held tie. Weak holds had a separately labelled forced negative
write. The [protocol](protocol.md) fixes the exact matrix and budgets.

```mermaid
sequenceDiagram
    participant A as Client with v1 get 42
    participant S as Active draft
    participant B as Contract editor
    A->>S: Query revision 1, minimum 43
    S-->>A: get 42
    par Forced weak control
        A->>S: Bind exact 42 at revision 1
    and Replace providers
        B->>S: Raise minimum to 44 at revision 1
    end
    alt Bind won
        S-->>B: StaleRevision
        A->>S: Commit revision 2
        S-->>A: VerificationFailed
    else Edit won
        S-->>A: StaleRevision
        A->>S: Reinspect revision 2
        S-->>A: get 46
    end
```

The diagram shows the two possible observed outcomes of the forced
weak control. Neither is an automatic repair by the server.

## Results by policy and store

Each table below the v1 baseline occurred nine times per policy across
the three stores. Entries give pre-race choices. Retained always wrote
to a separate draft derived from v1, under its original minimum 40.

| Active get at revision 1 | Exhaustive target result and discovery | Fresh | Retained | Candidate only |
| --- | --- | --- | --- | --- |
| Shadow, minimum 42 | arch 46 ahead of fallback 42 | 46 | 42 | 42 |
| Tie, minimum 42 | arch 42 and OS 43, qualified hit omitted | hold | 42 | 42 |
| Weak, minimum 43 | arch 42 incompatible, fallback 46 compatible | hold | 42 | hold |

Fresh won three of nine shadow writes. The cached candidate won five
of nine shadow and five of nine tie writes. Each of these ten explicitly
added a more specific row. The five tie overrides never count as an
unambiguous selection on the preceding draft. All 27 detached bindings
published under the old requirement while the active update succeeded.
All 22 still-tied publications produced AmbiguousBinding when built,
naming both single-axis rows. The 18 forced weak controls split evenly
between stale bind and rejected publication.

| Store | Calls | Overlapping same-draft writes won by bind / edit | StaleRevision | Conflict | AmbiguousBinding | VerificationFailed | Successful commits incl. base |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Memory](raw-memory.json.gz) | 506 | 0 / 5 | 71 | 27 | 8 | 2 | 35 |
| [JSON](raw-json.json.gz) | 503 | 4 / 1 | 70 | 27 | 7 | 4 | 33 |
| [SQLite](raw-sqlite.json.gz) | 504 | 3 / 2 | 71 | 27 | 7 | 3 | 34 |

All 27 barrier pairs overlapped at the client. Fifteen were competing
writes to the same revision, nine targeted distinct drafts and three
included a query. Across both serial controls and the barrier, every
one of 45 conflicting pairs had exactly one successful write. The
212 stale diagnostics include 81 obsolete initial binds, 81 superseded
commits, 45 write losers and five stale held queries. The wrong-prior
controls left all 81 graphs unchanged. Client overlap says nothing
about simultaneous execution inside the daemon. The schedules are
controlled cases, with no estimate of production race frequency or
relative backend speed.

### Identity and independent check

In each corrected receipt, c00_lookup at workspace revision 1 matched
get version 10 with ImplHash
`e98eacfc723f1bc30e6074f1424b6207a0d55176315d5b0da0d38a6b630347b2`.
c18_lookup at revision 1 of version 28 returned
`50799b0555cf182407573d0c1df6bbb8a401cb37dd89152b00d48f5c4e85b9e6`
against public ContractHash
`af35e592533b46c27e77c5d1b2d93d4cb67e8b771227a55b8d00c6c8d717b93f`.
The before, after and save records carry the workspace, version hash,
interface and bindings or exact publication diagnostic. Each decision
names the observed, cached and selected implementations separately.

[verify.py](verify.py) reconstructs the operation roster and every guarded
request independently of the producer. It reads literals and predicates,
enumerates every version binding, checks qualified identity and target
axes, ranks by the number of explicit axes and independently evaluates
the scalar bounds. It checks both reply representations, active and
retained revisions, interval order, losing diagnostics, newly stored
rows and successful public refinements. Eight evidence mutations were
rejected. The oracle shares stored graphs and the earlier receipt/schema
helpers. It checks this finite predicate family only. See [recomputed
counts](audit.txt).

### Remaining test

The maintained daemon exposes ten tools and nineteen change operations.
Its discovery scope, explicit row compare-and-set and checked commit
are distinct. None consumes the selection, contract, target, revision
and policy together. No such automatic route ran. Keep c1 unchanged
and c2 open. If a maintained route becomes available, replace the
client choice plus bind with it in all three tables. Require it to reject
or explicitly refresh stale candidates, refuse incompatible choices
and preserve ambiguity absent explicit author direction. No distributed,
remote, crash, cross-target or general contract claim follows here.

## Registration, correction and replay

The source was 24d7c4f40ab8f71474a4c612d620f93cd7967720. Remote branch
reads on work-1098-provider-selection-races-dec25 confirmed the
[protocol](https://github.com/aivibeflow/LLMLang/commit/dc454cac31c29a0ad76bc2596e39ba59c4ab476a)
and [first runner](https://github.com/aivibeflow/LLMLang/commit/60cb03a1df175c6715760a344c79125af5d1f085)
before observation. The first runner took the first private 43 instead
of public 42. All 81 original decisions are excluded. Preserve the
[497 memory](initial-memory.json.gz), [498 JSON](initial-json.json.gz)
and [496 SQLite](initial-sqlite.json.gz) calls as wrong-subject evidence.
Remote confirmation of [the qualification correction](https://github.com/aivibeflow/LLMLang/commit/9d25b9d99d748c675726d050d0186e185ae4d4f9)
preceded all three full reruns. Corrected calls total 1,513, including
324 errors. No store exceeded 800 calls per run or required an in-run
retry. All six collections used the same ordinary Linux x86-64 daemon
with SHA-256 `8d9fbe8a964f6f3f4907c5c78fa5e8f4d1492c6a8af062e4668ec1c7b92ff07a`,
Rust/Cargo 1.85.1, Boogie 3.5.5 and Z3 4.13.3.

Run [the producer](run.py) from the correction commit with a writable
parent directory. Parallel winners, temporary paths and IDs can vary.
Use the first runner pin for the original behavior.

```sh
d=research/semantic-representation/RT-35/CONCURRENT-WRITES-01
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
for s in memory json sqlite; do
  python3 -B "$d/run.py" draft/build/server/target/debug/llmlang-server "$s" "/tmp/rt35-$s.json.gz" || exit 1
done
```

Audit the archived runs from the report commit with registration history
available. The checker pins the archived binary and runner inputs.

```sh
d=research/semantic-representation/RT-35/CONCURRENT-WRITES-01
python3 -B "$d/verify.py" | diff -u "$d/audit.txt" -
```
