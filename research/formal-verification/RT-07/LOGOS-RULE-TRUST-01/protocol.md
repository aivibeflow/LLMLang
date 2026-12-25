# RT-07 LOGOS-RULE-TRUST-01

certificate-source-correspondence c4, SCW-34–41, baseline
5d2fe19c1433871d7af561740d404745362a355d. Does the original semantic
rule proof reproduce under its own pins, and what would each native
premise require of an independent reader? Keep the 4.36 binding result
separate. No product, acceptance policy, or hosted workflow changes.

* Prepare an isolated unmodified Logos cf18742973861b3718d04c5f25775448098ff474
  checkout, Lean 4.34.0 293d5d0c0c3f3dded4688b3ccd6a33939ac5102b and
  verification manifest including Mathlib 5ed2965256430c3649e86755f9576b54eca72435.
  Use the official cache for required Mathlib imports if available. Try
  scripts/build-all-cpc-rules.sh --batch-size 1 -j1, Cpc.ApiCorrect,
  TypePreservation.Nonvacuity and the maintained LOGOS-VERDICT-PROOF-01
  composition where dependencies permit. Record command, resource and
  artifact outcomes, repairs, exact progress and unresolved prerequisites.
  Budget one worker, actual cgroup resources, 1800 s for rule batches
  and 300 s per probe, stop on quota. No counting cached rule objects as
  fresh builds. Preserve incomplete outcomes and a resume command.
* From LOGOS-NATIVE-AXIOM-ORIGINS-01/origins.json.gz bind every archived
  native name to a source declaration, identify generated families,
  read the exact Lean implementation of native_decide and inspect actual
  axiom propositions and transitive constant dependencies for all available
  built origins. Attempt independent kernel reduction of concrete
  native-decided claims where possible, retaining resource failures.
  Compare independently to full names in LOGOS-VERDICT-PROOF-01. Refuse
  omitted, duplicated, reattributed, extra and altered dependency records.
  Separate source association from proof and recomputation from discharge.
* Compile the required source binding subset on 4.34 if possible. Test
  typed source vs query values for signed inputs -2..2 and both Booleans,
  both conditional branches, write/read, nested branches, scope and
  uninitialized reads. Probe wrong factor, split shared input, left/right
  swap, missing observation, altered initial sharing, nonlinear product,
  unknown sorts/operators, undeclared and duplicate symbols and malformed
  source. Recheck real CPC acceptance, mismatched assumptions and changed
  wire. Compare with independent concrete semantics and exact source roster.
  Exercise fail-closed build/audit commands locally. Publish results by
  SCW item with failures, versions and outstanding hosted CI separately.

A changed artifact or premise accepted as exact, counterexample to
semantic agreement, accepted malformed input under a claimed gate, or
a nonstandard axiom treated as justified by a local build falsifies the
corresponding claim. No upstream theorem is accepted under only propext,
Quot.sound and Classical.choice without actual evidence of that closure.
