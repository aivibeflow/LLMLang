# RT-33 — Ordinary first-byte verification with arrays and bit-vectors

- **Registry study** `smt-20-31-theory-combination`, c3 and c4.
- **Experiment** SMT-FIRST-BYTE-COMBINATION-01.
- **Baseline** `5ea41b84eb935eda46ec55804948314c5e7487cc`.
- **Evidence** Ordinary Toolchain authoring, exact query observation, independent bounded typed interpretation and solver replay.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and source profile

Does the ordinary `first_byte(bytes, needle)` verifier preserve
the shared integer index when it reads an array of bytes, records an
observed index and constrains its scanned prefix? The earlier
[ordered array frame study](RT-33-SMT-ARRAY-HEADER-FRAME.md)
joins arithmetic and array lemmas on an authored mathematical
fixture. This experiment observes the actual maintained Toolchain
sequence route. It extends the [existing first-byte rejection fixture](../../../draft/build/server/tests/owned_c_string_target.py)
with exact source/query attribution and independent validation of
mixed sorts and check outcomes.

The maintained source scans a `ByteSlice` from index zero and
returns the first matching position as `Some(index)`. It returns
`None` if the scan ends. The [preregistered protocol](SMT-FIRST-BYTE-COMBINATION-01/protocol.json)
compares the reference with a reversed comparison, an increased
returned index, a two-step advance and a same-value expression
`needle + 0u8` outside the admitted encoder shape. Adding exactly
zero preserves every possible U8 input and does not overflow.
The [exact fixture bodies](SMT-FIRST-BYTE-COMBINATION-01/bodies.json)
and ordinary source records retain the exact checked code.

~~~mermaid
flowchart LR
    B["Stored first-byte body and contract"] --> S["Sequence proof selection"]
    S -->|supported| W["Int state and arrays of BV8 and Int"]
    W --> V["Actual Z3 violation check and ordinary commit"]
    S -->|unsupported| F["Required commit refused before mixed-query emission"]
    B --> O["Independent finite source steps"]
    W --> I["Independent typed interpretation of exact assertions"]
    O --> C["Compare shared address and byte identity per row"]
    I --> C
~~~

The actual query keeps `len`, `cursor` and `calls` as
mathematical integers with the declared Usize maximum. It reads
`bytes` as an `Array Int (_ BitVec 8)` and compares the selected
byte to a needle of width eight. The separate `indices` array has
integer indices and contents. When the renderer records a
read, it updates that array at the call index with the address
the source read. The maintained prefix invariant connects
`calls` and `cursor`. Its universal `j` guard restricts
the required past observations to `0 ≤ j < count`. These are the
specific shared addresses whose arithmetic and array interpretations
must agree in this fixture.

## Tests and results

| c3/c4 check | Falsifying outcome | Measured result | Evidence boundary |
| --- | --- | --- | --- |
| Ordinary source, selected route and exact solver disposition | Reference refuses, any known fault publishes, or status diverges when replaying the exact assertion set. | The reference publishes, with `VERIFIED` body and refinement roles. The reversed comparison, shifted return and skipped index report `UNKNOWN` with countermodel reason and return `VerificationFailed`. Detached Z3 replays the exact mixed queries as one UNSAT and three SAT. | Ordinary required sequence route. No independent certificate is admitted. The detached SAT labels and the ordinary rejection classification are preserved separately. |
| Independent finite typed interpretation | Any exact reachable-prefix source step disagrees with the encoded violation, or a selected byte loses BV8 sort. | All 300 rows agree. The reference has zero violations. Reversing the comparison yields 54, shifting the return yields 18 and advancing by two yields 36. | There are 75 bounded head assignments per candidate. This compares local step observations and quantifier guards, with no compiled target trace or general translation proof. |
| Ordinary unsupported variant | An expression outside the supported profile is silently treated as proved. | The authored `needle + 0u8` variant is `UNSUPPORTED` in both body conformance and public refinement. No corresponding mixed query is emitted and required publication returns `VerificationFailed`. | Equivalent arithmetic in a source expression does not imply support for that expression in the selected verifier. |
| Detached exact sort error | A byte read can be compared to an integer-typed needle without a reported error. | Changing only the needle declaration to `Int` is rejected by the independent reader and yields Z3 exit 1 with `Sorts (_ BitVec 8) and Int are incompatible`. Z3 also prints a trailing `sat` after the error. The replay preserves this output and refuses to accept it as a valid query result. | A detached control on the captured wire, with no altered formula submitted to production publication. |

The finite oracle uses all lists of length zero, one or two made from
0, 128 and 255, and each needle in the same set. It includes exactly
those head assignments whose earlier bytes are all misses, including
the end cursor when reachable. Lengths zero, one and two contribute
3, 15 and 57 rows respectively. The reference and each supported
control share this head-state set. For each row a separate source
reader computes the expected event and candidate event from the
stored comparison, return and advancement. The [independent audit](SMT-FIRST-BYTE-COMBINATION-01/audit.py)
evaluates the actual wire, represents BV8 as a separate value class
and expands the captured guard only over its exact finite integer
range. Array values are total functions in this replay, represented
by a finite map and its default. The full assertion text and actual
Z3 error stream are retained in the two ledgers.

The selected Toolchain procedure, its source extractor and ordinary
configuration supply the actual results. The independent reader
checks the finite state projection without relying on their
classification. The general truth of the emitted quantified query,
the production compiler, unchecked sorts and other mixed profiles
remain separate trust questions. The program contains one supported
sequence operation. The result does not justify promotion of a
general mixed-theory verifier.

## Reproduction and remaining work

Use CPython 3.12.14, the prepared server built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and pinned Z3 4.13.3.
The [ordinary runner](SMT-FIRST-BYTE-COMBINATION-01/check.py)
captures exact authority and body identities, ordinary roles and
publication results in [ordinary.json](SMT-FIRST-BYTE-COMBINATION-01/ordinary.json).
The separate [finite ledger](SMT-FIRST-BYTE-COMBINATION-01/evidence.json)
binds the ordinary receipt digest and includes all finite rows and
the detached sort control. Both seeded ordinary and audit runs
reproduced byte-identically. The categorical comparison uses tables
and a workflow diagram. No timing chart is needed.

~~~sh
study=research/formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER"     > "$out/source-$seed.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/audit.py" "$out/source-$seed.json" "$Z3"     > "$out/finite-$seed.json" || exit 1
  cmp "$study/ordinary.json" "$out/source-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/finite-$seed.json" || exit 1
done
~~~

Both [Stage 2 criteria](../../research-management/registry/stage-2.json)
remain open. A next test can exercise an independently checked
certificate or exact decoded model for the same scoped quantified
sequence obligations, then supply the exact policy and query binding
for additional equality and datatype combinations. Q1–Q4 support
the scoped reproduction and refusals. Q5 keeps unsupported
profile and decision boundaries explicit. Hosted Mermaid rendering
and separate human review remain pending.

A later [production prerequisite review](SMT-COMBINATION-PREREQUISITE.md) identifies the typed input and joint evidence needed for that next test.
