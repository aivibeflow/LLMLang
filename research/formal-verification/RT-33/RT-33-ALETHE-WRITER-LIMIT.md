# RT-33 — The Alethe certificate writer cutoff in ordinary publication

- **Registry study** `smt-07-12-proof-checker`, c4.
- **Experiment** ALETHE-WRITER-LIMIT-01.
- **Baseline** `cb892961ffb18600f0ce3cfc7f08d733d96b3e1b`.
- **Evidence** Ordinary Toolchain publication and cold import, exact proof and query identities, independent checker and arithmetic observations.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and method

Does the ordinary local-run certificate writer change checked evidence,
retained package evidence or both when a valid proof reaches its exact
byte limit? The [external certificate cache replay](RT-33-SMT-EXTERNAL-CERTIFICATE-CACHE.md)
already established that one exact state construction proof can be
rechecked from a local artifact. The [first-commit deadline study](RT-33-VCG-STATE-CERTIFICATE-DEADLINE.md)
showed a separate consequence when a package lacks an applicable
portable receipt. This experiment isolates the writer's raw-byte cutoff
while preserving the proof steps, implementation and query.

The [preregistered protocol](ALETHE-WRITER-LIMIT-01/protocol.json)
reuses the previously produced 192-byte Alethe certificate for an
ordinary constructor that copies the U64 argument into `balance`. Its
state contract requires `balance ≥ 0`. The recorded solver query asks
whether a value in `[0, 2^64−1]` can produce a negative balance. The
scoped arithmetic fact is that the domain lower bound and the negated
postcondition cannot both hold. Appending a semicolon comment gives
three proof byte lengths. The script preserves every original proof
byte and independently captures Carcara's result on each exact padded
payload. The byte lengths refer to raw proof bytes before Base64
encoding.

~~~mermaid
flowchart LR
    A["One exact state constructor and generated query"] --> B["Local proof cache contains the exact padded proof"]
    B --> C["Ordinary Carcara replay"]
    C -->|valid| D{"Below 10,000 raw bytes?"}
    D -->|yes| E["Publish package with checked certificate"]
    D -->|no| F["Publish package without certificate"]
    E --> G["Cold package recheck"]
    F --> H["Cold fresh Z3 verification"]
    C -->|invalid for the separate signed scope| I["Fresh signed model and commit refusal"]
~~~

The two publication paths share the same checked local inference.
Their portable evidence differs. Every publication begins in an empty
catalog with the proof supplied only in the normal local artifact
cache under the exact query key. No producer runs in these
publication and cold verification steps. The fresh solver and the
configured real checker retain their ordinary roles.

## Results

| Source and raw proof bytes | Independent and ordinary Carcara | First ordinary commit and retained row | First cold verification |
| --- | --- | --- | --- |
| U64, 9,999 bytes | Both `valid`. One actual ordinary checker invocation. | `VERIFIED` with the exact portable certificate. | Rechecks the package proof and skips the selected fresh solver request. |
| U64, 10,000 bytes | Both `valid`. One actual ordinary checker invocation. | `VERIFIED` with no certificate field on the run. | Starts a fresh Z3 check and records no checked package proof. |
| U64, 10,001 bytes | Both `valid`. One actual ordinary checker invocation. | `VERIFIED` with no certificate field on the run. | Starts a fresh Z3 check and records no checked package proof. |
| I64, the same 10,000-byte payload | Both `invalid`. The independent checker reports that the nonnegative premise is absent. | `VerificationFailed`. The current ordinary source counterexample is `amount = balance = −1`. | No package is available. |

The positive cases retain the same stored implementation, state rule,
current query key and actual checker assertions. The three proof digests
differ because the comment length differs. All three ordinary commits
record one replay and leave the original local cache file unchanged.
The cold catalog for 9,999 proves applicability by matching the observed
run and obligation IDs to the published record and rechecking its bytes.
The longer cases read an ordinary verified run with no certificate to
recheck. Their fresh UNSAT results retain trusted solver status.

The signed case has the same initializer and a distinct signed source
type and query. Its direct solver process returns the smallest I64
value. The ordinary maintained route returns −1. Both values
independently satisfy the signed input domain and falsify the stated
source invariant after copying. The certificate's missing assumption
is distinct from the size boundary. Publication fails because the
current source has an actual counterexample.

## Exact adapter and trust boundary

| Layer | Exact scope and inference |
| --- | --- |
| Source, wire and scope | The maintained state encoder is held fixed. The runner reads the normalized stored constructor and selected record identity, reconstructs the exact wire from the source range and negated invariant, and requires the actual observer to capture that wire. The query identity includes the language version and component registry digest. |
| Checking and serialization | Pinned Carcara checks all four exact payload/query pairs in a separate invocation and through the normal adapter. The [writer](../../../draft/src/library/verification_certificate.rs) permits completed payload sizes in `1..10_000` for attaching a certificate to a local run. This writer boundary differs from the larger checker input ceiling in the [state certificate adapter](../../../draft/src/server/proof_certificates.rs). |
| Cold policy and TCB | The experiment trusts the pinned server and its profile selection, Carcara's Alethe parser and checker, host process/cache behavior, and Z3 for the live fallback. An independent integer-range calculation validates the exact reference relation and the two returned signed models. General compiler and checker soundness remain open. |

## Reproduction and next boundary

Use CPython 3.12.14, the pinned ordinary Toolchain built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Z3 4.13.3 and Carcara
1.2.0 on Linux x86-64. Keep the ordinary prepared Toolchain environment
including its existing library settings. The
[runner](ALETHE-WRITER-LIMIT-01/check.py) rebuilds the three byte forms
from the pinned prior receipt. Its
[machine receipt](ALETHE-WRITER-LIMIT-01/evidence.json) records the
exact base proof digest, payload digests, signed and unsigned assertions,
independent checker dispositions, artifacts, cold observations and
normalized source identities. The data are categorical. The workflow
and tables show the compared layers and observed results.

~~~sh
study=research/formal-verification/RT-33/ALETHE-WRITER-LIMIT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" \
    "$LLMLANG_SERVER" "$Z3" "$CARCARA" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
~~~

Both seeded runs reproduced exactly. The
[Stage 2 criterion](../../research-management/registry/stage-2.json)
remains open for integrated supported proof and model routes and an
ordinary strict checked-evidence policy. This test does not measure
checker resource exhaustion or the package reader's handling of
externally supplied larger proofs. A later test can compare portable
retention and fresh-solver absence under a maintained strict policy
that selects required checked evidence. Q1–Q4 support only the
declared subjects, byte boundary and refusal. Q5 preserves the
existing decisions. Hosted Mermaid rendering and separate human
review remain pending.
