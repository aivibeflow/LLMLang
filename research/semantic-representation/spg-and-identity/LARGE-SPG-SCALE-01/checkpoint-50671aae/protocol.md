# U135 checkpoint baseline protocol

Partial engineering evidence for plan-adr row 135 and unified-spg-scale c1.
Does adding the shared scalar postcondition introduce outsized stage costs
at fixed size, and what does a repeated request reuse? No closure decision.
The [blocked helper discovery campaign](../proof-workload-control-blocked.md)
remains blocked. This distinct experiment measures live Rust heap requests
in the test process, independent of PID discovery or helper RSS.

Use production and original fixtures from 50671aae5615bd80af067419c2546ba82904aa4e
under draft/build. Compile locked release integration tests, with a test-only
copy of server/tests/large_spg_migration.rs and library/tests/support/large_spg_markers.rs
instrumented before collection. Preserve the package and mapping audit in
library/tests/large_spg_package_audit.rs unchanged. Retain CI cache journal.
No verifier, store, or required CI changes.

* Seed 0, N=10 and 100 plus main. Three rounds each, literal/proof,
  proof/literal, literal/proof. Match bodies, signatures, JSON store,
  binary persistence and tools per pair. Only the proof arm sets
  LLMLANG_LARGE_SPG_WORKLOAD=literal-shared-postcondition. No imports,
  edges or preconditions. Each process starts fresh with private state.
  Repeat verify_workspace on revision 1 before commit, require matching
  proof results. Migrate once per state. Repeat index build/rebuild, graph
  admission, closure validation, VersionHash, binary publication and
  resolution by reload on that converted package using fresh output paths.
  First/repeat labels do not assert filesystem coldness or cache hits.
* Use monotonic elapsed ns and start/peak live requested bytes via System
  global allocator accounting, resetting peak at stage entry. Validate
  with a retained 1 MiB allocation before measurement. Report process
  high-water RSS separately. No foreign heap, resident-page or child
  attribution from allocator bytes. Use existing independent audit per arm,
  require exact submission, literal, contract, proof and migration joins
  as in [prior subject](../proof-workload-amendment.md), stable version and
  query per size within arm. Reject missing, changed, duplicated or
  wrong-subject checks. Keep failures. Stop on failed control or mismatch.
* Separately exercise unchanged library/tests/large_spg_scale.rs chain
  and wide stamped tuples at 100, 1000, 5000 (seed 4), once each,
  plus version_record_boundary including exact limit and limit + 1.
  These correctness controls cover shapes absent from the proof subject.
* Allow 30 minutes for build, 300 seconds per execution and 45 minutes
  for collection, 16 GiB runner, 64 MiB retained. Save raw records.
  Report medians and ranges, paired differences, no inference across
  machines. Investigate median proof costs over twice literal with
  >1 ms or >1 MiB extra, or >15x growth for 10x N above these floors.
  Unexplained excess, invalid proofs or missing evidence block acceptance.
  Compare counted work and code paths before attributing differences.
  Recheck on exact integration candidate if relevant inputs change.
