# RT-01 paired public marker edits through MCP and sed

The stage 7 criteria c2 and c3 for `agent-workflow-pilot` stay open.
[Protocol](PROTOCOL.md) published and checked on the isolated remote at
`cb46005f0827af62f32a95311d84a4c88f31d6f7` before controls or generation.
Base `77ece82ea0c5914db87b1838e38d3eee32c27d0f`.

## Question and evidence boundary

Does changing only the submission tool and its description produce
more accepted edits? The [incumbent trial](../AGENT-INCUMBENT-READBACK-01/REPORT.md)
varied source readback in scalar functions. Here the model must submit two
coordinated replacements on an existing public CLI project. It receives the
same source excerpt from the stock resource and the same nonempty decoded
baseline stdout lines. No expected outputs, judge arguments or other
responses appear in the prompt. The requested new words are public.
The semantic arm uses a small JSON adapter for typed targets on the MCP
workspace. The text arm submits literal GNU sed substitutions applied as
argument vectors to the source and decoded contract lines. Both use the
same ordinary publication pipeline. This is a one-batch editing agent
without interactive exploration or repair. The protocol diagram shows the
common evaluator and data flow.

[Original failure](../PUBLIC-NEUTRAL-STOCK-DEV-01/REPORT.md) and
[exit correction](../PUBLIC-NEUTRAL-STOCK-DEV-01/exit-correction/RESULT.md)
remain separate. This experiment uses only the two already public
development releases, holding back the second from generation. It does
not qualify the earlier [blocked comparison](../PUBLIC-NEUTRAL-STOCK-DEV-01/paired-dev-readiness/PREFLIGHT.md).
The same intervention is tested twice with reversed order and no selection.
Public exposure, shared source and repeated marker structure preclude
independent task sampling. No sealed assignments or humans participated.

## Controls and results

All [eight controls](controls.jsonl.gz) passed the corrected independent
audit. For both releases the baseline and coordinated reference were
PARTIALLY_VERIFIED_AND_TESTED, with 14 process cases and 15 independently
checked native executions per build. Body-only and contract-only edits
were rejected on four success or two refusal cases, preserving the catalog.
The additional success and refusal probes require exits 0 and 1 respectively.
The [fit records](fit.jsonl.gz) use separate teacher-forced processes.
No reference process contributes a trial.

| Release and arm | Input + output tokens | Reference tokens | Attempt seconds | First answer |
|---|---:|---:|---:|---|
| Development semantic | 286 + 42 | 26 | 8.700 | Invalid stdout |
| Development text | 286 + 25 | 21 | 8.750 | Invalid target and replacement |
| Held text | 294 + 29 | 29 | 17.579 | Accepted |
| Held semantic | 294 + 46 | 34 | 10.109 | Invalid stdout |

The [development](dev.jsonl.gz) and [held](held.jsonl.gz) traces record
four completions, zero retries, timeouts, missing attempts or refusals.
Both JSON submissions correctly replaced the body marker but copied
`committed 70 80 1` unchanged into both stdout operands. Digits violate
the marker format and the operation would leave stdout unchanged.
Development sed used `source` instead of `body` and `committed_posted`
instead of `posted`. These three failures stopped before publication.

Held sed changed both markers to `declined funds`. Its ordered change
operations match the reference. The separate commit produced snapshot
`4574fc5b38a03a0561f8c53d28206b3b15d4984a727008765fe9676348516a50`.
The positive control and live snapshot and binary hashes differ. Each
build request binds its own commit. All 14 process cases and 15 native
observations passed, including refusal exit 1. This establishes finite
behavioral agreement only.

[Recomputed totals](summary.json) include all failures. Semantic was
0/2 with 668 tokens and 18.809 seconds, so cost per acceptance is undefined.
Text was 1/2 with 634 tokens and 26.330 seconds per accepted edit,
including the failed development attempt. Clocks include model loading,
workspace preparation and any publication and judge work through scoring,
excluding daemon teardown. No monetary or human costs were measured.

Semantic minus text was 0 on development and −1 on held, averaging
−0.5 across releases. There is one independent project, so between-project
uncertainty cannot be estimated. The possible population difference
remains [−1, 1]. This rejects consistent semantic improvement here.
There is no basis for recommending either workflow. Retest the frozen
tool difference under independent administration on multiple fresh public
project families, including edits that require locating affected cases.

## Reproduction and limitations

For offline review from repository root with Python 3.12.14, set GATE
to a fresh absolute path. The archive needs neither model nor verifier.

```sh
p=research/language-design/RT-01/AGENT-MARKER-PAIR-01
export GATE="$(mktemp -d)/corrected"
sh "$p/project.sh"
python3 -B "$p/audit.py" | cmp - "$p/summary.json"
```

[Audit](audit.py) checks order, prompts against actual readback, fit
limits, token totals, first answers, typed operations against the stock
positive, workspace revision, publication and built snapshot, then
rechecks individual native outcomes against literal fixtures. It exercises
omission, duplication, changed prompt, wrong release, flipped disposition
altered wire evidence, substituted answer and changed native exit. It reuses
the renderer. Failure checks are specific to these archived outcomes.
It cannot attest to model origin, exact tokenization or elapsed clocks from
the archive alone. [Projection](archive.py) replaces local working paths
through the gate and normalizes the remaining Z3 path, recalculating projected
digests. [Original ledger digests](raw-sha256.txt) identify the pre-archive
logs. HTTP headers are never recorded.

For a fresh acquisition use the same Linux x86-64 environment, Rust 1.85.1,
GCC 14.2, GNU sed 4.9, Boogie 3.5.5.0 and Z3 4.13.3 with BOOGIE, Z3 and
DOTNET_ROOT configured. The exact server digest differs from the earlier
build. The 256 source pins are unchanged. The new hash is fixed in
[pilot.py](pilot.py), so a different build requires a new prospective
qualification. Rebuild from the same checkout path (/workspace/pilot).
The public Qwen3-0.6B Q4_K_M payload has SHA-256
`ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a`
per the npm package manifest. See the [native library hashes](native-libs.sha256). No model files are redistributed.

```sh
set -eu
(cd draft/build/server && CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked)
export CC=gcc CXX=g++
w=$(mktemp -d)
export OUT="$w/results" MODEL="$w/model.gguf" PYTHON_MODEL="$w/inference/bin/python"
mkdir "$OUT"
npm install --prefix "$w" --ignore-scripts tripilot-model-qwen@0.1.0-alpha.1
cat "$w"/node_modules/tripilot-model-qwen-part-[12345]/artifacts/weights.part > "$MODEL"
python3 -m venv "$w/inference"
CMAKE_BUILD_PARALLEL_LEVEL=4 CMAKE_ARGS="-DGGML_NATIVE=OFF -DGGML_AVX2=ON -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF" "$PYTHON_MODEL" -m pip install -r "$p/runtime.txt"
for phase in controls fit dev held
do
  timeout 1200 python3 -B "$p/pilot.py" "$phase"
done
# Preserve archived observations by projecting into a disposable copy.
cp -r "$p" "$w/replay"
python3 -B "$w/replay/archive.py"
python3 -B "$w/replay/audit.py"
```

Compare categories and submissions separately from timing, session,
snapshot and binary identities. The shared gate launches the native judge
in an isolated interpreter. Only prompt text enters the local model context,
with no filesystem tool. This is process and context separation on one
host, without independent administration. No production or ADR change.
