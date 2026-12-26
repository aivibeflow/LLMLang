# BOOL-WIRE-REFINEMENT-01

Study smt-07-12-proof-checker c3/c4 under ADR-083. Freeze repository
c11c5b8a43ce6a108a4170ce0009a1e96205901a for every input below.
Can we prove the exact accepted witness language from wire text for
both shipped Boolean body obligations and match the actual checker?

* Reuse sibling SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/check.py archive,
  its two stdlib subjects and four source faults, plus all 13 O0 inputs
  from BOOL-DECODER-CONFORMANCE-01/raw.json (rekey these with first's
  manifest). For faults use current keys and zero selectors. Preserve order
  first, zip, faults in archive order, then conformance in file order.
* Compile unchanged Term and Query plus input/variable constants from
  draft/src/server/boolean_certificates.rs (blob 1f17975b5a2d09bf42b8d1260907dfb97c5cc466)
  with rustc 1.85.1 O3. Record parse result, every assertion value at every
  assignment, actual payload verdict. Exhaust every 2- and 4-byte suffix
  with correct prefix on shipped wires, retain all positive suffixes and
  loop coverage. Expect exactly the shipped vector each time.
* Use Lean 4.36 kernel reductions on exact wire strings to validate
  decoded tables and verdicts against these observations. Prove for arbitrary
  payloads that acceptance entails exact binding, complete coverage,
  defined false references and exclusion of every model. Prove uniqueness
  on both shipped wires. Check decoder refusal, missing ending and invalid
  reference via the same semantics. A changed table, stale key or flipped
  verdict must fail correspondence. Report axioms and distinguish finite
  executable agreement from universal source refinement.
* Build locked debug server at baseline. Repeat qualification cold_import
  with fresh JSON store, ordinary verify_workspace, traced Z3 and exact
  package obligation/run and payload checks. On a fresh import probe
  evidence_policy strict via verify_workspace and commit_workspace. Unknown
  field is an unavailable strict route, never proof of strict refusal.
  Check workspace unchanged on request rejection. Compare fault model
  existence with independent Z3 on each wire including all assertions.
* One deterministic roster, no sampling or exclusions. Limits 900 seconds
  per build, enumeration, Lean or service phase, 15 per direct solver.
  Preserve failures, disclose setup repairs and rerun affected phases.
  Any disagreement or incomplete enumeration defeats scoped agreement.
  No claim of general lowering, compiler, strict admission or other formats.
  Retain open criteria absent full correspondence and supported integration.
