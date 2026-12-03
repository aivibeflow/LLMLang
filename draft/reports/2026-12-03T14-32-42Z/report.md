# Report — Safe Average and Checked Division over MCP (agent test task 001)

| Field | Value |
| --- | --- |
| Commit(s) under test | base `fe5f90b26089c04a3fda1779a53985abf2a09e7c`; verification round ran on precommit `d76406967344190c4de0d4f9da5e5972b2eccd27`, build round on `2a91e5eb8e19c34ae4c248f98637178e2d4676e7`, run round on `17627b6b0bfba9a28acb417ab9adeb25eeb24464`, follow-up rounds on `ff16898c55ccaa14682723051d80c542fe730141` and `024c6b423d372864465123099bd519d8b5f1b516` (all five squashed into `58c2b22aaaf0f11aaa972cb481b97301b78a351d`, `build-ok`; per-round hashes survive in the local reflog); final content commit `584f9816876349b76026df812837b613929e73ff` (all report documents and the complete example); the branch HEAD adds only the hash-record line and is identifiable via `git log -1` on the branch |

## Objective

Exercise the full LLMLang authoring loop over MCP against the running system
daemon: author a small program whose arithmetic cannot fail silently
(overflow-free `I64` average, checked division with explicit error
outcomes), specify it with contracts, verify with the real Boogie/Z3
backend, publish, build a native binary, run it, and honestly record the
error and timing statistics of the agent's own work. The result shows how
the toolchain behaves in agent hands end to end, including what the
contract verifier catches that types and compilation cannot.

## What was produced

Package `0011-safe-average` (version `2026.12.3`, language `1.5.7.0.0`,
dependency `builtin 0.3.5`, snapshot
`c7297a554f75b0c00eb4ec708f42b01c9b147a88a9e54728a1e9673045e216f3`),
checked in at `draft/examples/0011-safe-average/` (branch
`issue-safe-average-mcp-2` @
`9f60a5ccc83eb5e4c30b13a4936cb7c6e247ae6a`, not merged) with the full
commit output: thirteen table dumps with `.gitattributes`, the evidence
directory `verification/` in that package, and the timing/STATS files.
Functions:

- `average(a: I64, b: I64) -> I64` — `ensures result == quotient(a + b, 2)`,
  no error declarations: overflow-freedom on the full `I64` domain is a
  proven property, not a runtime check.
- `average_small(a: I64, b: I64) -> I64` — `requires` half-range on both
  operands, `ensures result == quotient(a + b, 2)`.
- `average_half(a: I64, b: I64) -> I64` — the dedicated scalar caller
  component: halves its inputs by construction and discharges the
  `average_small` precondition at its exact call pin;
  `ensures result == quotient(quotient(a, 2) + quotient(b, 2), 2)`.
- `div_checked(n: I64, d: I64) -> I64` — `ensures result == quotient(n, d)`,
  `error_declaration DivisionByZero` guarded by `d == 0`,
  `error_declaration ArithmeticOverflow` guarded by
  `n == -9223372036854775808 and d == -1`.
- `main() -> ExitStatus` — exercises near-extreme averages, negative
  truncation cases, and both division error outcomes, with run-time
  assertions on every result.

Integration channel: all toolchain work went through the MCP tools
(`llmlang_*` family, plus `list_mcp_resources`/`read_mcp_resource`)
against the already-running system daemon; no local daemons, clients, or
token/port setup. Two packages were published to the shared daemon state
directory in effect: this experiment's `(0011-safe-average, 2026.12.3)` —
the `(0011-safe-average, 1.0.0)` identity met at commit time belonged to a
parallel experiment and was left untouched.

## What worked

- Authoring over `apply_change_set`: 7 accepted batches (10 attempts).
  Contracts with `requires`/`ensures`/`error_declaration`/`error_guard`,
  nested `quotient` in predicates, exact call pins composed across batches —
  all accepted as documented.
- Verification: the final revision reports `scalar_status: VERIFIED`,
  overall `PARTIALLY_VERIFIED` with six registered `builtin` primitive
  assumptions; Boogie summary 8 verified, 0 errors. Verifier: **Boogie
  3.5.8.0, Z3 4.8.12** (from the verification report). The checked-in
  package was reverified after import with the same proof input digest —
  the check-in evidence round-trips.
- Publication and build: `commit_workspace` published snapshot
  `c7297a55...`; `build_package` returned
  `/home/iu.diachenko/tmp/llmlang-daemon/artifacts/c7297a55...-linux-x86_64`
  (with a companion `debug_artifact`) and `verification_status:
  "unchecked"`; the import smoke test returned the identical snapshot id,
  and a rebuild from the imported snapshot reproduced the artifact.
- Runs: three binary runs, all exit 0, byte-identical stdout, empty stderr:

  ```text
  avg(-9223372036854775807, 9223372036854775807) = 0
  avg(-2, -3) = -2
  avg_half(-9223372036854775808, 9223372036854775807) = 0
  div(7, 2) = 3
  div(-7, 2) = -3
  div(1, 0) raised DivisionByZero
  div(-9223372036854775808, -1) raised ArithmeticOverflow
  ok
  ```

## What did not work or was difficult

- The first `average` formula had a genuine truncation-direction defect that
  survived self-review; the verifier rejected it with a one-shot witness
  (`a = I64::MIN`, `b = 41075`). Fix cost: one full verify/apply cycle plus
  analysis.
- `put_function` by id replaces the *selection*, not the graph: stale
  objects keep their obligations and fail verification (fail-closed). The
  cleanup path (`remove_object` with row `content_hash`) is discoverable but
  is three steps of trial and error (extra field rejected; `expected_hash`
  semantics surface only through a Conflict message).
- The shared state directory makes `(package name, version)` a contested
  identity: a parallel experiment already owned `(0011-safe-average, 1.0.0)`,
  so the commit conflicted until the package moved to a calendar version.
- Process cases were deliberately omitted (empty entry contract): with a
  parameterless `main` the runs are identical, and the core deliverable is
  contract + verification + build + run. The three observed runs and the
  in-binary assertions carry the behavioral evidence instead.

## Timings

Methodology: `date +%s.%N` sandwich around every measured command; three
empty sandwiches measured **1.568 / 1.841 / 1.749 ms** of overhead.
Complete phase table (measured rows; `fix` interleaves):

| Phase | Duration (s) | Basis |
| --- | --- | --- |
| setup | 4.63 | measured, 3 rows |
| learn | 322.39 | 1 measured + 1 aggregated approximate row |
| author | 73.51 | measured, 3 rows (design thinking un-timed) |
| verify | 128.91 | measured, 13 rows |
| fix | 14.80 | measured, 7 rows (edits between failures un-timed) |
| build | 25.03 | measured, 4 rows |
| run | 34.18 | measured, 7 rows |
| report | 323.19 | squash 3.47 s + doc-writing block 316.47 s (bounded) + final content commit 3.25 s |
| **Total** | **926.64 measured / ~1318 wall** | 43 rows in timing_log.jsonl |

Per-command detail: the 41 pre-report events are in the log; MCP calls ran
6–21 s each (median ≈ 8 s), binary runs 6–9 ms each, and the largest single
event was the import+rebuild smoke (12.05 s).

## Error statistics

Total errors recorded: **10** — E1: 2, E2: 4, E3: 0, E4: 4, E5: 0.
Attempts: 3 verifier rounds + 1 check-in reverification, 10
`apply_change_set`, 2 `commit_workspace`, 2 `build_package`, 3 binary runs.
Per-error cause/fix/verbatim diagnostics:

- **E1 ×2.** (1) rev 3 REJECTED: truncation-direction bug in `average`;
  witness `a=-9223372036854775808, b=41075`, observed -4611686018427367367
  vs required -4611686018427367366; Boogie:
  `obligations.bpl(163,3): Error: a postcondition could not be proved on this return path`.
  Fixed by remainder-direction branches. (2) rev 5 REJECTED on the same
  postcondition — but from the *stale* pre-fix object still in the graph;
  fixed by removing both stale rows (`remove_object`).
- **E2 ×4.** `ValidationFailed: scalar body line 13, column 21: expected curly braces`
  (`and` is predicate grammar, not body grammar); `InvalidArguments: unknown field 'id'`
  (remove_object shape); `Conflict: removed object hash: expected Some(...), found Some("965d9693...")`
  (`expected_hash` is the row content hash); `Conflict: package version already identifies another snapshot`
  (shared catalog identity). Fixes: nested `if`, drop the field, read
  content hashes via the workspace object resource, calendar version.
- **E4 ×4.** Batch-generator `.format()` crash (braced bodies read as
  placeholders); a mis-targeted `cp` that briefly created a stray directory
  in the main checkout (removed, worktree copy verified byte-identical);
  seven late timing-log appends (restored verbatim-in-content, log
  re-sorted, disclosed); one duration first written as an estimate then
  corrected to the honest next-event bound.
- **E3/E5: none.** Both builds and all three runs succeeded on the first
  attempt.

## Assessment

- **Contracts caught what types and the compiler cannot.** The E1 defect is
  the exhibit: a branchy overflow-free average that is *almost* right —
  wrong only for odd sums with a negative half-sum base. It type-checks,
  compiles, and passes all the round inputs an author typically tries
  (including `-2, -3`, which passes by luck). The verifier's witness named
  the exact failing input and the reference replay confirmed the observed
  value; the postcondition pinpointed the obligation. This is the strongest
  possible demonstration for the task's thesis.
- **Diagnostics localized the fault.** The MCP failure entry carried the
  witness arguments and observed outcome; the Boogie trace pointed at the
  return path. No guessing was needed. The E2 diagnostics were equally
  actionable (line/column for the grammar error; the Conflict message even
  disclosed the expected vs found hash).
- **Fail-closed gates work as designed**, including against the agent
  itself: stale objects keep failing verification until removed, and
  unsupported/pending obligations block publication — the rejections forced
  restructuring (removing stale implementations), never contract weakening.
- **Friction worth improving**: replace-by-id leaving stale obligations, the
  three-step discovery of `remove_object` semantics, and shared-catalog
  version collisions for same-named parallel experiments.

## Improvements

- Report superseded implementation identities when a `put_function`
  replaces an id (or garbage-collect unreferenced implementations), so the
  stale-object rejection cannot happen.
- Document `remove_object.expected_hash` as the row `content_hash` and echo
  the required value in the Conflict message (it currently does — keep
  that), plus accept the implementation identity as `expected_hash` alias.
- Building on the `remove_object` ergonomics above, make replace-by-id
  report its impact instead of acting silently or automatically: replacing
  an implementation by id should neither auto-remove the superseded
  objects nor auto-re-pin its callers, but return the complete list of
  re-pin sites — every calling implementation and every binding that
  references the replaced identity, each with the contract demanded at
  that site — so the agent performs explicit, observable re-pinning and
  explicit removal of replaced objects, with visible obligations at each
  call site. This run paid both halves of the cost: a silent stale
  `average` produced the second REJECTED round (verify-rev5), and the
  hand-assembled equivalent cost two rejected applies (`InvalidArguments`
  on the `remove_object` shape, `Conflict` on `expected_hash`), 14.3 s of
  workspace-object reads for `content_hash` values, and a manual `main`
  re-pin with re-binding.
- Consider a namespace or owner prefix for parallel experiments sharing one
  state directory, so `(name, version)` collisions surface at
  `set_version` time instead of at commit time.

## Auxiliary scripts

All authoring glue lived in session scratch (`~/tmp/safe-average/`, outside the repository). **None of it is committed.** Every toolchain operation itself is a single MCP call; the scripts exist only because the authoring protocol forces client-side composition: a braced-source body cannot reference `{"local":…}` objects in its `call("impl_hash", "contract_hash", …)` pins (64-lowercase-hex literals only), `apply_change_set` takes the final operations JSON as-is, and each batch's `identities` map is returned exactly once with no server-side name-to-hash table to query later. Scalar-only call chains could collapse into one batch via the structured-statement shorthand, but the native `main` body is braced source, so cross-batch hash substitution was unavoidable.

| Script | Purpose | Why needed | Where it lives |
| --- | --- | --- | --- |
| `author.py` | Holds the function bodies and contract rules as `@TOKEN@` templates; emits `batch_a.json` (10 ops: version, dependency pin, 6 contracts, `average`, `average_small`, `div_checked`) and renders `batch_b.json` / `batch_c.json` by substituting the 64-hex implementation and contract identities returned by the previous `apply_change_set` into the `average_half` and `main` call pins | The MCP tool accepts only fully resolved operations; no server-side templating or symbolic pins exist for braced source, so caller bodies must be re-rendered client-side from each batch's `identities` result | `~/tmp/safe-average/author.py` (session scratch, not committed) |
| `fix_batches.py` | Fix-round batch builder: `batch_d.json` (replacement of `average` after the E1 truncation defect) and `batch_e.json` (re-pinning `main` at the new `average` identity, re-binding `0011-safe-average.main` with the old implementation as `expected_implementation`) | Replacing one function changes its content-addressed identity; every referring body and the binding must be rebuilt with the new hash — the same cross-batch substitution problem during the verify/fix loop | `~/tmp/safe-average/fix_batches.py` (session scratch, not committed) |
| `identities_a.json`, `identities_b.json`, `identities_d.json` | Captured `identities` maps from the accepted `apply_change_set` results, feeding the batch builders | The maps are returned once in the apply result; nothing else in the toolchain exposes a queryable local-id-to-hash view (workspace object resources address rows by implementation hash, which is itself the unknown being carried) | `~/tmp/safe-average/` (session scratch, not committed) |
| Inline Python appenders (timing_log.jsonl rows; log.md event-table assembly with epoch-to-UTC conversion) | Honest-measurement bookkeeping: append one JSONL row per date-sandwich event; generate the report's event table from the log | Measurement of my own work is the experiment protocol, not a toolchain capability — the tools report outcomes, not client-side wall durations | Not files: inline heredocs in the session shell (output committed as `timing_log.jsonl` and `log.md`) |

Candidate toolchain features surfaced by this glue: symbolic or same-batch `{"local":…}` references allowed inside braced-source `call(...)` pins (would collapse all batches into one and retire `author.py`/`fix_batches.py` almost entirely), and a server-reported `duration_ms` on each tool result (would thin the sandwich appenders, keeping client-side wall time as an honest cross-check); the `remove_object` `expected_hash` ergonomics friction is already covered in the report's Improvements section.

Reproducibility: the scripts are not needed to reproduce the artifact — verification, publication, build, and run are single MCP calls against the checked-in package, and the complete program is recoverable from the committed dumps (`functions.json` `canonicalBody`, `contracts.json`, `contract_rules.json`, `bindings.json`), while the exact per-batch operations and identity substitutions are recorded step-by-step in `log.md`; only the throwaway batch-composition scripts would have to be re-derived, and only for a from-scratch re-authoring of the package.

## References

- Example package `draft/examples/0011-safe-average/` — branch
  `issue-safe-average-mcp-2` @
  `9f60a5ccc83eb5e4c30b13a4936cb7c6e247ae6a` (final commit of this
  experiment, not merged to the main branch at the time of writing)
- `timing_log.jsonl` and `STATS.md` in that package — raw measured data
- [log.md](log.md) — chronological event table, verbatim diagnostics,
  commit sequence
- [task statement](../../../agent-test-tasks/001-safe-average.md) and
  [task.md](task.md) — verbatim task texts
