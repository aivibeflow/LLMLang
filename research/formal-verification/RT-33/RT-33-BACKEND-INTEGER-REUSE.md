# RT-33 — Ordinary integer claims across fresh verification and reuse

- **Registry study** `backend-claim-correspondence`, c4
- **Experiment** `BACKEND-INTEGER-REUSE-01`
- **Baseline** LLMLang Draft #1098 head `a8b17c5fa5732578d8f44e280ce654d1656a8831`
- **Evidence** Stock MCP authoring, verification and publication, exact generated Boogie and solver requests, bounded integer and ABI oracles, and independent solver replay
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)

## Question and prospective protocol

Does an ordinary scalar verification result remain applicable only to the checked integer claim after a change to its consumed contract, exact callee, layout premise, or solver version? A fresh catalog for the exact candidate provides the comparison. An accepted negative, different current proof subjects, mismatched shared queries or reuse without evidence would falsify the corresponding scoped result.

The [protocol](BACKEND-INTEGER-REUSE-01/protocol.json) and [fixtures](BACKEND-INTEGER-REUSE-01/fixtures.json) were first published at `c7a383f0bf87f1c31ea00c5dc9a34b871ff6c3b1`. The [runner](BACKEND-INTEGER-REUSE-01/capture.py) and a newly available Z3 release were published before measurement at `486f8c1ad059fbae3f00df5b2b7fde8d891ccff9`. The initial tool arms used new package versions. They preserved the source objects, exact call obligation and generated program, while new package selections changed the saved body and public-refinement context identities. Before further observations, `9e9694f962006026b55084cf4993d0902f178293` added three same-revision restart controls with matching fresh catalogs. A remote read confirmed each registration. The final cohort repeated the original nine arms and added the three controls on both seeds. The initial seed archives preserve the earlier attempt.

## Registered receipts

The [receipt audit](BACKEND-INTEGER-REUSE-01/prior.py) recomputes selected results from the five receipts already cited for c4 in the [Stage 1 registry](../../research-management/registry/stage-1.json). The [receipt projection](BACKEND-INTEGER-REUSE-01/prior.json) records their input digests and the checked rows. This was an archival review.

| Registry report | Recomputed result and evidence boundary |
| --- | --- |
| [r28](RT-33-F32-VERIFIER-ARTIFACT-REUSE.md) | Same-version solver artifacts produced five queries for each first artifact or independent fresh verification and zero on exact repeats and the return to A. |
| [r30](RT-33-SEQUENCE-PIN-REUSE.md) | Provider B acquired an exact call obligation distinct from A. B rebound and B fresh had the same obligation, with zero and one direct checks respectively. The finite oracle found 42 UNSAT groundings for each correct provider and 20 SAT plus 22 UNSAT groundings for the bad provider. |
| [r31](RT-33-RECORD-CLAIM-REUSE.md) | A rearranged record claim changed the contract and needed two direct checks on its first edited and fresh previews. A false record claim also needed two, and its 256 grounded violation checks were satisfiable. |
| [r32](RT-33-F16-ZERO-CLAIM-BOUNDARY.md) | Four signed-zero boundary arms each recorded five queries. Excluding negative zero removed each observed failure. This compares claim applicability without a paired warm reuse run. |
| [r33](RT-33-F32-VERIFIER-CATALOG-RESTART.md) | Both JSON and SQLite had five direct queries for each first solver artifact and zero for the tested matching restarts and return to A. It tested distinct artifacts of the same solver release. |

The new cohort compares the supported Boogie scalar route on U8 and layout-dependent U64 claims and includes an actual change of Z3 release. It adds no evidence from a timing or recursive workload.

## Workload and independent checks

The U8 provider returns `n + 1` for `n <= 5`. The caller forwards through an explicit implementation hash and required contract hash. The caller's own provided and public contracts stay fixed. One arm rewrites the required equality in reverse order. Another weakens the consumed guarantee to `result >= n`. The binding arm selects a different implementation that computes the same result using a local copy. The independent oracle considers all 1,536 input/output pairs over six legal arguments and 256 possible U8 outputs. The weaker premise permits 1,515 outcomes that fail the caller's claim. Every concrete invocation of both exact providers in the admitted domain still returns `n + 1`.

The U64 function returns the size of a record with fields U8 and U16. Widening the second field to U32 changes the selected structure revision while preserving the authored source string and contract. The stored source resolves that name to an exact structure identity. The oracle independently computes alignment and end padding and checks the sizes against a second host ABI representation. The sizes are four and eight bytes. The portable negative retains the four-byte structure, but its declaration omits the exact Linux x86-64 target required by this layout operation.

```mermaid
flowchart LR
    A["Pinned bodies, contracts and structure selections"] --> B["Stock workspace authoring"]
    B --> C["Catalog seeded by reference verification"]
    B --> D["Independent empty catalog"]
    C --> E["Preview, repeat and commit"]
    D --> E
    E --> F["Stored role identities and captured Boogie and SMT requests"]
    E --> G["Publication or refusal"]
    A --> H["Separate integer and ABI checks"]
    F --> H
    G --> H
```

The runner records ordinary MCP operations and reads back the stored semantic program graph and saved roles. Local forwarding observers capture the complete Boogie file, procedure-selection arguments and SMT requests. They forward to the pinned installed tools. The independent [auditor](BACKEND-INTEGER-REUSE-01/audit.py) reconstructs the relevant source obligations, binds the wire's procedure labels to the exact report subjects and replays the SMT requests. It compares the complete Boogie source and the sections targeting the same verification condition across seeded and new catalogs. It separates a version probe from a logical query and a solver verdict from the publication outcome.

## Matched outcomes

Counts in the middle columns are logical `check-sat` commands in each preview or commit phase. Every nonzero cell below involved one Boogie proof process per listed phase. Zero means the runner captured no proof process or logical check for that phase. A few warm requests still queried the installed solver version.

| Arm | Seeded first / repeat / commit | Fresh first / repeat / commit | Ordinary outcome in both tracks |
| --- | --- | --- | --- |
| Base U8 call | 4 / 0 / 0 | 4 / 0 / 0 | Verified and published |
| Equivalent required equality | 4 / 0 / 0 | 6 / 0 / 0 | Verified and published |
| Weaker required guarantee | 5 / 2 / 2 | 7 / 2 / 2 | `UNKNOWN`, publication refused |
| Changed exact callee | 4 / 0 / 0 | 4 / 0 / 0 | Verified and published |
| Four-byte record | 2 / 0 / 0 | 2 / 0 / 0 | Verified and published |
| Eight-byte record with four-byte claim | 3 / 2 / 2 | 3 / 2 / 2 | `REJECTED`, publication refused |
| Four-byte record without host scope | 0 / 0 / 0 | 0 / 0 / 0 | `UNSUPPORTED`, publication refused |
| Solver B at the new package version | 4 / 0 / 0 | 4 / 0 / 0 | Verified and published |
| Solver C at the new package version | 4 / 0 / 0 | 4 / 0 / 0 | Verified and published |
| Exact revision restarted under A | 0 / 0 / 0 | 4 / 0 / 0 | Verified and published |
| Exact revision restarted under B | 4 / 0 / 0 | 4 / 0 / 0 | Verified and published |
| Exact revision restarted under C | 4 / 0 / 0 | 4 / 0 / 0 | Verified and published |

The equivalent and weakened required contracts acquired their own exact call obligation IDs. On their first seeded previews the server reused two checks of the still-applicable original provider and sent the new caller and consumed-contract checks. The independently fresh track checked everything. The matching verification condition sections agreed after excluding process reset boundaries. The weak query had an abstract countermodel. The ordinary replay independently observed the concrete body returning `n + 1` at its witness argument and left the failure unconfirmed. Commit returned `VerificationFailed`. Changing the exact implementation under the same required contract changed the call obligation and ran the new checks in both catalogs.

The layout route emitted literal 4 or 8 for the appropriate stored layout premise. The widened record generated a new body identity and context in both catalogs. The bad body counterexample was confirmed at result 8 and commit refused it. The portable arm refused `LinuxX86_64RecordLayout` as outside the declared platform scope before invoking Boogie or Z3.

In each fixed-revision arm, the captured training preview under A started four checks. The runner then restarted the daemon on the same draft revision. The A restart reused all four proof results. Both the same-release B artifact and the new 4.15.4 C release started four fresh checks. Their subsequent exact repeats and publication used the newly verified results. First seeded and fresh checks for B and C had matching obligation inventories and query sections. The fixed-revision trio shared the same source and obligation identities across all three tools. Both A and B report 4.13.3. Tool C reported 4.15.4 and passed the ordinary publication gate. The observer wrapper's path and bytes also change with its designated real executable. The evidence establishes invalidation across the actual supported tool configurations and does not decompose that effect into wrapper, binary or version-string contributions.

## Criterion boundary

The study exercises all four change classes in c4 on the ordinary scalar route with each reuse decision compared to a fresh verification. Its strongest new evidence is a supported solver release change on the same uncommitted revision after a demonstrably reusable predecessor, and the partition between reused provider evidence and newly checked caller evidence. The ordinary path confirmed two different refusal classes for supported source candidates and one separate missing-platform-premise refusal.

The archived MCP statistics distinguish these observed local verdict-cache hits from reuse via `verification_runs` or certificates: all lookup, reuse and certificate counters exposed for those latter paths stayed zero across the 132 phases reporting `cache_stats`. This experiment does not measure imported verification records or certificate replay.

The tested route embeds its generator. A separately selectable renderer and corresponding version-only change were unavailable through these operations. A layout change necessarily changes the exact structure stored in the function's source. This fixture cannot vary just a detached layout fact while holding the exact structure pin fixed. Successful verification here uses observed solver verdicts, without independently checked certificates or a general source-to-query proof. This supports c4 for the tested scalar route. The shared criterion remains open pending independent review and any required cross-route or renderer qualification. The branch carries no registry verdict.

## Reproduction

The [experiment directory](BACKEND-INTEGER-REUSE-01/) contains both initial and final raw archives and [the audited projection](BACKEND-INTEGER-REUSE-01/audit.json). The archived audit uses the final cohort. Use Linux x86-64, CPython 3.12.14, the pinned Toolchain from Rust 1.85.1, Boogie 3.5.5 and its .NET runtime. Server, Rust source trees, dependency lock and tool executable identities are in the protocol. The second release can be provisioned in an isolated directory from `z3-solver==4.15.4.0`. Use the exact three pinned binary artifacts and the same Boogie launcher with its managed store. Supply absolute paths to the binaries and an output directory outside the checkout.

```sh
set -eu
study=research/formal-verification/RT-33/BACKEND-INTEGER-REUSE-01
registration=9e9694f962006026b55084cf4993d0902f178293
mkdir -p "$OUT"
python3 -B "$study/prior.py" > "$OUT/prior.json"
cmp "$study/prior.json" "$OUT/prior.json"
for seed in 37 91; do
  python3 -B "$study/audit.py" "$study/raw-$seed.json.gz" "$Z3_A" > "$OUT/archived-$seed.json"
  cmp "$study/audit.json" "$OUT/archived-$seed.json"
  PYTHONHASHSEED="$seed" timeout 360s python3 -B "$study/capture.py" \
    "$SERVER" "$BOOGIE" "$Z3_A" "$Z3_B" "$Z3_C" "$OUT/raw-$seed.json" "$registration"
  python3 -B "$study/audit.py" "$OUT/raw-$seed.json" "$Z3_A" > "$OUT/audit-$seed.json"
  cmp "$study/audit.json" "$OUT/audit-$seed.json"
done
```

Both archived receipts and two fresh seed captures reproduced the same audited projection from a clean detached checkout. The transition checker verified zero new criterion verdicts against the pinned integration head. The registry check returned `new report has no study` because the new evidence link is pending integration.

Q1 and Q2 are supported by the reachable preregistration and exact observations. Q3 covers the independent subject comparisons, finite/ABI rules and solver replay. Q4 identifies the matching evidence and unsupported extensions. Q5 is the self-contained branch report and artifacts. Independent interim review and registry linking belong to the integration owner. The Mermaid diagram was checked against the observed request sequence.
