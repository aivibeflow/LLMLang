# RT-01 — XGrammar and independently checked scalar edits

The PLAN [authoring comparison](../../../PLAN.md#41-model-assisted-authoring) asks which reply constraints can help an agent propose an acceptable LLMLang edit. This study runs XGrammar 0.2.9 with a fixed byte vocabulary and a closed JSON schema for a scalar proposal. It compares the runtime grammar matcher with an independent JSON parser and sends three format-valid controls through the pinned Toolchain. The study measures the grammar path in isolation from model inference.

The schema requires `op`, `expected_revision`, and `body`. The reference parser accepts JSON field reordering and equivalent decoded spellings, rejects duplicate fields, and checks decoded field names, operation, revision and body types separately from the schema. The grammar route consumes every ASCII byte and a distinct stop token. A mapping resolves the test's revision labels to actual Toolchain revisions. All calls that reach verification use the fixed contract `result == 42`.

```mermaid
flowchart LR
    X["Generated reply fixture"] --> G["XGrammar strict schema and stop token"]
    X --> J["Independent JSON shape reader"]
    G --> D["Compare exact completion verdict"]
    J --> D
    G --> R["Selected format-valid controls"]
    R --> W["Check real expected workspace revision"]
    W --> V["Verify fixed scalar postcondition and commit"]
```

The top paths test only transport syntax and shape. The lower path tests separate gates on candidate authority and behavior. An accepted token sequence can express a stale revision or return the wrong value.

## Conformance and commit controls

There are 350 labeled cases over 346 distinct byte strings. The fixed case multiplicities are retained in the ledger. The independent reader accepts 100 cases, of which the grammar accepts 54. The grammar rejects all 250 cases the reader rejects.

| Family | Reference-valid cases | Grammar rejects among reference-valid | Both reject |
| --- | ---: | ---: | ---: |
| Field permutations and whitespace | 48 | 40 | 0 |
| Alternate escape spellings | 6 | 3 | 0 |
| Suffixes | 3 | 3 | 3 |
| Proper prefixes | 0 | 0 | 70 |
| Single-character deletions, replacements and comma insertions | 43 | 0 | 168 |
| Invalid shape, type or enum controls | 0 | 0 | 9 |

Only the schema's property order passes in the permutation family. Escapes representing part of a key or enum literal fail, while three escapes inside a body string succeed. JSON trailing whitespace after the complete object fails at the grammar boundary. These are differences from the declared reader contract. A client that explicitly defines a narrower wire grammar can use canonical output order and spellings, with separate checks at the entry point.

| Reply accepted by grammar | Toolchain result |
| --- | --- |
| Current revision, return 42 | Edit accepted and committed |
| Current revision, return 41 | Edit admitted. Commit denied with `VerificationFailed`. |
| Stale revision, return 42 | Edit denied with `StaleRevision`. Workspace revision stays equal. |

The [conformance ledger](XGRAMMAR-SCALAR-REPLAY-01/evidence.json) records all input texts and results. The [server ledger](XGRAMMAR-SCALAR-REPLAY-01/server.json) pins the source revision, server executable, and accepted grammar reply set. The server uses the same build and verifier environment as the [guarded call replay](../../semantic-representation/RT-06/RT-06-SERVER-CALL-REPLAY.md).

## CPU measurements

The timed workload is one fixed compact reply with 70 byte tokens and one stop token. Each of 51 repetitions compiles the grammar with its cache disabled, then measures incremental matching with and without computing the next-token mask. The timed loop excludes matcher construction and model evaluation. Route order alternates, with one OS CPU and one compiler and Torch thread. The host was an Intel Xeon Platinum 8370C running Linux 6.18.64. Concurrent research builds on the host were active.

Uncached compilation took a median of 0.566 ms. Matching took 0.627 µs per token at the median, with an interquartile range of 0.600–0.655 µs. Matching and constructing a mask took 4.911 µs per token at the median, with an interquartile range of 4.496–6.387 µs. Each sample divides the complete token loop by 71 and includes Python invocation overhead. The [raw timing samples](XGRAMMAR-SCALAR-REPLAY-01/timings.json) also record CPU affinity.

![Measured XGrammar compilation and token-loop distributions](XGRAMMAR-SCALAR-REPLAY-01/timings.svg)

The horizontal plots show median, interquartile range, and outlying samples for the recorded loops. They use different units for compilation and per-token cost. The distributions do not estimate model latency, per-attempt cost, or the overhead of a full production vocabulary.

## Reproduction and limits

Use CPython 3.12.14, XGrammar 0.2.9, Apache TVM FFI 0.1.11, CPU Torch 2.7.1, Transformers 4.57.1, and Matplotlib 3.10.8. The downloaded Linux x86-64 XGrammar wheel has SHA-256 `3326c9fb5864922fde7b52efea9c7e83b91a8f5bf81dbb5f5164d23410dfdae4`. The CPU Torch wheel has SHA-256 `8f8b3cfc53010a4b4a3c7ecb88c212e9decc4f5eeb6af75c3c803937d2d60947`. Prepare the Toolchain at the revision in the server ledger using `cargo build --locked` for `draft/build/server/Cargo.toml`. Set its exact verifier executable and library paths before invoking the scalar probe. The optional Torch DLPack extension is disabled in the grammar tests. The CPU matcher and mask calls execute the released XGrammar binding.

```sh
fixture=research/language-design/RT-01/XGRAMMAR-SCALAR-REPLAY-01
TVM_FFI_DISABLE_TORCH_C_DLPACK=1 PYTHONHASHSEED=7 taskset -c 4 \
  python3 -B "$fixture/run.py" --out grammar.json --timing timings.json
cmp "$fixture/evidence.json" grammar.json
python3 -B "$fixture/verify_scalar.py" "$LLMLANG_SERVER" grammar.json > server.json
python3 -B "$fixture/chart.py" timings.json timings.svg
```

Hash seeds 7 and 37 produced identical conformance observations. Adjust the CPU number when affinity differs. The chart can be regenerated from the archived timing samples. No model or hosted inference server was used. Larger vocabularies, model effects, general JSON Schema conformance and comparisons with the other authoring systems remain open. The Mermaid diagram was checked against the tests. GitHub rendering remains unverified.
