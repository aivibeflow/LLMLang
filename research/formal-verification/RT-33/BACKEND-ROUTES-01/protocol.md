# BACKEND-ROUTES-01 · backend-claim-correspondence

Baseline c11c5b8a43ce6a108a4170ce0009a1e96205901a, draft tree
42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea. Exploratory under ADR-082/083.

* c3. Check source, generated obligations, exact queries and publication decisions together on each supported production route.
* c4. Test production invalidation after changes to contracts, bindings, consumed premises and applicable renderer or verifier versions. Compare each reuse decision with fresh verification.

Does each ordinary verify and commit retain the correct proof subject?
Sample each dispatch family in Server::prepare_backend and check_plan using
the cited baseline test authors in capture.py. Include the full pinned stdlib
snapshot for syscall assumptions. Keep pure structural decisions, enumerated
concurrency, conditional premises, managed Boogie and direct solver checks
separate. Do not infer a proof from VERIFIED or zero solver work.

For each family verify a good candidate once under A. Restart with the same
catalog on the exact candidate under A and C, and separately author the changed
candidate(s) after priming A. Match each against a separate fresh catalog
with the selected tool. Repeat preview then commit in both. Use stock JSON
daemons, 90 s RPC timeout, 1800 s per capture, seeds 37 and 91. Pin tools to
BACKEND-INTEGER-REUSE-01/protocol.json A and C and Boogie, recording actual
server digest. Record errors and retry setup failures, preserving initial attempts.

Expect successful base publications (allow identical version conflicts for
the bundled stdlib), refusal for incorrect claims and unsupported forms.
Expect only applicable successful subjects to be reusable, misses for changed
claims, providers, state premises and solver identities on solver-dependent
jobs. Compare observed residual checks to fresh checks minus previously
proved matching subjects. Count exact repeat traffic separately, including
uncached checks. Record partial reuse and unexpected hits or misses.
No change to an embedded generator is implied by a solver change.

Independently compare selected SPG, authored operations, role evidence, package
tables, queries and solver replay. Use input-specific source oracles for
claim changes, including subtraction of invalid relaxed result 2 from the
release/acquire outcomes, field invariants, fixed record tag, exact floating
identity, pointer origins and byte updates. A different selected subject,
unmatched formula, unaccounted hit, false publication or missing premise
falsifies the corresponding claim. Reject missing, repeated, stale, swapped
and verdict-only edits to evidence. Report every unresolved mapping,
unavailable integration and unsupported negative separately. No closure
from dispatch coverage alone.

## Amendment after initial seed 37

Keep the initial capture. Its composition author omitted the export needed
for commit. Add an unrelated plain exported function. Import the bundled
stdlib with its three direct dependencies before opening it and select a
new version for publication. Include the layout premise and portable
provider admission branch, with result >= 0 vs result == 37 over providers
37 and 81 and an unsupported conditional caller. Include missing Boogie
on the same proven scalar candidate. Preserve receipt contents and inspect
the candidate after repeat as well as before preview. Rerun all arms.
For concurrency expect partial success with primitive assumptions. For
sequence distinguish UNKNOWN from rejection. Both must refuse a bad edit.

## Recovery of two incomplete families

The unrelated scalar anchor needs an explicit return. Preserve non-JSON
cache artifacts as hex bytes. Repeat only the entire composition and stdlib
families at both seeds and retain the original cohort archives.

## Dependency identity amendment

Provider and atomic primitive packages built twice had different snapshot
IDs because their saved histories include timestamps. Their consuming
body and public contexts differed. Repeat every portable and concurrency
comparison with the prime's exact published dependency imported into fresh.
Require identical obligation rows. Count provider checks performed at
admission, including those formerly performed by setup. Preserve earlier data.

## Package history follow-up

Using both final captures, materialize every JSON package table of the
published fresh sequence-base and stdlib-base candidates. Import them
without any local provenance into new catalogs with A. Keep the imported
version and snapshot. Verify twice and request commit. Include a pristine
catalog per package and seed. Expect plain imported VERIFIED rows to save
zero checks. Only a checked Boolean certificate may avoid the matching
query. Compare with the full fresh wire, saved run provenance and exact
payload, including all six valuations of the two supported queries.
Record version conflicts separately from verification refusal.
Budget 360 seconds per seed. Preserve any import errors.

The JSON-only import lacked authoritative binary dumps. Keep those errors.
Reproduce the same source selection in a new production catalog and import
its real package directory. Require equal source and obligation tables
against the earlier capture and equal snapshot IDs across export and import.
Save both transcripts. Timestamped histories make a new snapshot.
