# TYPED-INTEGRATION-01 prospective comparison

RT-33, smt-32-37-integration at `24d7c4f40ab8f71474a4c612d620f93cd7967720`.
Publish roster.py and this protocol on work-1098-smt-typed-integration-dec25
and verify its remote pin before measuring. No held-out selection.

* c3. Check capability and evidence negotiation, command round trips, cancellation and resource limits through the typed API and supported SMT-LIB profiles.
* c4. Compare cache reuse and parallel execution with fresh isolated runs under stale-context and race controls. Report coverage, disagreements, false admissions, costs and evidence levels against independent expectations.

Compare both typed calls and exact canonical QF_UF Boolean SMT-LIB text.
Admit seven declared constants x1 through x7, ordered nonempty clauses,
signed assumptions, unit push/pop, check-sat and check-sat-assuming,
complete value request on SAT and exit. Use an out-of-band typed envelope
for scope, engine, evidence, budget and cancellation. Reject wrong sort,
unknown symbol, stack underflow, unsupported command, changed source or
wire, unsupported profile and stronger evidence than available. A typed
session must dispatch signed rows directly to the existing compiled
SAT-INCREMENTAL-01 worker. Exercise text input to that route too.
Compare real incremental Z3 and cvc5 CLI sessions using the same profile.
Keep model and RUP validation separate from external solver status. Never
treat external UNSAT as an independently supplied proof. Require
round-trip equality, actual declared capabilities, an admitted exact byte
bound and refusal one byte below for both inputs. On cut issue an actual
targeted SIGUSR1 at the worker's mid-analysis gate, contrast wrong request
ID, require no admitted cancellation and recover on the same PID. For
both external tools compare one solver resource unit to unrestricted
execution. Require a genuine unresolved budget result with no reusable
answer and a successful fresh retry. Reject unsupported route combinations.

Run the full KINDS x ENGINES x ROUTES matrix. For each check compare
the explicit active originals and assumptions in a fresh process, plus
an independent 128-assignment oracle. Recheck every complete model,
each learned row by RUP and empty on session UNSAT, including cache hits.
Execute cold in parallel and repeat warm. Key on source, dependency,
job, revision, profile, ordered commands, assumptions, polarity, executable,
algorithm, checker and policy. Retain typed and text paths separately.
Measure wall times, cache counts, disagreement and false admission by
evidence level. Refuse stale and malformed cache artifacts even if a
plausible answer survives. Inject wrong context, changed model, missing
empty proof and solver-only promotion. Preserve active ledger snapshots.

For each backend and input route, run old base and replacement edit on
one job across a revision boundary with each completion order, for a
pending cold old result and a pending revalidated old hit. Include
unchanged-wire replacement alias as an independent stale control in both
orders. Require overlapping actual requests, ordered publication under
a revision transaction, rejection of old completion, exact current
receipt and successful subsequent hit. Simultaneously race two identical
cold writers and require one stored result. Compare each to isolated
answers. The edit removes a clause and permits a counterexample.
An old success attached to it, unsupported command dispatch, wrong proof
scope, cache escape from a rejected request, omitted pair, missing
interruption or unobserved required resource outcome defeats its gate.

Use Linux CPython 3.12, GCC 14 C++20 -O2, roster binary hashes. Build
60 s, each response 5 s, up to eight simultaneous processes, 300 s each
collection or audit. No timing threshold as evidence of speedup. Record
raw traces, errors and retries. No product change. Assess both tests
separately for this research interface. Explicitly leave unimplemented
maintained LLMLang surfaces and arbitrary profiles unmeasured. No
release admission under ADR-082 or ADR-083.
