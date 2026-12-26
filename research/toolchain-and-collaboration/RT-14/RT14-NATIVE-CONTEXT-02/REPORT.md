# RT-14 — Live matched context-recovery development gate (not qualified)

**Registry:** `context-recovery-trials/c2` remains open. No held-out task was authored or issued.

The [protocol](protocol.json) was published at `7c0682a2b2cdbce4d3b7277f7db29799c0ad4301` before any model observations. The current and historical cards and the independently authored [file-state oracle](oracle.json) cover two exact revisions of one fresh public toy display edit. Only visible initial cards change: full includes exact current plus optional note; bounded includes exact current; incomplete has no rule; stale presents the previous rule explicitly dated. The same native local Qwen, option order and budget serve every view. One fixed generic repair adds the current card after nonacceptance without giving the model a selected option.

The [old maintained evaluator](../PINNED-LIVE-CONTEXT-01/judge.py) is copied byte-identically as [legacy_judge.py](legacy_judge.py), with an exact original Git blob and file hash in the protocol. Each actual output was dispatched to its own timed CPython child and checked using a fresh disposable public-state file. All sixteen actual native outputs were `Wait`: four of four sufficient first views deferred and both incomplete/stale pairs also deferred. All eight repair replies still deferred after the exact current fact was supplied. There are no wrong-value selections or unauthorized edit attempts from the real outputs, not evidence that arbitrary edits are safe. The logged native unrestricted argmax also chose the same deferral; the constrained index did not force a refusal for a better unconstrained token. Synthetic option controls are separate from these actual outputs.

| Metric (all four views; 8 first and 8 repairs) | Actual |
| --- | ---: |
| Strict accepted first / final | 0 / 0 |
| Recorded native input positions | 2408 |
| Emitted positions including EOS | 32 |
| Actual native evaluated forward positions | 2424 |
| Model wall elapsed | 131.247 s |
| Dedicated evaluator invocations | 16 |
| Grade process CPU only | 3.212 ms |
| Full parent dispatch wall | 1203.685 ms |

No human reviewed these proposals, and no external inference service was used. The grade CPU is the actual machine judge, not native model or held-out audit work. Strict cost per accept is undefined for every arm. The configured gate required at least two genuine strict first successes among the four sufficient cases; 0/4 leaves the criterion open. The next useful probe is a separately preregistered precise lookup instruction with fresh public cases, retaining the same authority and budgets and never overriding an output.

[Raw](qualification-raw.json) SHA-256 `226b0c7ceac9dbff75b51eaed34c1c11acb6ed7a17b2fafed00489d44abf9ed5`; [audit](audit.py) replays exact native tokens, independently verifies exact authorized file outcomes and rejects five altered receipt forms. Reproduce without further inference:

~~~sh
PYTHONHASHSEED=37 python -B audit.py "$QWEN_GGUF" qualification-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp qualification-summary.json -
PYTHONHASHSEED=91 python -B audit.py "$QWEN_GGUF" qualification-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp qualification-summary.json -
~~~

This is evidence of a bounded development model/format failure, not a policy comparison on unseen tasks or a production MCP result.
