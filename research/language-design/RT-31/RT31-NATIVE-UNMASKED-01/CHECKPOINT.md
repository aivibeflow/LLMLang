# RT-31 — Interim native free-authoring qualification checkpoint

**Registry:** `syntax-profile-trials/c2` remains open. This is an interim development checkpoint, not a held-out comparison or final judgment on the gate.

The [preregistered protocol](protocol.json) at `6e2fa8ed5dd7472b326b37b0718d17b969c07c08` pins the three existing research profile renderers (`infix/1`, `json-tree/1`, `s-expression/1`), the real shared SPG evaluator and an independent arithmetic and ordered-effect oracle. It uses genuine Qwen 1.5B CPU greedy generation rather than a finite candidate list or constrained grammar. No output prefix or answer enumeration is used. The only compared factor is the jointly rendered syntax form and corresponding mechanically generated syntax card. Plain raw and the same bounded one-fence presentation rule are logged separately.

The exact known edits and a same-value wrong-effect control pass the prospective parser/semantic preflight in all three profiles. This checkpoint covers just the first development task, `dev-shift`, completed for all three parser profiles. The request was to change only the false branch's integer offset while preserving the remaining value and effects. The infix model attempted the fallback subtree alone, the JSON tree altered the true-branch arithmetic as well, and the S-expression did not implement the full required semantics. All three exact produced sources are independently refused for values; each subsequent allowed repair genuinely emits `UNSUPPORTED` for this supported case. No completed reply is synthetically filled. Unsupported-case competence and the remaining development task are not measured by this checkpoint.

| Completed calls only | Input positions | Emitted including stop | Native forwarded | Local wall s | Process CPU s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Infix, first + repair | 482 | 15 | 495 | 40.707 | 95.800 |
| JSON tree, first + repair | 641 | 59 | 698 | 282.578 | 716.164 |
| S-expression, first + repair | 581 | 19 | 598 | 158.498 | 393.354 |

Six completed calls total 481.784 s model wall; none independently accepted. The first JSON-tree call alone completed with 55 emitted source tokens and 263.482 s wall. Under these recorded local resource conditions an untimed host-speed comparison is not warranted. Issued but unfinished work is outside the table, not treated as zero cost. No held-out task has been authored, no gate threshold relaxed, and no criterion verdict supplied.

[Exact completed-call checkpoint](qualification-checkpoint-raw.json), SHA-256 `73167f3a44c88b3ace48cfa73a5791148705a28753c18892cd95d65980c6f746`; [independent replay](audit_partial.py) reconstructs model/predefined-answer token paths without inference and uses actual pinned parser plus independent checker again. [Outcome and cost summary](qualification-checkpoint-summary.json) compares byte-for-byte under two Python seeds:

~~~sh
PYTHONHASHSEED=37 python -B audit_partial.py "$QWEN_GGUF" qualification-checkpoint-raw.json --native-site "$PINNED_LLAMA_SITE" --repo "$LLMLANG_CHECKOUT" | cmp qualification-checkpoint-summary.json -
PYTHONHASHSEED=91 python -B audit_partial.py "$QWEN_GGUF" qualification-checkpoint-raw.json --native-site "$PINNED_LLAMA_SITE" --repo "$LLMLANG_CHECKOUT" | cmp qualification-checkpoint-summary.json -
~~~

This is scoped evidence with published chronology, not proof about unbounded source generation, profile adoption or comparative host speed.
