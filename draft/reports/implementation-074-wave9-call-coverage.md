# Wave 9 call history and current requirements

[Ledger](implementation-074-wave9-call-coverage.json) canonical SHA-256
`115538738c0a42c1212f7d6883498ab52c9e38ecf96e759b641dfb4cda59655b`
matched across File and SQLite. This extends the [dependency audit](implementation-074-wave9-dependencies.md)
on its exact disposable wave 9 server and graph overlay. No publication changed.

## Missing historical call runs

Across 23 owner paths, all 178 occurrences are selected live edges. None
are historical-only or unselected. They have 130 distinct obligation
hashes and 160 distinct combinations of obligation, check family and
current evidence digest. Each ledger row records those three fields.
The digest covers the sorted current v3 site contexts or cleanup proof,
plus the provider proof pair where applicable. The same stored
obligation can encounter different current provider premises.

The audit checks the obligation identity and caller context, including
dependent import inputs, specialized errno, bootstrap, hosted stdio and
literal write queries, or the selected cleanup proof row. It compares
required and provided contracts on the actual selected providers. In
all cases these contracts coincide and no requires rule occurs.

* 168 occurrences (150 distinct combinations) require the empty contract.
  There is no behavioral precondition to discharge or stronger refinement
  to prove for these edges. This says nothing about the absence of effects.
  These include 39 errno adapter edges, 23 assumed syscall primitive
  edges, 13 exact selected I/O edges, five conditional cleanup edges and
  eight scalar or length edges. The ledger lists every family. Separate
  ownership checks, native translation conditions and primitive assumptions
  from the dependency audit still apply. In particular selected I/O
  identity alone establishes no provider behavior.
* Ten occurrences require checked arithmetic contracts. The dependency
  report's specialized checks matched fresh selected provider body and
  public-refinement checks and their exact workspace run IDs. The two
  stdlib selections each have three implementations and six distinct
  current VERIFIED obligations, twelve total. The ledger maps each
  provider and implementation to pairs of obligation and check digests.
  A missing fresh result fails the audit even with archived evidence.

No additional uncovered behavioral requirement surfaced in this
denominator. **Zero of the 178 received a separate call verdict.**
In wave 9, `verification_runs.rs::project` skips the call row when
neither a caller precondition result nor an applicable refinement
result is present in that workspace's projection. An imported provider's
separate body or binding proof does not automatically populate this
caller table. The reopened workspaces retain all 178 obligations.
No replacement verdicts were synthesized. This does not establish
general implementation coverage or require a change in proof policy.

## Pending process work

The nine pending workspaces have 115 distinct current process obligations
for 60 distinct contract rules. Two selections each cover hello (5),
echo (9), calculator (27) and balance transfer (14), plus copy_arity (5).
Formal statuses are six PARTIALLY_VERIFIED, two ASSUMPTIONS_RECORDED
and one NO_OBLIGATIONS. Their imported history includes 230 PASSED
and 115 NOT_RUN rows for the matching obligation IDs. Current verification
returned 115 NOT_RUN results and kept all nine reports unsuccessful with
PROCESS_CASES_PENDING. Running the candidate requires explicit process
execution. Neither imported successes nor a formal result satisfy that
request. This audit ran no optional process cases and adds no CI gate.

## Replay

Use the build and tool versions from the dependency audit and substitute
`wave9_call_coverage.py` for `wave9_dependencies.py` in its command.
The measured replay reused that audit's clean Git captures, reopened
both stores through MCP and inspected the resulting workspaces. It then
repeated ordinary verification of Linux examples stdlib and calculator
per store. The script also supports regenerating the underlying captures
from scratch. The reopened stdlib gate additionally sees reverse
dependents imported later, so the check retains every original site and
requires the expanded gate to succeed. Each store rechecked two package
certificates and avoided two solver checks for stdlib. No such hits were
counted for calculator. These counters do not imply arithmetic proof reuse.

Four independent negative checks per store rejected a forged context,
changed provider imports, missing fresh arithmetic results and missing
current process attempts. The earlier dependency mutations remain in the
baseline audit. Darwin and libm stayed inspection-only. No certificate
issuance, historical solver sweep or full build matrix was performed.
