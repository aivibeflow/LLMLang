# Counterexamples for ordinary integer forwarding

The [earlier scalar slots check](implementation-080-scalar-slots.md) found
a real failing modular body check with an unconfirmed imported outcome.
Source replay could only invoke local bodies. An interface declaration has
no such body. The separate d92e4f5061092ee7294150dff345fc0bb234b363 change
retains interface and required contract pins for one I32 precondition path.
It does not cover these multi-input preconditions or postconditions.
No scheduling dependency or merge was needed.

## Replay boundary

Only a failed scalar body check can reach this extension. For a single
returned public call with at least two forwarded fixed-width integer inputs,
the replay requires explicit in-range model arguments and the existing
checked caller entry assumptions. It rederives the retained declaration
from the current interface, signature, contract rules and language context.
The interpreter must reach that exact bodyless alias and identity with the
expected typed slots. The report also checks the slot order against the
original AST and links the failure to the independent dependency gate's
current target contexts. This join is diagnostic only.

A precondition witness must violate the required precondition. An outcome
witness must satisfy it. For an explicit equality between result and an
input, replay derives a candidate successful value from the forwarded
input, checks its result range, checks every public guarantee, and requires
a violation of the caller's provided contract. It reports
`confirmed-contract` with `contract_outcome`. It cannot claim an observed
provider result. The selected implementation and any stronger guarantees
remain outside the caller proof. No new solver, positive verdict, cache
eligibility, deadline, or proof query was introduced.

## Focused evidence

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- --include-ignored boogie_report:: scalar_replay:: provider_admission::forwarded_i32
server=draft/build/server/target/debug/llmlang-server
python -B draft/build/server/tests/unified_scalar_slots_e2e.py "$server" /tmp/signed-slots
python -B draft/build/server/tests/unified_forwarded_model_e2e.py "$server" /tmp/unsigned-model
```

Use fresh work paths. On both File and SQLite the imported signed false
result changed from UNKNOWN to REJECTED with a contract witness. The direct
failure retained its confirmed source counterexample. All 15 positive
obligation IDs and 30 fresh rows matched across stores under toolchain
`fd10fde75f18bbd2072d2e52972bd89416388a75e21e20b778409b63855e8cb1`.
Cross-store Git recovery retained source digest
`0870233ecfc4e192050be738bf729c55bbc7ef091fd2076780dcf691f070367b`.
Native boundary observations remain unchecked.

For U32 the retained public pick(x,y) requires x > y and promises result == x.
The caller forwards (y,x). At (0,1) the call receives (1,0), so the required
contract admits 1 and the caller's false claim of 0 fails. At (0,0) an
unguarded caller violates the precondition. A compatible replacement with
a different body preserved the public alias
`interface_efffe6930d1482fda7d536fe510d11ce6709315ac3e7d7a7c1a7166eb44a3abc`.
Both stores changed the selected provider context from
`13740ebcbc748af6756b9db8e748caacc47f6a8ac87ce8ae6745976e4c38937f`
to `40443db803a1ec87a7c563f54677e7524b148a58e5d2b7c258349189d06072a5`.
The true caller repinned and reopened. Stale build inputs and swapped
operands were refused. A weaker public lower bound without an explicit
projection remains UNKNOWN and refused even when the implementation
happens to return the desired input.

Four focused Rust tests passed including the pinned Boogie and Z3 provider
test. Unit controls include stale and altered declarations, changed interface
fields, duplicate or absent inputs, the U32 upper bound and overflow.
Both stores also rejected a forged retained guarantee before running the
caller checks. The prior managed-stdio history discrepancy is unchanged.
