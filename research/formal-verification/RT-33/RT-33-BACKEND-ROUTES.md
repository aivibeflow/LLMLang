# RT-33 — Production verification routes across publication and reuse

**Study** `backend-claim-correspondence`, c3 and c4 · **Experiment** `BACKEND-ROUTES-01` · **Updated** 2026-12-25
**Status** Partial executable evidence. Both criteria remain open. No decision requested under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) or [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and result

Can an ordinary workspace carry a successful check across a change to its proof subject? At [the baseline](https://github.com/aivibeflow/LLMLang/commit/c11c5b8a43ce6a108a4170ce0009a1e96205901a) the paired previews agreed on every tested publication or refusal. The solver release change invalidated the solver-dependent verdicts in this sample. Two Boolean certificates remained usable after checking their complete domains. Imported plain verdicts saved zero solver checks in the two package controls.

[The earlier integer study](RT-33-BACKEND-INTEGER-REUSE.md) established the managed scalar case. This extension follows the separate portable caller path in [provider admission](../../../draft/src/server/provider_admission.rs), the dispatch in [prepare_backend and check_plan](../../../draft/src/server/lib.rs) and local versus package [history](../../../draft/src/server/verification_runs.rs). It uses the actual MCP names `verify_workspace` and `commit_workspace`. A preview succeeds at the RPC level for some negative results. Publication requires the corresponding successful commit and package readback.

## c3 · Check source, generated obligations, exact queries and publication decisions together on each supported production route

Each of two seeds contributed 44 paired comparisons in 13 fixture families. Per seed, 25 verified and four partially verified candidates published in both tracks. Nine rejections, two unknowns, two unsupported reports, one missing-tool error and one UnsupportedProfile RPC refusal kept their distinct outcomes. Every negative failed to publish. [Seed 37](BACKEND-ROUTES-01/audit-37.json) and [seed 91](BACKEND-ROUTES-01/audit-91.json) give ordered query digests and exact subject and obligation inventory digests. The [archive directory](BACKEND-ROUTES-01/) contains the requests, stored SPG, reports, cache contents, Boogie programs and arguments, complete SMT inputs and package tables.

Each row below includes an unchanged restart and a Z3 release switch. Counts are logical checks on first preview in the seeded and fresh catalogs for the indicated change. A zero on a structural or enumerated route does not imply solver reuse.

| Family and consumed evidence | Discriminating control | Seeded / fresh | Ordinary outcome |
|---|---|---:|---|
| Scalar U8 call and exact required contract | Reversed equality, alternate implementation, weaker premise | 4 / 6, 4 / 4, 5 / 7 | Publish, publish, UNKNOWN |
| Linux x86-64 layout | Wider field, omitted target | 3 / 3, 0 / 0 | Reject eight-byte result, UNSUPPORTED platform premise |
| Portable I32 providers returning 37 and 81 | Require 37, conditional call | 3 / 3, 0 / 0 | Reject caller, UnsupportedProfile for target-dependent implementations |
| Record result | Rearrange fields, demand tag 2 for tag 1 | 2 / 2, 2 / 2 | Publish, reject |
| F64 call summaries | Changed provider and caller conditions including 2.0 at a 1.0 precondition | 47 / 52 | Reject |
| Byte prefix | Store 7 instead of the argument | 1 / 1 | SAT violation, UNKNOWN |
| Pointer origin | Offset substituted for selector | 0 / 0 | UNSUPPORTED |
| State compatibility, construction and mutation | Write negative balance | 3 / 14 | Reject |
| Staged observation | Set upper to 2 across a read with bound 1 | 4 / 8 | Reject |
| Parent composition | Require negative amount alongside nonnegative parent | 2 / 3 | Reject incompatible invariants |
| Managed region | Credit 6 instead of 7 after debit | 3 / 4 | Reject at publication |
| Atomic publication | Relax the acquire and release pair | 0 / 0 | Reject newly possible result 2 |
| Imported stdlib with generic arithmetic, sequence, record and syscall roles | Change solver release | 71 / 73 | Partial publication with assumptions |

Missing Boogie on the already checked U8 call yielded ERROR and commit refusal without a logical query. The embedded native verification routes did not replace it. The portable conditional is refused before normal reporting. The pointer expression lacks an admitted proof and the portable layout omits a required Linux fact. None of these shows a failed native execution. This study did not build native executables, select a detached VIR renderer, test every portable or generic specialization, or establish a checked translation for every stdlib role. The six stdlib read checks depend on syscall or primitive contracts. The concurrency check enumerates possible results under primitive assumptions. Neither partial result licenses unconditional acceptance.

## c4 · Test production invalidation after changes to contracts, bindings, consumed premises and applicable renderer or verifier versions. Compare each reuse decision with fresh verification.

Per seed the seeded first previews made 250 logical checks against 447 fresh, with 104 reported local verdict hits. Each track repeated 42 logical checks on second preview and again at commit. Counts exclude setup, priming and reimport controls. One job can generate several queries. The local hit count cannot be interpreted as the number of checks saved.

[The auditor](BACKEND-ROUTES-01/audit.py) derives expected survivors from the unchanged provider, compatibility, construction, guard and method groups. It checks the paired receipt union and overlap, recomputes integrity digests, validates reported hits and compares the residual query sequence to the independent fresh track. It replays captured SMT streams using the selected real executable. The comparison excludes direct transport timeout settings and separates Boogie condition sections at reset boundaries. The raw streams retain these bytes. The receipt keys include the environment. The audit compares keys with independent fresh results and does not reconstruct private environment values. Query positions for partial hits were calibrated using seed 37 after capture. Seed 91 is a reproducibility check, not a blind evaluation.

Source tables and the complete generated obligation inventories agree within each pair. The auditor recomputes obligation and run IDs and checks current contract, rule and implementation joins. It compares check roles, readback, package rows and first, repeat and commit traffic. Independent controls include the finite U8 relation and host layout from the earlier auditor, the concrete byte and record mutations, the state predicates and the four combinations of the two atomic observations. A stale request, omitted or duplicated phase, missing wire, wrong subject, verdict-only change, changed certificate and missing package runs must each fail. Digests identify observations. They cannot establish source equivalence by themselves.

**Untrusted history.** [The reimport control](BACKEND-ROUTES-01/imported.py) published a matching source and obligation inventory and imported the actual package into an empty catalog. The sequence package ran its one query again. The stdlib package ran 71 of 73 checks. The only two avoided queries matched the paired iterator and first-event Boolean rules. The auditor rebuilds their exact query digests, links the consumed runs, checks the payloads and enumerates four and two valuations respectively. The local restart under the new solver also checked both certificates. Recommitting the imported version after preview yielded Conflict in both controls because its snapshot was already bound. These conflicts are separate from the new-version publication tests.

**Limits and next test.** The audit checks the recorded source relationships and the matched wire. It does not independently derive each full Boogie, floating, generic or state translation from arbitrary source, prove the renderer correct, or reconstruct all verification context inputs. The solver switch changes wrapper and executable identity together. The production renderer is embedded in one pinned build. Independently test a second compatible server build with a real generator change and the same catalog, map each changed role to independently generated clauses, and extend to composed mutation, provider admission permutations and Alethe state replay. Process examples with explicit execution permission are a separate execution gate. These gaps keep both original tests open.

## Registration, failures and reproduction

The [protocol](BACKEND-ROUTES-01/protocol.md) records the question, falsifiers, baseline, budgets and amendments. All registrations were pushed and checked with a remote branch read before their respective trials on `work-1098-backend-reuse-dec25`. This is a worker branch, pending shared integration. The draft tree was `42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea` at the baseline and #1098 head `9e3bb2b35b58a4df4dd5627b1d60a0aa1af069af` at comparison.

| Registration | Inputs, attempts and handling |
|---|---|
| `0af6d87be5338d1fe6497b3d7d446454546991b6` | Initial seed 37 archived. Missing export and unavailable stdlib snapshot exposed setup errors. |
| `40bd03868774efe339db8f4b4808f915091c0705` | Full cohort, both seeds. Added target variants, receipt contents and candidate readback. |
| `499ca023b9f09e05d764e91d700b00e3755d7a7d` | Recovery archives replace composition and stdlib after correcting scalar return syntax and retaining binary certificate cache bytes. |
| `dca15e94f29212a9efedce4858fb8d9a8878f19c` | Dependency archives replace portable and concurrency arms. Building dependencies twice changed history timestamps and snapshot IDs. Importing the exact prime dependency fixed within-pair comparisons. Across seeds five inventories still differ, as recorded by compare.py. |
| `61f9e0e432962fc0bd42ab961bfb47c7e17dc996` | JSON-only reimports lacked required binary dumps. Both failed attempts retained. |
| `d2c7d9bec78cf9fa50572e554d746e8303f3fb6a` | Both reimport trials repeated on complete real packages. |

Use Linux x86-64, Python 3.12.14, Rust 1.85.1 and the [pinned Boogie 3.5.5, .NET 8 and Z3 artifacts A and C](BACKEND-INTEGER-REUSE-01/protocol.json). A is 4.13.3 and C is 4.15.4. The server built with `cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server` has SHA-256 `5c21a78d87d34d4406019516a880c8c10c952f02ac57b234a0beb81aa93c3c51`. Supply absolute paths. The independent archived audit needs only A and C.

```sh
set -eu
study=research/formal-verification/RT-33/BACKEND-ROUTES-01
for seed in 37 91; do
    python3 -B "$study/audit.py" "$seed" "$A" "$C" > "$OUT/audit-$seed.json"
    cmp "$study/audit-$seed.json" "$OUT/audit-$seed.json"
done
python3 -B "$study/compare.py"
```

For new observations export SERVER, BOOGIE, A, C and an empty absolute OUT directory. Run `bash "$study/reproduce.sh"` from the repository root. The script retains detached worktrees and all raw captures. The historical registrations specify which runner to use. The latest capture.py is only the final dependency amendment. Use the full commit chain for integration.
