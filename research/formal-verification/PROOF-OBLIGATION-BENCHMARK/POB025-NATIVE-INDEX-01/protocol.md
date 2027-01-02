# POB025-NATIVE-INDEX-01 · Signed index obligations before redirection

**Study** [contract-corpus-routing](../../../research-management/registry/stage-1.json),
criterion c3. Compare generated obligations and chosen backend routes with
independently specified expectations for the benchmark cases.

**Status** Prospective diagnostic route. Base bc62069edbe0a8f9173fd33d7e16506001074dfc.
No language change, approval, solver migration or formal evidence admission.
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
retain the ordinary verification gates. The [full roster](../C3-FULL-ROSTER-01/REPORT.md)
found no assertion for either [POB-025](../cases/POB-025.json) role.
The [detached proof](../POB025-DIRECT-SOURCE-MODEL.md) uses a different
return representation. Here the server itself derives two finite checks
from the packed I64 subjects in the original workspace. No other matrix
case is rerun.

## Boundary and mechanism

The [planner](../../../../draft/src/server/lib.rs) tries existing backends
first. For a body with no modeled primitive dependencies in the unsupported
fallback, the [native diagnostic](../../../../draft/src/server/bounded_index.rs)
requires the exact provided contract, three rules with no check boundary,
ordinary safe signature, intrinsic slice length and complete source form.
It records implementation, contract and rule hashes on the existing
body-conformance refusal. The public refinement, unsupported history and
commit refusal must remain. A missing diagnostic is never a pass.

~~~mermaid
flowchart TD
 A[Resolved body and contract] --> B{Closed signed fragment}
 B -->|No| U[Ordinary unsupported result]
 B -->|Yes| C[Enumerate admitted length and request]
 C --> D[Evaluate checked signed expression]
 D --> E[O1 computed index in range]
 E -->|No| F[Redirect to minus two]
 E -->|Yes| G[Read selected byte and pack slot]
 F --> H[O2 requested slot and packed result with O1 dependency]
 G --> H
 H --> U
~~~

The recognizer accepts the exact guard and load template with names
bytes, i, length, index and value. Caps 1 through 8 bound the state
space to at most 36 admitted pairs per body. Only the signed index
expression varies within this template. Parse up to 128 ASCII bytes
into request, cast length, unsuffixed nonnegative integer, parenthesis
and binary signed addition/subtraction nodes. Unsupported syntax, unsafe
context, arithmetic overflow or changed guards yield no diagnostic.
This conservative approach misses equivalent rewrites. General lowering
would require a larger correspondence argument and checked evidence.

For admitted i, evaluate the signed term before applying the second
guard. A physical load alone would hide the redirected case. The fixed
success expression packs 256 × slot + byte. Distinct nonnegative slots
have disjoint possible result intervals for all U8 values. Equal slots
read the same byte. A redirect returns −2, outside all those intervals.
The bound keeps packing within I64. Thus the selection test requires
O1 and slot equality. Cases record the loaded slot or null and the
constant part of each result. No claim about unchecked callers, arbitrary
sequences, native code generation or proof of this recognizer follows.

## Frozen inputs and independent checks

Pin [bodies](../POB-025-TYPED-INDEX-WITNESSES-01/bodies.json) and
[ordinary authoring helper](../POB-025-TYPED-INDEX-WITNESSES-01/check.py)
at the base above, directory tree c881582249296c928d1d665a2e7d2d97138b6f9f.
Use the same three typed rules and exactly direct_reference,
direct_alternative, direct_shifted in that order, one disposable MCP
daemon per package. The [probe](probe.py) captures applied identities,
readback, verification and publication replies. The [checker](check.py)
derives the expected index as request, request and successor respectively,
independently of the server expression evaluator. For each admitted
length 1–3 and request it evaluates packed equality with 256 shared
byte values for the same slot or all 65,536 byte pairs for distinct
valid slots. For redirection it compares −2 to all requested bytes.
Length zero and requests outside admission generate no required check.

|Body|O1 holds|O2 holds|Required disposition|
|---|---:|---:|---|
|Reference|6/6|6/6|Both bounded checks true|
|Length minus remaining distance|6/6|6/6|Both bounded checks true|
|Shifted|3/6|0/6|Three redirects and three distinct valid slots|

Reject missing, extra, duplicated or reordered subjects, incorrect
binary, request revision, implementation, source, rules, dependent
check, slot, verdict or successful publication. Mutate the verdict,
dependency and loaded slot in both report copies. Identical copies
alone cannot validate the claim. The checker trusts MCP readback,
fixture mapping, SPG identities and the local build environment. It
does not certify the compiler, authenticate recorded messages or
independently prove front-end resolution.

## Reproduction and stopping

Use a clean checkout, Linux x86-64, Python 3.12, Rust 1.85.1 and locked
server dependencies. Preserve compiler, input and binary identities.
Build with Cargo or relink server library and binary against the
identical already-built dependency artifacts using Rust 1.85.1,
recording commands, source/lockfile equality and dependency hashes.
For the second route, use
`python3 -B "$D/relink.py" "$CARGO_TARGET_DIR/debug" "$NEW_DIRECTORY"`
and select `$NEW_DIRECTORY/llmlang_server`. This assumes a trusted
matching debug target with a single Cargo fingerprint for each server
crate, a pinned SPG dependency and the same lockfile. The helper records
the direct dependency identities. Do not share writable build outputs. The development command uses cap
two and separate arithmetic and unsupported controls only.

~~~sh
D=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-NATIVE-INDEX-01
cargo build --locked --manifest-path draft/build/server/Cargo.toml
SERVER=draft/build/server/target/debug/llmlang-server
python3 -B "$D/probe.py" dev "$SERVER"
~~~

Only after independent confirmation of the exact published protocol
commit and clean server source identity, run each command once.

~~~sh
timeout 180 python3 -B "$D/probe.py" registered "$SERVER" > observations.jsonl
timeout 60 python3 -B "$D/check.py" observations.jsonl "$SERVER" > controls.txt
~~~

Allow 30 minutes for build and provenance preparation. Preserve stdout,
stderr, timings, commands, versions, SHA-256 and exits including failures.
Stop on error, timeout or checker disagreement. Record amendments before
any repeat. No external solver result is required for this native finite
diagnostic. A passing diagnostic remains insufficient for admission.
Keep c3 open for supported verification, public refinement, broader
coverage and the independent POB-006 lifecycle obligation.
