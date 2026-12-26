# BOOLEAN-ROWS-01 — Boolean certificate replay

Development artifact for [PLAN §2.3](../../../../PLAN.md) and
`certificate-source-correspondence/c4`. The [profile replay](../RT-07-PROFILE-REPLAY.md)
traced actual first-event and zip package history and malformed evidence. Those
cases leave open whether **every** accepted byte sequence refutes every parsed
valuation. The [Logos audit](../RT-07-LOGOS-RULE-TRUST.md) found 2,118 native
premises for the archived verdict. That research path and the separate
Alethe/Carcara profile are outside this Boolean theorem. SCW-34–41 remain open.

## Consumer and claim

The arrows below follow the ordinary history hit for eligible body checks.
A failed replay returns false before annotation. A fresh solver check can
still establish the obligation.

```mermaid
flowchart LR
  H["sequence_proof::solve and scoped history"] --> R["boolean_certificates::replay"]
  R --> P["Query::parse and Query::check"]
  P --> C["boolean_rows::check_rows"]
  C --> E["Term::value on a selected assertion"]
  E --> C
  C -->|complete refutation| A["annotate and history.certificate_hit"]
```

[Query::check](../../../../draft/src/server/boolean_certificates.rs) passes the
actual assertion vector through a callback. [The production loop](../../../../draft/src/server/boolean_rows.rs)
is shared by replay, generation, cache checks, event evidence and Boolean
sessions. The existing digest routine emits 64 ASCII hex bytes. The new gate
also rejects non-64-byte keys supplied directly, including an empty prefix.
The payload format and the parser's existing maximum of eight variables and
256 assertions are unchanged.

[prove.py](prove.py) reads that Rust module. Three unique anchors admit ghost
parameters, a named result, contracts and loop annotations. The executable
statements are left intact. The proof quantifies over an evaluator that is
callable for each legal row and assertion and whose returned values agree
with a fixed Boolean function. Given those premises, the result is true iff

* the key has 64 bytes, and both counts lie in 1 through 256,
* the payload contains precisely the key and one byte per row, and
* each byte selects an existing assertion false at that row.

A separate postcondition excludes any row satisfying all assertions. The
prefix invariant establishes byte equality, and the second loop extends the
refutation through every preceding row. This uses constant auxiliary space.
Verus checks indexing and arithmetic on this path. No additional verifier is
required to build the server.

The theorem is conditional on the evaluator contract. The parser, enumeration
of all assignments by the parsed count, Term::value, digest generation,
history scoping and source lowering are outside the proof. The server test
exercises their parser/checker interface with manually derived witnesses,
including implication direction and a wrong-arity input with its own digest.
That test does not establish the upstream premises or exercise a cold package.
The trusted tools include the annotation step, Verus, its standard library
and Z3. Rust compilation, linked binaries and execution remain unproved.
No admission policy, solver dependency, CI workflow or registry verdict changes.

## Local development checks

From the repository root with the matching Verus distribution and Rust
toolchain (Verus 0.2026.12.20.7c69201 and Rust 1.100.1), set VERUS to the executable path.

```sh
python3 research/formal-verification/RT-07/BOOLEAN-ROWS-01/prove.py "$VERUS"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib boolean_certificates::
```
