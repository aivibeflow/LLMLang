# CONSTRUCTION-ENCODER-SLICE-01

Study: `vcg-08-paired-benchmark/c4`

Baseline: bc31783af0a3a690fe7b2d70046ba52172c9eb74. Exploratory under ADR-082 and ADR-083. The [earlier ordinary paired study](../RT-33-VCG-RECORD-CHECKER-PHASE.md) authenticated source, solver wire, proof and cold/warm replay but had no serialization span. Can we isolate the cost of its two small construction assertion strings using the actual scalar lowering code? This is **not** an in-server timing or measurement of cache savings.

## Frozen unit and controls

Use the byte-pinned state_solver.rs and exact text ranges selected by run.py: argument declaration/ranges and field substitution from evaluate_construction, recursive term rendering, and final negated assertion formatting from prove_with_certificate. Keep only the single-rule unscoped construction path; the small harness replaces the surroundings, including report setup, solver, certificate wrapper, caches and I/O. A preconstructed JSON job supplies parameters and values equivalent to the earlier fixture. No wire is read from a precomputed result. Compilation must use Rust 1.85.1, optimized, with third-party crate identities from the pinned server lock. Capture compiler and generated program identity. Missing dependencies mean unavailable, never zero time.

The independent Python oracle requires exact byte-for-byte SMT-LIB, including both U8 bounds and the negated comparison. Over the 256 permitted inputs the positive comparison has no violating value and the strict comparison fails only at zero. A swapped query, missing process, altered batch length, nonpositive duration or changed pinned source invalidates the corresponding result. Run those audit controls on copies; never rewrite the captures.

## Observation and limits

Publish this directory on the PR branch and verify reachability **before** collecting. Give compilation 300 seconds, each process 10 seconds. Pin to the lowest eligible CPU; six fresh process pairs, alternating arm order. Record first invocation separately from ten blocks of 1,000 calls in the same process; black-box inputs and outputs. Drop/allocator work and timer overhead are included; process creation, JSON preparation and output are outside the timed interval. Report per-process medians, then median across processes for each arm, without pseudo-replicating loop iterations. Record CPU/OS and any inaccessible or failed trial. Keep PR-host differences visible. The experiment neither exercises the whole RPC nor distinguishes cold/warm certificate replay in the daemon and cannot by itself close c4. A maintained, matched in-server span and additional workload families remain required.

Run from this directory: `python3 -B run.py NEW_OUTPUT_DIRECTORY` then `python3 -B audit.py NEW_OUTPUT_DIRECTORY/raw.json`. To review extraction without timing, add `--prepare-only`.
