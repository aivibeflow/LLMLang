# RT-33 — F16 widening, signed zero and public claim scope

- **Registry study** backend-claim-correspondence, c3 and c4.
- **Experiment** F16-ZERO-CLAIM-BOUNDARY-01.
- **Baseline** ad8b3581c1f4bf499921d878af320ab6bb0d26ca.
- **Evidence** Ordinary Toolchain source and claims, exact backend requests, linked verification roles, required publication, and independently checked native Rust-ABI outputs.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and fixture

Can an ordinary exact F16 → F64 verification distinguish the two signed zeros and keep a provider's proven input restriction when the public interface changes? The [preregistration](F16-ZERO-CLAIM-BOUNDARY-01/protocol.json) at 4255e137 uses the [maintained widening fixture](../../../draft/build/server/tests/f16_widening_target.py). That fixture compares native output to the current native decoder. This follow-up uses a separately derived oracle for every returned bit pattern, preserves the actual queries and selected proof roles, and changes the provided and public input domains independently. Earlier [F64 bridge evidence](RT-33-F64-NATIVE-BRIDGE.md) links a different float profile to a native integer ABI.

The ordinary reference takes a binary16 value and returns the corresponding binary64 value. The contract requires exact finite values with matching sign, the matching signed infinity and a canonical quiet NaN with the input sign. The [exact stored body and predicate inputs](F16-ZERO-CLAIM-BOUNDARY-01/subjects.json) isolate one change to the widened word for negative zero. Mathematical equality still compares the changed zero to zero, while the sign of that widening changes. The narrow provider excludes exactly input bits 0x8000. The broadened public control keeps that provider and body fixed and removes the input restriction only from the selected interface.

~~~mermaid
flowchart LR
    S["Stored typed F16 body and provided/public claims"] --> B["Body conformance"]
    S --> X["Public refinement"]
    B --> Z["Exact ordinary floating Z3 requests"]
    X --> Z
    Z --> P["Required publication gate"]
    P --> R["O0 and O3 native Rust-ABI executions"]
    O["Independent binary16 to binary64 word oracle"] --> R
    O --> W["Signed-zero witness check"]
    Z --> W
~~~

## Ordinary results and exact backend comparison

| Ordinary subject | Body conformance | Public refinement | Required publication |
| --- | --- | --- | --- |
| Reference | Verified | Verified | Published |
| Changed output for negative zero | Rejected with input 0x8000 and output word 0x0000000000000000 | Verified | Refused |
| Changed body restricted to inputs other than negative zero | Verified | Verified | Published |
| Same restricted body, broadened public input | Verified | Rejected with input 0x8000 | Refused |

The [seed 37](F16-ZERO-CLAIM-BOUNDARY-01/raw-37.json) and [seed 91](F16-ZERO-CLAIM-BOUNDARY-01/raw-91.json) receipts preserve the actual stored source, typed signature, both claims and rule identities, verification rows and context hashes, solver requests, and exact artifact and export identities. The first two body queries are byte-identical between the restricted and broadened subjects after transport-timeout normalization. Their body implementation hashes also match. The body obligation and verification context hashes differ. The public proof context and interface identity change, and the ordinary required gate does not substitute the narrower provider's result for the broadened public claim.

Each preview issues five checks. The audit freshly replays all 20 inputs and distinguishes the general domain checks from the final witness replay. The broadened replay replaces input v0 with the observed constant 0x8000 and checks the failed precondition. The [audit](F16-ZERO-CLAIM-BOUNDARY-01/audit.py) also grounds each selected body violation query at 25 boundary words, and grounds the specialized broadened-public precondition query at those same words. The failing query in each negative case is UNSAT when negative zero is excluded. This identifies the only input involved in each captured failure, independently of the ordinary reported witness. It is a scoped trusted-solver reconstruction. The ordinary runs carry no checked certificate.

## Native bit identity and evidence limits

The independent oracle splits the binary16 word into sign, exponent and fraction. For normals it changes the exponent bias and shifts the fraction by 42 bits. For subnormals it finds the highest set fraction bit, adjusts the exponent and shifts the residual significand. Zero, infinity and canonical quiet NaN have explicit signed bit patterns. It compares raw little-endian binary64 words after the compiled Rust-ABI call. Each optimization level of the broad reference returns 65,536 correctly matching words. Each optimization level of the restricted publication returns 65,535 matching words. The restricted harness skips 0x8000 under its actual provider precondition. No failed candidate was built or executed.

Each seed has 262,142 compared runtime outputs across its four ordinary builds. The four compressed streams are preserved with the [fixture](F16-ZERO-CLAIM-BOUNDARY-01/), and output bytes match across optimization levels for each domain and across both seeds. Whole-archive and snapshot hashes differ across seeds and are kept in the raw receipts. Their causes were outside this measurement. The audit separately binds observed outputs and artifact fingerprints. It does not retain the complete Rust archives or establish a trusted translation theorem through the compiler. The [cross-seed comparison](F16-ZERO-CLAIM-BOUNDARY-01/compare.py) excludes only the fresh snapshot and archive digests and the dependent raw-receipt digest.

## Reproduction and remaining work

Use Python 3.12.14, the prepared server from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1, Z3 4.13.3 and Rust 1.85.1 on Linux x86-64. Set LLMLANG_SERVER, Z3 and RUSTC to the exact cached executable paths. The runner compares the relevant source and tool fingerprints to their pinned copies.

~~~sh
study=/path/to/F16-ZERO-CLAIM-BOUNDARY-01
out=$(mktemp -d)
for seed in 37 91; do
    mkdir "$out/$seed"
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" "$RUSTC" "$out/$seed" > "$out/raw-$seed.json"
    PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$out/raw-$seed.json" "$Z3" "$out/$seed" > "$out/audit-$seed.json"
    python3 -B "$study/compare.py" "$out/raw-$seed.json" "$out/audit-$seed.json" "$study/raw-$seed.json" "$study/audit-$seed.json"
done
~~~

[c3 and c4](../../research-management/registry/stage-1.json) remain open for additional production routes and renderer or verifier changes. This experiment gives an exact ordinary source, claim, query, artifact and gate trace for one signed-zero boundary and a separate field-level public scope control. It does not qualify generalized renderer or proof reuse or establish independent proof admission.
