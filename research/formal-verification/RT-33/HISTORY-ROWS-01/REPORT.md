# HISTORY-ROWS-01 · The version edit cleared the history required by the control

**Registry study ID** `smt-32-37-integration` · RT-33 · **c3 open**
· 2026-12-26 · Local executable evidence, incomplete comparison.

**The paired question is inconclusive.** The first control preview
refused the original stdlib `first` run with `RequiredEvidenceMissing`.
The stored report was unavailable. No short-budget request or commit
was reached. An IDE cannot use this version edit to carry the imported
pin into the planned comparison. There is no result about recovery
after aggregate exhaustion or equivalence of commit behavior.

## Authorization and chronology

The coordinator explicitly approved one fixed-order HISTORY-ROWS-01 pair
at the public [protocol](https://github.com/aivibeflow/LLMLang/commit/e0bef1b0a7b4e7429410ce9812784024b1bb0a71)
and [manifest](manifest.json) with the retained binary, 600 s collection,
120 s audit and seven offline controls, no retries and a stop on mismatch.
Approval was received before the first post-approval clock check at
2026-12-26 21:44:56 UTC. The exact message timestamp was unavailable.
This was the owner-authorized legacy wave. No governance development
or journal workflow is asserted active. No ADR or acceptance policy changed.

All times below are UTC on 2026-12-26. The isolated branch
`research/smt-history-2e7c224c` retained this Git parent chain.
The first three times are commit timestamps. A separate preflight
read confirmed the published head before observation.

| Time | Event |
| --- | --- |
| 21:39:47 | [Source](https://github.com/aivibeflow/LLMLang/commit/69dc5e0fa7999622ac15535e13259ff95d8aa298) on f694e6169a311265a79992b59103e05efb8b8d98 |
| 21:39:57 | [Development evidence](https://github.com/aivibeflow/LLMLang/commit/34568ae32440d5d46daace424f62cb7ba64dcc4d) |
| 21:43:23 | Protocol e0bef1b0a7b4e7429410ce9812784024b1bb0a71, tree bb414086c42fb8f93ea0d1d56f51f984cfb927c9 |
| 21:45:15–21:45:38 | Remote head, public clone objects, detached clean checkout, manifest and retained bytes checked |
| [21:45:48](evidence/start.utc)–[21:46:01](evidence/end.utc) | Single collection attempt stopped in control |

The coordinator pinned manifest blob `7c65cb623659e602b0d35587b4b1f5e0cb064265`.
The blob and working file independently gave SHA-256
`05698bbdebb577ff282aaf48675caad0c142fd119415efb0b517112d42c0f4d6`.
All 11 Git inputs and 241 [dependency entries](dev/dependencies.sha256)
matched before collection. The executable was
`56bd62270d42e150bcd7d2189f90bc1f732621f46f55f069b5025c6acf0b849b`.
See [development provenance](DEVELOPMENT.md) for the timed-out clean
build, cached rustc inputs and original tested tree. The host, retained
build and capture remain trusted. No substitution, amendment or retry.

## Test and stopping point

The [prospective design](protocol.md) added stored report identity and
ordinary local commit verification to the earlier preview-only tests.
It specified separate temporary daemons and known project inputs. The
[collector](collect.py) imported builtin, syscalls, darwin_io and stdlib,
opened revision zero, and changed only the package binding version from
0.9.42 to 0.9.42-history-2e7c224c. Revision one reported no affected
functions. The typed request included the exact original assertion
stream, selected cap two and aggregate cap six. The daemon refused it
with the message “verification requires one exact rechecked Boolean run”.
The client recorded the same refusal. The frozen collector next attempted
the control report read. Its RPC exception terminated collection. The
[trace](evidence/collect.stderr) supplies the exception message. The
capture contains the exception class and URI without a raw RPC error body.

| Planned operation | Attempted / planned | Outcome |
| --- | ---: | --- |
| Control application RPCs | 9 / 13 | Six setup successes, one discovery, one refusal, one failed read |
| Refusal arm RPCs | 0 / 15 | Unavailable |
| Ordinary commits across both arms | 0 / 2 | Unavailable |
| Complete matched pairs | 0 / 1 | No comparison |
| Fresh solver checks and offline alterations | 0 / 2 and 0 / 7 | Audit skipped after collection failure |

[Collection](evidence/collect.json) exited 1 in 12,901,161,061 ns.
The 9 of 28 attempted application RPCs took 11,755,548,253 ns in total,
including 5,019,699,310 ns for the refused preview and 1,878,386 ns for
the report read. RPC time is included in collection. No timeout, discarded
attempt, held-out evaluation or sampling inference. [Stdout](evidence/collect.stdout)
was empty. The [raw capture](evidence/raw.jsonl.gz) is 13,679 bytes,
SHA-256 `50bc1fd7712ef8594360c1edb77d25b4a18c5cefcec5068e41ca44263e110586`.
Recompute this prefix with
`python3 -B research/formal-verification/RT-33/HISTORY-ROWS-01/counts.py`.
This post-observation accounting does not replace the [frozen audit](audit.py).
The protocol's exit-on-error shell stopped before that phase. No row usage
was returned, so six is a requested limit only.

## Source explanation and remaining test

I chose a new binding version to avoid a publication collision and missed
the edit's history invalidation. For the observed 2.5.8.1.1 edition, the
[edit path](../../../../draft/src/server/changes.rs#L1890) clears both
verification tables after processing the change set. The early return for
[exact layouts](../../../../draft/src/library/language_version.rs#L15)
does not apply. [Edit validation](../../../../draft/src/server/lib.rs#L625)
updates call obligations without restoring the imported body run.
[History selection](../../../../draft/src/server/verification_runs.rs#L211)
needs the exact row. The [post-verification gate](../../../../draft/src/server/boolean_requirement.rs#L116)
refuses a missing unique replay or unsuccessful report before storage.
This source explanation is consistent with the refusal. The RPC alone
does not distinguish all reasons for a missing match.

For [c3](../../../research-management/registry/stage-2.json), capability
discovery and a typed refusal leave successful round trips, resource
exhaustion, cancellation and session recovery unresolved in this pair.
Before a separately approved comparison, establish a genuine editable
revision with newly issued, independently checked history for both current
obligations and a valid local commit destination. Bind the new pins and
verify the control can commit in development. Preserve existing history
invalidation and the mandatory commit check. No criterion status changed.
