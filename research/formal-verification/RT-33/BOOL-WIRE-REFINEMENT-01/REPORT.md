# RT-33 — Exact Boolean wire and witness languages

**Study** `smt-07-12-proof-checker`, c3 and c4 open. Experiment
BOOL-WIRE-REFINEMENT-01. [Protocol](protocol.md) published and read back at
`f2723c98b265d5a22fe8602300790eb48df32e5d` before observations.
Inputs at `c11c5b8a43ce6a108a4170ce0009a1e96205901a`. No production or
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) decision change.

## c3 — From text to the entire accepted set

[Conformance](../RT-33-BOOL-DECODER-CONFORMANCE.md) sampled malformed
queries and proofs. [Qualification](../RT-33-SMT-BOOLEAN-ARTIFACT-QUALIFICATION.md)
imported typed formulas into Lean. Here the input to Lean is the actual
wire, and the comparison is equality of the accepted sets for the two
shipped keys at their exact lengths. Any extra acceptance, missing
acceptance, changed assertion value or incomplete census falsifies agreement.

[Wire.lean](Wire.lean) tokenizes ASCII, stacks nested forms and interprets
them as functions on declaration-order bit assignments. It enforces
8,192 ASCII characters, eight distinct variables, 1–256 assertions and
term depths 0 through 64. Each table row is one valuation, each column
one assertion in input order. A model is an all-true row. The independent
[audit](audit.py) builds kernel obligations from all 19 [raw observations](raw.json).
It reconstructs exact trailing spaces by replication and recomputes each
key from format, language version, component registry digest and wire.
It checks the package subjects separately against the retained identifiers.

| Wire | True rows (zero-based) | Stock checker | Lean conclusion |
| --- | --- | --- | --- |
| first | none | Only 00 00 in 65,536 suffixes | Exactly key followed by two zeros |
| zip | none | Only 00 00 00 00 in 4,294,967,296 suffixes | Exactly key followed by four zeros |
| zip wrong order | 0, 1, 2, 3 | Zero vector refused | Every payload refused |
| zip missing pair | 3 | Zero vector refused | Every payload refused |
| first drop and continue, separately | 1 each | Both zero vectors refused | Every payload refused |

The [probe](probe.rs) includes verbatim stock Term and Query definitions
and both parser constants from [the checker](../../../../draft/src/server/boolean_certificates.rs).
It calls Query::check for every little-endian suffix in the stated ranges.
For each subject the raw result is the table, supplied verdict, census
size and complete positive list. Null denotes parser refusal. No census
was run on the other 17 inputs. The compiler, loop and recording of
negatives as the complement of positives are trusted. The counts refer
to source-level iterations, with no claim about optimized instruction counts.

The other 13 observations reuse the complete O0 input roster from
[conformance](../BOOL-DECODER-CONFORMANCE-01/raw.json) with real keys.
Both decoders refuse the malformed delimiter, missing close, undeclared
name, ninth variable and 8,193-byte input. Both checks accept the
reference, eight-variable and 8,192-byte cases. Both refuse an invalid
index, wrong existing index, omitted final witness, trailing byte and
satisfiable control. No textual terminator exists in this format.

Theorem `sound` derives successful decode, exact prefix and length, and
a defined false reference in every row for arbitrary natural-number
payloads, covering all byte lists. `outside` and `malformed` give input
guard and failed-decode refusal. The generated `shipped0` and `shipped1`
specialize `unique` to the exact decoded tables and keys. The generated
model theorems specialize `countermodel` to a satisfying row for each
fault even with a fresh key. Z3 independently reports UNSAT on both
originals and SAT on all four faults. The [axiom log](axioms.txt) lists
propext, Classical.choice and Quot.sound. Reduction uses decide +kernel.
[Negative controls](controls.py) detect omission, duplication, changed
subject, stale key and incomplete count before reduction. Lean rejects
the altered table and flipped verdict with inputs held fixed.

## c4 — Ordinary entry point

[Service observations](service.json) retain both exact body obligations,
implementations, contexts, manifests, wires and run IDs. The locked debug
server imported the shipped packages into a cold JSON store. Ordinary
verify_workspace rechecked both original payloads as package evidence,
with neither wire sent to Z3 and 21 direct solver requests overall.
On a separate fresh import both verify_workspace and commit_workspace
returned InvalidArguments for unknown field evidence_policy set to strict,
leaving the workspace unchanged. This tests request availability only.
The [dispatch](../../../../draft/src/server/sequence_proof.rs) allows
solver fallback. These Boolean faults are detached source-derived wires,
with all assertions included and no separate assumption stack. No
ordinary strict model admission or stale-evidence refusal was observed.

## Reproduction and limits

Linux x86-64, Python 3.12.14, rustc 1.85.1 O3 for the probe, Lean
4.36.0 and Z3 4.13.3. Use the repository server environment including
Boogie, Z3 and Lean on PATH. Commands run at repository root.

~~~sh
d=research/formal-verification/RT-33/BOOL-WIRE-REFINEMENT-01
timeout 900 cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
out=$(mktemp -d)
timeout 900 python3 -B "$d/run.py" "$out" draft/build/server/target/debug/llmlang-server "$(command -v z3)"
python3 -B "$d/audit.py" "$out"
python3 -B "$d/controls.py"
~~~

The initial launch preceded completion of the server link and failed
with FileNotFoundError before observations. The full rerun and clean
checkout repeat at `fee77f28c8bb6e89a00b3c69099b79d7d1909bce` used the
same binary. Raw data matched byte for byte. Only temporary Z3 wrapper
paths and their file digests differed in the [repeat](repeat-service.json).
The final additional outside-guard lemma changes no observation.

This establishes finite executable agreement with a kernel-checked
decision on exact wires. It trusts Rust, its libraries, the extraction
and audit scripts, package loading, digest computation and current
lowering. Lean does not prove the Rust parser, actual loop, resource
consumption, full source translation or LLMLang LRAT implementation.
Next for c3, validate a semantics-preserving extraction of the actual
parser and checker across arbitrary inputs, including allocation limits.
For c4, when strict selection is supported, present stale source, changed
assumptions, wrong polarity and unsupported formats through ordinary
publication and verify refusal without solver fallback on both routes.
