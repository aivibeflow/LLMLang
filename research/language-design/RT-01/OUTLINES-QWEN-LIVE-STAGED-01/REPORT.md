# RT-01 — Native Outlines schema-origin development qualification

**Registry:** `outlines-typed-schemas/c2` remains open. No held-out cases produced or examined.

The [prospective lock](protocol.json) at `54561c9afe6dbea1f307c3b31c1ded18084e41a2` preceded two actual native CPU model calls on each of four fresh staged graph edit tasks. The Pydantic and independently handwritten sources compile through real Outlines 1.3.3 / Rust core 0.2.14 into separate indexes over the exact native Qwen 1.5B vocabulary. The actual index's allowed IDs determine the selected native argmax at each position. The two generated regexes are identical; both routes emit byte-identical exact payloads in 4/4 matches and complete with a real native stop. Grammar and independent reader acceptance are 4/4 per source, but only 1/4 pairs implements the issued edit.

In three failures Qwen adds an unissued `edge_` prefix to both selected and updated edge IDs. This is syntactically accepted by both arms, but denied by the [separate graph judge](judge.py) because the requested edge was not selected or changed. No string is rewritten, no model failure is replaced with a manual input and no held-out cases were released. The positive gate froze at 1/4 below the preregistered 2/4 threshold.

The four actual calls per arm use 653 input positions and 152 output positions including EOS, with 21.469 / 23.338 s wall for typed / handwritten. The nested index/allowed-selection intervals are 2.804 / 3.659 s, not additional to inference wall. Index build was 1.268 / 1.329 s, native setup 2.002 s separately. Wall variation on this single local run does not imply a tuning or speed choice. Known native continuations fit in at most 38 of 144 positions including EOS.

[Raw data](qualification-raw.json) SHA-256 `0b610f7ea752546340c706748a61b372834e534add551430e0ef8c70fb8f1c29`; [audited results](qualification-summary.json) verify exact canonical token bytes and all selected transitions, a structural extra-key refusal, independent scope/binding/order negatives and six altered receipt refusals. The separate [audit](audit.py) replays native decoding and package-backed indexes without new inference. Use the locked dependencies and:

~~~sh
PYTHONHASHSEED=37 python -B audit.py "$QWEN_GGUF" qualification-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp qualification-summary.json -
PYTHONHASHSEED=91 python -B audit.py "$QWEN_GGUF" qualification-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp qualification-summary.json -
~~~

This is a bounded development result, not held-out c2, a production semantic proof or evidence about external inference costs. A separately preregistered future qualification can make the exact edge literals explicit without modifying emitted bytes or the independent graph rule.
