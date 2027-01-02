# SAT-EXECUTABLE-01 additional executable controls

Before executing the runner, freeze the additional backjump checks for c2.
Use the registered two-clause pair in order on Fin 2, 0=x and 1=y. Resolve
clause 0 against clause 1 on positive y. With empty prefix and discarded
negative x and negative y, require the learned positive x to be asserted
and the re-solved model to pass the original checker. Reject a missing
index, wrong pivot polarity and a suffix lacking negative x. The theorem
must cover arbitrary valid chains and arbitrary retained prefixes.
Additional compile-time negative checks mutate the descent measure to a
constant, and replace exhaustive UNSAT checking by unconditional acceptance.
Each must fail at its corresponding obligation.

## Resolution stream extension

Before running the certificate extension, fix the independent refutation
of the registered four-clause formula. Resolve the positive-x pair on y,
prepend its deduplicated resolvent, resolve the negative-x pair on y,
then against the learned unit on negative x to derive the empty clause.
Reject a truncated stream, a stale index and the same proof on the SAT
pair. Require a kernel proof that every accepted stream refutes the
original database. This is an independent certificate, supplied separately
from DPLL. Repeat all runner controls and proof mutations on the final code.
