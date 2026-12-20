# RT-01 — CPU route preflight for matched SGLang and vLLM serving

**Registry study** `vllm-sglang-prefix-reuse/c3` · open

**Experiment** `ENGINE-CPU-ROUTE-PREFLIGHT-01`

**Baseline** `6a87c588821c7daa4be01480b8787709132f947e`

**Preregistration** [protocol](ENGINE-CPU-ROUTE-PREFLIGHT-01/protocol.json) at `c41001f434416d0254ce49a7b34a3edeecfd06ba`

**Scope** Direct hardware observation, released-source dispatch projection and public acquisition status

## Question

The [matched prefix protocol](RT-01-ENGINE-PREFIX-TRACE.md) needs both
pinned engines on the same hardware and model before it can compare
prefill latency, throughput and cache reuse. The frontend result
uses a serial local adapter and leaves those engine properties open.
This study asks whether two documented CPU routes are justified on the
currently available x86-64 executor, and which alternative still needs
real launch and telemetry validation. The exact inputs are SGLang
`40fa10022ceab0c782dd59ce956b70551fbb5c1c` and vLLM v0.10.2
`01efc7ef781391e744ed08c3292817a773d654e6`.

```mermaid
flowchart LR
  H["Native CPUID and independent Linux flags"] --> R["Available common hardware capabilities"]
  S["Exact source defaults and explicit settings"] --> R
  P["Exact release package metadata when available"] --> R
  R --> N["Select only candidate launch routes"]
  N --> L["Future measured cold and warm request traces"]
```

The outputs classify configuration readiness. No engine service was
instantiated or timed in the diagram.

## Exact capability and configuration observations

The [probe](ENGINE-CPU-ROUTE-PREFLIGHT-01/cpuid.c) reads CPUID leaf 7
on each CPU allowed to the process, using affinity for the selected
logical CPU. A separately obtained intersection of the Linux
`/proc/cpuinfo` flags agrees with each projected feature and with that
set's intersection. The [categorical receipt](ENGINE-CPU-ROUTE-PREFLIGHT-01/evidence.json)
records all five logical CPU records and six single-feature disagreement
controls. The two seed outputs match byte for byte.

| Feature in all five available logical CPUs | Observation |
| --- | --- |
| AVX-512 foundation and VNNI | Present |
| AVX-512 BF16 | Absent |
| AMX tile, BF16 and INT8 | Absent |

The [checker](ENGINE-CPU-ROUTE-PREFLIGHT-01/check.py) executes the pinned
SGLang CPU dispatch function with a recording argument view and a
recording resolution sink. The x86-64 default requests `intel_amx`.
An explicit `torch_native` selection survives this hook. Switching
the source fixture to Arm64 selects `torch_native` by default. The
non-CPU control declares neither a sampling nor an attention override.
Both CPU selections request `pytorch` sampling. The later runtime
AMX predicate additionally checks both hardware and extension
availability. The source-only `torch_native` alternative needs a
full launch and a verified reset/cache check.

The pinned vLLM release declarations build the public CPU package
with AVX-512 BF16 and VNNI enabled. The pinned installation document
warns that incompatible prebuilt images can raise an illegal
instruction. Absence of BF16 therefore leaves that package
unqualified on this host. The build flags alone cannot establish
which instruction will execute. CPU prefix caching with an FP8 KV
cache is explicitly refused by the pinned CPU configuration code.
An `auto` cache dtype plus a compatible build is a candidate for live
qualification.

The [public registry attempt](ENGINE-CPU-ROUTE-PREFLIGHT-01/transport.json)
received a 403 at the proxy CONNECT stage. No response bytes from
the registry manifest or package configuration were available.
The source build declarations are preserved as such. They do not
pin a deployed image or its engine binaries.

## Reproduction and remaining evidence

Place the two exact upstream source archives in directories named
`sglang-40fa` and `vllm-0.10.2` under one scratch directory. Use
CPython 3.12.14, GCC 14.2 and Linux task affinity. The checker verifies
the exact source files against the preregistered checksums.

```sh
study=research/language-design/RT-01/ENGINE-CPU-ROUTE-PREFLIGHT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --sources "$ENGINE_SOURCES" \
    --metadata "$out/${seed}-oci" > "$out/${seed}.json" || exit 1
done
cmp "$out/37.json" "$out/91.json"
```

Native capability and registry reachability depend on the executor.
Reproduce the archived values only on matching inputs. Where the
package metadata is reachable, the checker verifies returned
descriptor and configuration identities before treating them as
candidate inputs. Actual engine launches, equal model and tokenizer
identity, cache reset proof, cached-token telemetry and timing remain
open. A common route could use suitably provisioned AMX/BF16 hardware,
or pinned compatible builds with explicitly configured attention and
cache choices. Either route still needs the original paired live test.
No production configuration is changed.
