# RT-32 — Replay SPG observation binding with Lean 4.36.0 on macOS

**Research item:** RT-32, [PLAN §0.2 pinned replay](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the two scalar SPG bodies and the named host

**Decision status:** Existing verifier decisions retain their scope. No broader backend choice follows.

**Baseline:** `9176a0144c43833b77511af6c1c71bdcea6d6797` (main)

**Evidence type:** Fresh kernel replay and finite independent observation oracle, 2026-12-18

## Question and method

The [original SPG binding study](RT-32-SPG-LEAN-OBSERVATION-BINDING-2026-11-24.md) linked two immutable scalar bodies and trace contracts to deep Lean witnesses and generated shallow functions. This study asks whether the exact fixture replays with the same Lean release commit on another host. A Lean failure, changed canonical body/contract or reordered observation would refute the corresponding reproduction claim. A mismatch between the two hosts' binary hashes is expected because the hosts use different executable formats and targets.

```mermaid
flowchart LR
    S["Pinned SPG body and trace contract"] --> G["Generate typed witness and shallow function"]
    G --> K["Lean checks lowering and byte-level bindings"]
    G --> O["Run source, ordered, deep and shallow paths"]
    O --> I["Compare with a direct value and trace oracle"]
    K --> N["Check changed ordering and unsupported operation"]
```

A temporary archive supplies the original replay, Lean sources and the Python SPG prototype. The adapter changes only the temporary script's launcher to use an explicit validated release executable. It preserves the kernel flags, including warnings as errors. The new oracle derives the result directly: at zero the result is 1 with `prepare, test, left, right`; otherwise it is the input plus the fixture's fallback constant with `prepare, test, fallback`. The two oracles share the written case semantics but use different implementations.

## Results

| Claim | Observation |
| --- | --- |
| Exact fixture identity | The macOS result equals the published Linux JSON for every field except the Lean host target string. Both SPG snapshot, body, contract and ordered artifact identities, generated module source digests and axiom audits agree. |
| Observation correspondence | All 14 cases match the published four-path observations and the additional closed-form oracle, including the `±2^96` boundaries. The generic lowering theorem records `propext`, `Classical.choice` and `Quot.sound`. |
| Controls | Lean refuses three altered observations or bindings per body: reordered shallow evaluation, reordered typed witness and order-only contract substitution. The profile reports subtraction unsupported for both bodies. |

The [fresh ledger](DARWIN-SPG-REPLAY-01/evidence.json) retains target fingerprints and the exact comparison. Q1–Q2 cover source, tool and reproduction identities. Q3 distinguishes kernel checks and the finite source correspondence probes. Q4 records all refusals and unsupported syntax. Q5 keeps broader proof reuse and verifier selection open.

## Environment and reproduction

Use CPython 3.12.12, Git 2.54.0 and the official Lean 4.36.0 macOS aarch64 release on macOS 27.0.1 arm64. The upstream archive SHA-256 is `49acada8749ad1343eff1224a3d2510ac61ed53363d37b5e738e8c587e7deabd`; the runner checks release commit `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and records hashes of the executable and core compiled module. The original comparison ledger is from Linux x86-64. The fresh receipt records the platform difference alongside the preservation checks. [Lean release](https://github.com/leanprover/lean4/releases/tag/v4.36.0)

```sh
study=research/formal-verification/RT-32/DARWIN-SPG-REPLAY-01
out=$(mktemp)
python3 -B "$study/run.py" --lean /path/to/lean-4.36.0/bin/lean > "$out"
cmp "$study/evidence.json" "$out"
```

The source-extraction and Python interpreter remain outside the Lean kernel. The general lowering theorem is over the Lean typed grammar and mathematical integers. The two exact binding certificates and 14 observations exercise source correspondence within the selected fixture. Recursion, machine arithmetic, foreign resource behavior, backend compilation and production proof admission remain separate claims. Mermaid source was inspected as text.
