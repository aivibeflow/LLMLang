# SMT-GRAPH-COVER-01 prospective protocol

RT-33 smt-20-31-theory-combination at ac4a5b4170b7c2a13bd58ad1311ccafa084020fd.

* c3. Define coverage and independently check procedures, models, proof rules and refusal cases for the remaining Boolean, numeric, equality, array, datatype, sequence and quantified profiles.
* c4. Validate shared equalities and consistency of combined models. Prevent unsupported or undecided combinations from satisfying a required obligation.

Publish this file and roster.py on work-1098-smt-combined-interface-dec25
and verify remote pin before collecting. No held-out selection. The
earlier exact join assumes complete keys and covers. Can traversal of
actual typed objects supply the whole interface, including two separate
uses of one child declaration and all observations of two total symbols?

Run all nine CASES using the ordinary Toolchain, reading the two structure
and two contract objects with their rule edges. Use the existing
SMT-SHARED-STATE-COMBINATION-01 helpers and the SMT-TYPED-RESOURCE-01
transparent Z3 launcher, changing the joint selector to eight named rules
and the limit to one only in limit. Retain operations, pins, typed rows,
wire, replies, witnesses, required verification and commit decisions.
Expect zero/one/two/distinct/reverse to admit, both bad paths to fail,
sort to fail authoring and limit to be unknown without publication.
Check witnesses and all named constraints against the ground semantics.
If the ordinary gate cannot express the extra theories, use only the
separate research gate below. No product changes or native proof claims.

For seven determinate well-typed graph instances, cross every STEPS and
MODES value. Derive left from embedded rules and right from outer rules,
then add the typed extensions in roster.py. Use the common finite carrier
of I64 values 0,1,2 justified by child bounds and outer fixes, Booleans,
three BV2 array cells and four Boolean results for BV2 function arguments.
Only shared names found by typed traversal are eligible. Expand the full
table for each shared symbol. Use deterministic order by full path and
numeric cell. Enumerate all 36,864 valuations per case, checking both
local covers, exact equality on every slot, full model intersection and
an exclusion certificate on failure. Compare with independent direct
evaluation over every assignment without invoking producer evaluation.
Cross-check the joint decision with fresh Z3. Require both polarities
checked against the exact case, typed source, assumptions, policy and
ordered query. Emit complete model when satisfiable. No SAT result from
a compatible projection alone or UNSAT from empty partial coverage.

On every slot test omission and interchange with a neighbor. Require
each omission to have a concrete false match on at least one pair of
local covers. Reject swapped source/assumption, stale revision, changed
polarity, altered model, incomplete exclusion or local cover, unknown,
unsupported theory, missing finite domain, and short budget even if
plausible evidence is supplied. Require an exact-bound success. Add
independent corrupted-trace controls. Keep unexpected results and costs.
Both global tests stay open for missing family or required native gates.

Use CPython 3.12, Z3 4.13.3, GCC host, Cargo locked offline dev build
with debug info disabled. Budget 300 s for build and ordinary runs,
10 s per fresh solver, 600 s per finite collection and audit. No solver
cutoff or missing cover may count as evidence of impossibility.
