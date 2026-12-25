# RT-01 — BF16 execution and local serving prerequisites

**Study** `vllm-sglang-prefix-reuse/c3` · ENGINE-CPU-ROUTE-PREFLIGHT-02 · 2026-12-25

**Outcome** Instruction screen passed on the observed CPU. Matched serving unavailable.
The criterion stays open. This exploratory result changes no LLMLang decision.

**Baseline** `b7aba77bc1c0562250d445dbdc994a4f0618decf` on
`work-1098-prefix-reuse-dec25`. The [protocol](protocol.json) and [native
fixture](lanes.c) were pushed and checked with git ls-remote at
`1dd8136c107edea4c9633f2a14ac57f39d011874` before execution. Initial flag
and filename reconnaissance preceded registration. The base field records
the declared fixture origin. The protocol commit's parent was checked
during capture and the standalone reproducer reads that same identity
from the protocol. Both seeds were repeated after this provenance edit.

## What changed since the [first preflight](../RT-01-ENGINE-CPU-ROUTE-PREFLIGHT.md)?

The previous executor lacked AVX-512 BF16. That matters because the pinned
vLLM CPU build declares BF16 and VNNI. We tested one 512-bit dot product
instruction for each feature on the available Xeon Platinum 8573C.
The table gives the entire categorical comparison, so a chart adds no
information. Counts are within one VM, with a four-CPU time quota
and 16 GiB memory limit. Repetitions are reproducibility checks.

| Screen | Prior CPU | Current CPU |
| --- | --- | --- |
| AVX-512 foundation / VNNI / BF16 | yes / yes / no | yes / yes / yes on 5 of 5 CPUs |
| AMX tile / INT8 / BF16 | absent | absent on 5 of 5 CPUs |
| VDPBF16PS on ones | unmeasured | 80 of 80 FP32 lanes yielded 2 |
| VPDPBUSD on ones | unmeasured | 80 of 80 integer lanes yielded 4 |

The [receipt](evidence.json) includes disassembly, raw CPUID registers,
Linux flags, child exits and hexadecimal floating-point output. The
[offline audit](audit.py) independently decodes the registers, checks
the Linux view and computes scalar products for every lane. It shares
the captured inputs and cannot authenticate the host. It rejected
omission, duplication, stale revision, wrong CPU, reversed verdict,
missing BF16 bit, bad arithmetic and an unexpected tokenizer candidate.

## Serving boundary

Use the [original source pins](../ENGINE-CPU-ROUTE-PREFLIGHT-01/protocol.json).
The vLLM 0.10.2 CPU candidate with auto KV cache clears this limited
instruction screen. Binary compatibility remains unverified. The SGLang
40fa1002 default Intel AMX route still lacks hardware support. Explicit
torch_native attention with pytorch sampling remains a launch candidate.
No NVIDIA, KFD, DRI or accel nodes appeared. There is no matched GPU arm.

The system Python 3.13.5 and workspace Python 3.12.14 both lacked
discoverable vllm, sglang, torch, transformers and xgrammar. Neither engine
command resolved. A separate filesystem search across /workspace, /opt,
/usr/local and the user cache found zero matching engine directories,
wheels, public checkpoint candidates or tokenizer files under the
[listed patterns](capture.py). This excludes neither renamed files nor
other locations. No verified local model and tokenizer pair was available.
No remote acquisition, build or inference was attempted in this local-only
screen. There were zero engine launches, requests, retries or paired samples.
TTFT, throughput, reuse, counters, output agreement and reset success are
all unmeasured. No uncertainty interval or performance ranking is possible.

## Reproduce and resume

From this directory run the audit anywhere with Python 3.12. Recollect
only on a matching Linux executor with taskset, GCC 14.2, binutils 2.44
and the recorded interpreter paths. Different hosts can legitimately differ.

```sh
python3 -B audit.py
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B capture.py > "$out/$seed.json" || exit 1
  cmp evidence.json "$out/$seed.json" || exit 1
done
```

Next provision both pinned CPU runtimes and one approved local public
checkpoint. Publish launch commands, artifact and tokenizer hashes, chat
template, input token IDs, CPU binding, BF16 settings and counter mapping
before running the [matched driver](../RT-01-ENGINE-PREFIX-TRACE.md).
Use its two scenarios, seven alternating trials, concurrency one, greedy
seed 134, top-p 1, 128-token cap and shared XGrammar version. Isolate
warmup. Instrument each engine for actual first-token time separately
from first streamed text. Snapshot prompt, hit and computed-token counters
around each idle reset, cold request and identical warm repeat. Require
zero cold hits after a known hit and a positive warm control. Missing
telemetry or HTTP success alone leaves reset unverified. Compare generated
token IDs and decoded bytes, retain disagreements and failed attempts,
and independently recompute hit fractions and completion tokens per
elapsed second from raw records. A successful paired run would address
the remaining LLMLang prefix-reuse question.
