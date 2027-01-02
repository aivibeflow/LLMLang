# RT-33 joint valuation checks · Development prototype

The [validator](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/joint_model.py)
at [e5ed13c1](https://github.com/aivibeflow/LLMLang/commit/e5ed13c17d3345a42ccc67c3521dbf68a2b651b9)
reconstructs the [v3 inspection](COMMON-BYTE-TERMS-PROTOTYPE.md) from the
pinned archive, case and role. It requires identical query and binding
bytes and a complete typed assignment. A witness means that the same
assignment satisfies every premise and makes the violation true.
A non-witness says nothing about other assignments. Missing, invalid,
unsupported, mismatched and failed-premise outcomes cannot yield a witness.

For the supported prefix body, reads at the bound index use arrays
independent of that index. Ordered stores determine the final overrides.
Away from those keys each read has its default value. Comparing an integer
read with the index can also change truth at that default integer. The
checker tests exceptions inside the half-open range and one remaining
index if any, since the supported Boolean combinations are constant
elsewhere. It refuses other index dependencies. The bound variable is
local to the body. Integer arithmetic does not wrap.

The [development controls](../../PROTOTYPES/DEPENDENCY-GRAPH-01/tests/test_joint_model.py)
explicitly extend one retained grounding per case to total arrays. For
both roles the selected input gave a witness for wrong position and wrong
comparison, and a non-witness for the reference and skipped byte.
The 52 focused tests listed in the implementation commit passed, including
seven joint checks. No solver ran. These assignments do not establish
solver provenance, live source correspondence, proof or admission.
The next prerequisite is an actual solver model bound to a live inspection.
This [study](../../research-management/registry/stage-2.json) reference
leaves `smt-20-31-theory-combination` c3 and c4 open.
