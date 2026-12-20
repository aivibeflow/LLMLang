# RT-01: SGLang native-backend qualification and held-out timeout boundary

**Experiment** `SGLANG-LIVE-FACTORIAL-01` · **Criterion** `sglang-generation-and-branching/c3` remains **open at this checkpoint**.

The [previous study](../RT-01-SGLANG-PINNED-INFERENCE.md) had real CPU model generation through the SGLang frontend but no accepted held-out edit. Its longer held-out prompts also did not all have a checked positive completion within their budget. This qualification asks whether an instruction-tuned public model and native schema sampler support genuine model-backed stages, before starting a fresh matched factorial comparison.

The [pinned frontend](environment.json) matches the four SGLang source digests of the historical frontend. The actual `RuntimeEndpoint` talks over local HTTP to real llama.cpp generation using the official [Qwen2.5-Coder-1.5B-Instruct GGUF at the pinned model revision](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361). The response is sampled by the model, using the native llama.cpp grammar in the schema arm. The runtime is CPU-only; it is not the SGLang GPU engine or a test of its cache or scheduler. The first command failed on the pinned SGLang decorator before any model allocation; the [source-only correction](setup-amendment.json) was published before collecting observations.

```mermaid
flowchart LR
    F["Pinned SGLang frontend"] --> H["Ordinary local RuntimeEndpoint HTTP"]
    H --> C["Qwen CPU generation with native grammar"]
    C --> I["Exact tokens and ordered-edit oracle"]
    I --> G["Positive development gate"]
    G --> T["Matched held-out comparison"]
    T -. first batch timed out .-> U["No complete original held-out receipt"]
    G --> R["Registered fresh 72-position recovery"]
```

| Boundary | Completed observation | Limit |
|---|---|---|
| [Original development gate](raw/development-summary.json), 128 positions | Two genuine accepted replies per schema route; four total. Each known continuation fits the native grammar through EOS at 45 positions. The actual fork performs one preload and no artificial generation. The total qualified development route time was 14.512 s independent and 12.226 s fork, plus 4.443 s common setup. | One development case and two presentation slots; no paired held-out inference. |
| [First held-out attempt](recovery/protocol.json), 420 s outer watchdog | The worker launched seed 37 and hit its watchdog without a complete output file. A 109-byte native context-size notice was the only retained stderr. No Toolchain publication was attempted. | Started/completed model attempts, decoded positions, arm timing and acceptance are unlogged, not zero. Do not combine this attempted cohort with recovery. |
| [Recovery gate](recovery/raw/development-summary.json), 72 positions | On newly isolated CPU affinity, both schema routes again accepted both actual development replies. All four [durable per-reply records](recovery/raw/development.jsonl) match the [full development receipt](recovery/raw/development.json). Known positive continuation remains 45 positions with EOS. The independent and fork routes took 108.767 s and 104.567 s respectively, plus separately recorded setup. | This is a gate on one development case, not c3. Unpinned-host 128-cap time and pinned-core 72-cap time are not comparable as an effect of cap or a speed ranking. |

The [fresh case roster](recovery/cohort.json) and [recovery protocol](recovery/protocol.json) were published before any held-out recovery observation. The [watchdog amendment](recovery/watchdog-amendment.json) changes only a worker-level wall safety bound, not the 72-token per-attempt cap, sample count or assignment. The published independent gate at `e4e0846de83cd72e7c03a436bb739c275c59598f` precedes issuance from both fixed CPU affinities. Durable journals retain every returned model reply before frontend result handling. A timed-out reply or absent batch is not an accepted edit or a refusal: its matched comparison availability and measured time must be reported separately.

No release, runtime policy, verification gate or register changes follow. Closure requires the matched live factorial across the fresh held-out contexts, binding/scope/ordered-effect checks and the exact cost ledger; the positive gates alone do not close c3.

## In-flight matched journal

A [point-in-time copy](recovery/checkpoint/date.json) of the running recovery journals was published after 15 actual backend completions (8 for seed 37, 7 for seed 91). The [separate audit](recovery/partial.py) reconstructs prompt pairs, checks that only the schema field differs within a slot comparison, then runs the ordered staged oracle. Its [checkpoint output](recovery/checkpoint/summary.json) compares only the slots whose four genuine backend replies were all observed. Unmatched rows contribute observable decode effort, not outcomes in the paired comparison.

| Checkpoint lane | Completed / planned | Complete matched slots | Valid schema replies in matched slots | Valid free replies in matched slots |
|---|---:|---:|---:|---:|
| 37 | 8 / 24 | 2 | 4 / 4 | 0 / 4 |
| 91 | 7 / 24 | 1 | 2 / 2 | 0 / 2 |

All three slots are from the same held-out context, `held-iris`. Both schema arms pass in each; both free replies are malformed in each. The independent/fork contrast is zero on those same slots, not a conclusion about other cases or production scheduling. Completed native decode spans broadened from about 42–50 s at the beginning to roughly 184–365 s later in these journals. The checkpoint neither allocates the remaining in-flight cost nor establishes total cost per accepted edit. The freeze, runs, and c3 status are unchanged.
