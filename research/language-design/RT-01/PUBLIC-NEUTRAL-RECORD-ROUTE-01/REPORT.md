# RT-01 neutral record grammar before public release edits

Stage 7 agent-workflow-pilot c2/c3 remain open. Exact integrated source:
848245533bd2979ae7fc65f5af3157510a13f7b8. The [prospective protocol](protocol.json),
input pins and controls were published at
158babab9b27c7ea7e8c5805ef7f7320119bfb4e.

## Separate scope and fixed causal boundary

The [previous existing-project context trial](https://github.com/aivibeflow/LLMLang/blob/79666e42288fdc82757b0ab261b6db33acf87484/research/language-design/RT-01/PUBLIC-PROCESS-CONTEXT-01/REPORT.md)
hit a genuine two-unit authoring failure in all four development replies.
Its gate is immutable; its vertical-bar Echo holdout was not reopened.
The [whole-project text gate](https://github.com/aivibeflow/LLMLang/blob/2cd5166f5afe131696e0bc6e0a6a253a11224fd7/research/language-design/RT-01/PUBLIC-CALCULATOR-TEXT-ROUTE-01/REPORT.md)
still does not authorize treating this as semantic-versus-text evidence.

The separate [frozen release roster](projects.json) places two disjoint
dev IDs on the entire existing Balance Transfer package: success marker
(four changed CASE outputs) and funds-refusal marker (two different CASE
outputs). They are not independent project families. The new prospective
holdout is a distinct public tilde Echo policy. The neutral grammar is
identical across any future context arms and encodes none of those cases.

```mermaid
flowchart LR
  A["Native shape grammar"] --> B["Real ordinary positive and negative controls"]
  B --> C["Matched dev on both release IDs"]
  C -->|fresh independent gate passes| D["Separate Echo inference"]
```

Only A was reached. Correct record syntax is not source contract,
publication, behavior, or live authoring evidence.

## Observations

The [neutral grammar](record.gbnf) requires a nonempty BODY line and at
least one complete CASE record but accepts arbitrary non-linebreak
payload text and general CASE identifiers. The model checkpoint was
opened for its pinned native vocabulary and grammar masks. Forward
execution and model decode were explicitly prohibited in the
[qualification utility](grammar_qualification.py), so this is native
shape acceptance, not generated content or completions.

The genuine native masks accepted all **five** syntax-valid probes,
including wrong payload logic, unknown CASE choices, incorrect values on
real CASE labels, and arbitrary punctuation. They refused all **five**
incomplete probes: BODY only, CASE only, truncated CASE, empty BODY,
and missing CASE value. The [native result](native-grammar-observed.json)
includes exact control classifications. The [independent pure record
checker](audit_grammar.py) reproduced those decisions from the frozen
strings and checked disjoint CASE sets and context budget fit.

| Prospective known answer, not model output | Tokens including stop | Limit |
| --- | ---: | ---: |
| Balance success-marker release | 98 | 384 |
| Balance funds-refusal-marker release | 65 | 384 |
| Echo tilde-separator release | 89 | 384 |

No code or contract semantics were built into allowed tokens. A future
ordinary adapter may reject wrong CASE IDs, malformed byte syntax or
out-of-scope edits, and ordinary process contracts and an independent
native judge still must reject wrong behavior even when the record is
syntactically complete.

## Stop condition and reproduction

The execution host reset again before a fresh ordinary control ran and
discarded its temporary exact stock server build and source checkout.
The persistent protocol and model vocabulary assets survived. The
[ordinary gate](gate.py) and [independent behavior checks](audit_gate.py)
remain prospective for these releases. The previous successful
qualification on a different release was not silently substituted.
No ordinary apply, verification, publication, development-model
generation or held-out generation occurred in this qualification.
Keep c2/c3 open and withhold acceptance, cost and ranking estimates.

A further acquisition first needs the pinned stock ordinary server,
its source and runtime identities, durable raw storage, and successful
fresh positive and two one-unit refusal controls for each new release.
Only a separately frozen successful paired development gate permits the
new Echo holdout. This result earns no global adoption credit.

With the frozen public GGUF, the pinned native llama-cpp-python runtime
and sampler from [model-lock.json](model-lock.json), reproduce just the
observed shape test without a server:

```sh
p=research/language-design/RT-01/PUBLIC-NEUTRAL-RECORD-ROUTE-01
timeout 240s taskset -c 4-7 python3 -B "$p/grammar_qualification.py" "$PUBLIC_MODEL" "$PINNED_SAMPLER" | cmp - "$p/native-grammar-observed.json"
python3 -B "$p/audit_grammar.py" | cmp - "$p/grammar-audit-summary.json"
```
