# RT-33 Why3 and Boogie scalar batch latency

This experiment compares end-to-end command-line latency when checking paired scalar programs with the same Z3 binary. It investigates the cost of replacing the Boogie command-line route with the tested Why3 route. The accepted backend policy is recorded in [ADR-018](../../../draft/adr/018-formal-verification-backends.md).

## Corpus and method

The [generator](WHY3-BOOGIE-BATCH-01/run.py) writes matched WhyML and Boogie procedures. The four families are range-guarded addition, absolute value with a bounded input, conditional signed-byte narrowing, and division of a nonnegative input. These exercise discrete arithmetic and contracts related to the [scalar verifier cases](../../../draft/build/server/tests/mcp_e2e.py), using paired fixtures authored for this experiment. Constants vary by procedure. The model uses mathematical integers with explicit bounds where relevant. It covers the successful paths in these fixtures. It does not duplicate the complete checked-integer semantics, error contracts, call obligations, or model replay of the server.

```mermaid
flowchart LR
    Corpus[Matched scalar procedures] --> B[Boogie batch]
    Corpus --> W[Why3 batch]
    B --> Z[Same Z3 executable]
    W --> Z
    B --> R[Wall time and result counts]
    W --> R
```

The timing starts at process launch and ends after reading its output, so it includes frontend startup, condition generation, and solving. Each run starts a fresh frontend process and submits the whole file in one command. One untimed warmup per batch precedes seven measured runs. Backend order alternates. Proof caching is unused. Both commands have a five-second verification limit and use Z3 4.13.3. Boogie 3.5.8 runs on .NET 8.0.34 with one verification worker. Why3 1.8.0 uses the Debian launcher through PRoot. The timings include PRoot overhead, and the experiment does not isolate it from Why3 and Z3 costs.

## Results

| Goals per batch | Boogie median and range (ms) | Why3 median and range (ms) | Why3 / Boogie | Verified by each |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 267.4 (247.5–303.0) | 263.4 (248.0–291.2) | 0.99× | 1/1 |
| 16 | 303.8 (295.8–319.2) | 515.8 (473.9–543.5) | 1.70× | 16/16 |
| 64 | 386.8 (370.0–411.5) | 1174.6 (1096.7–1242.0) | 3.04× | 64/64 |

A separate instrumented pass verified all 64 goals again while recording launches of the solver executable. Boogie reused a single `z3 -smt2 -in` process. Why3 launched 64 file-based solver processes, one per goal. This difference is consistent with the growing gap in the tested command-line routes. The experiment does not establish how much of the gap is due to process startup, PRoot, or the generated verification conditions.

A deliberately false postcondition produced one Boogie verification error and one Why3 `Unknown` with the default Z3 driver. Both withheld verification. The experiment did not compare the quality of counterexamples or replay witnesses.

The comparison covers a small synthetic scalar corpus and excludes MCP, persistent caches, larger obligations, and any Why3 integration in the server. In particular, this is a comparison of the two command-line configurations and gives no end-to-end `verify_workspace` estimate. The table shows exact batch sizes and observed ranges without a separate plot.

## Reproduce

Use the tool versions, archive checksums, and extraction instructions in the [named verification conditions study](RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md#reproduce). The baseline checkout was `43529f197aecb624637807e4b29502551b9a0091`. The [evidence](WHY3-BOOGIE-BATCH-01/evidence.json) includes the host, raw times, per-run outcome counts, and generated source hashes.

```sh
study=research/formal-verification/RT-33
export WHY3_BUNDLE=/absolute/path/to/why3-bundle
python3 -B "$study/WHY3-BOOGIE-BATCH-01/run.py" \
  --why3 "$study/WHY3-BOOGIE-ADAPTER-01/why3-debian" \
  --dotnet "$DOTNET_EXE" --boogie-dll "$BOOGIE_DLL" --z3 "$Z3_EXE" \
  --out /tmp/why3-boogie-batch.json
```
