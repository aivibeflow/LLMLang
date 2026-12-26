# Completion views at local pair dispatch

At `bb77a8b01cfec43b1f6675f5eae3c56d69b6186a` the hosted verifier gave a
worker borrowing its own cancellation control the same normal result
set as an arbitrary caller. With a zero-deadline wait the worker could
apparently fail to obtain a view of its own admitted slot. The baseline
returned `UNSUPPORTED` for both body and public driver checks with
possible exits 0, 4 and 9. Exit 9 required an unavailable view.

## Scope and proof

The existing local driver can introduce controls, move a cold computation
through bindings and submit it exactly once to a synchronous pair runner.
The selected runner checks distinct unused controls and attaches both
slots before driving either computation. Publication follows frame and
local destruction, context release and result storage. A successful
non-tail site leaves both controls terminal even for a cancelled outcome.
The canonical ownership pass preserves the identity of a captured borrow
through moves and requires all cold values to be accounted for.

The driver now restricts observations to the actual captured control at
each site. The worker still verifies independently for arbitrary input.
For the new test, -1 means no view, 0 means timeout and 7 means a ready
observation. These are ordinary LLMLang return literals.

| Borrow at a successful admission | Possible normal probe results |
| --- | --- |
| Own slot | 0 |
| Other slot in this pair | 0, 7 |
| Separate unattached local control | -1 |
| Worker checked without a driver | -1, 0, 7 |

A pending or requested slot cannot become the worker's own terminal
slot before it returns. A different admitted slot can publish while the
worker runs. A separate local control can be pre-cancelled but the
synchronous driver cannot attach it until the current pair settles.
Previously settled controls retain the existing terminal-only analysis.
Two workers cannot each require the other's publication before returning.
The driver still permits non-admission and mismatch. No proof assumes
progress or treats a timeout or a cancellation request as completion.

The checker replays each selected caller's typed references and compares
the complete caller, primitive, required contract and signature set
against actual call edges. Existing exact Linux x86-64 provider, runtime,
protocol, obligation and verification-context checks remain in force.
Each slot's capture kind and conditional results enter the existing
completion job and receipt comparison. No new language or cache profile
is needed. The runtime and its reviewed digest are unchanged.

## Reproduction

Run in `draft/build/server` on Linux with the repository toolchain.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
export PYTHONPATH=tests:.
for suite in unified_completion_capture unified_retained_completion unified_completion_contracts affine_submission affine_cleanup
do
    python3 -B tests/${suite}_e2e.py target/debug/llmlang-server || exit 1
done
cargo test --locked --features unified-conformance --lib -- completion:: completion_protocol:: concurrency_checks:: native::scheduling::
```

The new MCP fixture published VersionHash
`f7256c829c04372977f46ff84a1610cdeb2353f3bbe422a5eaf4f150b6ea941a`
on File and SQLite. It verifies the three drivers with possible exits
0 and 4. Both stores matched all 16 checks after clean import. Changing
a provider under the same public contract restored the possibility of
exit 9 and prevented commit. Changing the detached capture in one receipt
and recomputing its integrity hash gave 15/16 reuses, then 16/16 on
restart after exact repair. The retained-control regression recovered
12/14 after two mutations and 14/14 on restart. The existing waits and
wait_results suites replayed 17/17 and 26/26 checks respectively. Their
independent Z3 control checked nine unsatisfiable properties and six
satisfiable mutations. Twelve native protocol tests passed at each of
O0 and O3.
The 19 focused Rust tests passed, including mutations of admission
validation, attachment order, slot identity and control order.

The existing affine submission and cleanup tests replayed on both stores
with 38 submission refusals and 22 cleanup refusals per store, plus
the imported nested blocking controls. The cooperative worker has known
mask 6 and the pair driver has mask 16. The delegated operation retains
its own scheduling context. Linux native probes ran with optimization
disabled and enabled. No heavy scheduling scenarios were rerun.

## Limits

ADR-052 ownership, ADR-053 terminal settlement and ADR-070 inline
restrictions remain applicable. This result covers borrowed readiness
and pair-owned outcomes in the closed typed local grammar. It introduces
no result-taking operation on a Completion view, general shared or
unique Future access, destination-aware WaitForFast, or inference of
cancellation success. A cancelled waiter has no normal return in this
model. Hosted providers remain ASSUMED, the overall report remains
PARTIALLY_VERIFIED and native Linux observations are unchecked. Existing
stackful, movable and offload gates remain separate. Public scheduling
bounds, foreign annotations and ADR-071 heavy scheduling are unchanged.
