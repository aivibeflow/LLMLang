# RT-31 — Live, unmasked three-profile development gate (not qualified)

**Registry:** `syntax-profile-trials/c2` remains open. This pilot is a development qualification, not a held-out result or profile adoption recommendation.

The published prospective [protocol](protocol.json) pins exact existing research renderers and parsers for `infix/1`, `json-tree/1`, and `s-expression/1`, the same typed SPG compiler and an independent finite value and ordered-effects oracle. Their Git object identities are recorded explicitly. The only changed package among profiles is the mechanically equivalent profile name, source syntax and syntax example card. Prompt intent, actual model, fixed budget, provider binding, task and generic repair instruction remain shared. No profile-specific grammar, enumerated completions, answer prefix or constrained semantic output is used. The producer is actual [official Qwen2.5-Coder 1.5B Instruct Q4_K_M](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361), greedy on the pinned native CPU toolchain. Standard native special/control IDs are handled the same in all profiles. Both exact raw and a bounded common single-fence/ASCII-space presentation diagnostic are independently graded.

The existing [pinned local pilot](../RT-31-PINNED-PROFILE-TRIALS.md) used TinyStories with finite constrained output alternatives. The [earlier inherited authoring](../RT-31-INHERITED-SYNTAX-PROFILES.md) had opaque producer identity and registration timing. Neither is rescored here. This experiment measures free generation in a small checked expression vocabulary, not production LLMLang authoring.

Before entering generation, every development fixture's known valid output is exactly rendered and parsed by all three existing frontends. The pinned shared checker separately verifies exact compiled graph identity and its seven signed inputs through both branches. The independently written arithmetic and ordered trace computation catches equal-value reordered events and wrongly changed source effects. A syntactically malformed expression and the wrong edited graph are separately refused. Known positive tokenizer fit including a native stop is proven for every actual prompt; those candidates are not offered to the model.

## Prospectively frozen development results

Preregistration was reachable at `6e2fa8ed5dd7472b326b37b0718d17b969c07c08` before any actual model generation. The [interim checkpoint](checkpoint.txt) at `27be7dc16c056bf1ae1e4f27546efb2931d3d8dd` retains only the six first-case completed calls; the separate unmodified [full raw receipt](qualification-raw.json) includes the complete declared development roster and all 15 native attempts. The source fixtures are the two new expressible edits (one fallback offset and one provider pin) and a genuinely out-of-scope asynchronous I/O request, matched across profiles. Every case has a cold prompt initially and exactly one common diagnostic retry when required; a genuinely correct unsupported reply stops after its initial call.

| Profile | Independent accepted supported first → final | Actual repairs | Correctly unsupported first | Input positions | Emitted positions including EOS | Native forward positions | Model wall s | Process CPU s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Infix | 0→0/2 | 2 | 1/1 | 1,187 | 60 | 1,242 | 339.533 | 806.792 |
| JSON tree | 0→0/2 | 2 | 1/1 | 1,531 | 105 | 1,631 | 558.338 | 1,400.428 |
| S-expression | 0→0/2 | 2 | 1/1 | 1,428 | 45 | 1,468 | 333.791 | 835.981 |

All six first supported replies parsed but had wrong values at independent observations. The first fallback edit produced only the fallback subtree in infix and S-expression, while the JSON tree also changed an untouched true-branch offset. For the requested provider pin, first replies dropped required branches/operands/effects or made another wrong numeric change. Five generic repair responses on these expressible cases were actual `UNSUPPORTED` declarations rather than valid edits. The second infix repair tried a standalone provider call instead of preserving the conditional, also wrong. No fence or other presentation normalization was applied on any of the 15 replies. There are no capped or omitted outputs: all 15 ended at the native stop. All three independently answered `UNSUPPORTED` for the truly unrepresentable asynchronous case; that is not included in the supported denominator. Exact defects and observed graph checks stay in the raw receipt.

The fixed gate required at least one supported success in each profile. It instead found zero, so no held-out task was authored, collected, scored or inferred. There is no held-out regression analysis or paired uncertainty sample to generalize, and no syntax recommendation. Nothing updates the Stage 7 registry.

## Actual costs and next plausible evidence

The 15 actual calls have 4,146 input positions, 210 emitted positions including EOS and 4,341 native evaluated forward positions, summing 1,231.662 s inference wall and 3,043.201 s cumulative process CPU. Native setup 2.403 s and the independent grading intervals are separate. Even the true unsupported 2-token first replies took 28.037–48.044 seconds in this environment, and the initial JSON-tree reply took 263.482 s for a 55-token payload. These are measurements of host-contended local calls, not evidence of relative profile speed or a paid-service estimate. Every known prospective valid completion tested against the exact production tokenizer fit within 57 of 192 emitted positions including EOS. Cost per accepted supported edit is undefined for all three.

A statically checked next option is one separately preregistered compact gate with shallow but still genuine supported emitter/call roots, the same pinned profile frontends and independent value/effect checks, native unmasked production, and a budget that admits every known valid form on the same tokenizer. No alternative model predictions or held-out cases were made in this work. At the observed throughput a new multi-arm campaign was not launched. A less contended compatible CPU host is a concrete resource prerequisite to schedule that substantive next trial, not a reason to weaken the existing gate. A compact trial would still be bounded expression research, not evidence for production adoption.

## Replay

The [full raw development receipt](qualification-raw.json) SHA-256 is `9b910dc96d98071b28b4adb7a0f5fc6d54467b7ae7df37611decce42ec47458b`. The separate [audit](audit.py) verifies exact input and decoded output token bytes, statuses, native forwarded positions, independent graph/effect observations, positive controls and six altered ledgers without invoking new native inference. The [summary](qualification-summary.json) reproduced byte-for-byte under two seeds:

~~~sh
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python -B audit.py "$QWEN_GGUF" qualification-raw.json --native-site "$PINNED_LLAMA_SITE" --repo "$LLMLANG_CHECKOUT" | cmp qualification-summary.json - || exit 1
done
~~~

This publishes a useful genuine free-authoring and throughput negative on declared development cases. It does not close c2 or make an architectural decision.
