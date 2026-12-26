# RT-01 — BAML qualification with no concrete example values

**Registry:** `baml-client-parsing/c2` stays open. No held-out cases, retry calls or closure verdict.

The [previous prospective gate](../BAML-QWEN-STAGED-LIVE-01/REPORT.md) failed on both semantic mistakes and fencing. This separate [preregistration](protocol.json) committed at `24ba8525caeccc71c0ea13b47f1f05ee8463a0ca` replaces concrete sample values with uppercase type placeholders and explicitly names effect order in [four fresh development briefs](qualification.json). The instruction for bare JSON specifies both boundary characters. Model, native runtime, released BAML `b.parse.Propose` entry point, strict JSON reader, stage judge, budgets and positive rule otherwise stay the same. No raw bytes were forced or stripped before either client's parse attempt. The first study was not rescored.

| First attempts | BAML | Strict JSON |
| --- | ---: | ---: |
| Parsed | 4/4 | 0/4 |
| Independently accepted | 4/4 | 0/4 |
| Accepted, requested bare | 2/2 | 0/2 |
| Accepted, requested fenced | 2/2 | 0/2 |

All four live model replies contain exactly one observable JSON fence, including the two requested bare. The independent witness validates and extracts only this framing for diagnostics; the strict route still receives and refuses the original returned bytes. The four BAML projections preserve ticket, stage binding, stage scope and ordered effects versus this witness, with zero changes. The exact known bare controls pass strict and BAML on every task; the fence controls pass only BAML. The independent oracle rejects wrong target, wrong binding and reversed order when introduced in a well-formed input. None of these synthetic controls count as native proposals.

Despite semantic improvement in the new development cohort, the predeclared at-least-one joint actual acceptance did not occur. The four attempts consumed 889 input positions, 331 emitted positions including stop, 1040 UTF-8 bytes, 32.637 seconds summed inference wall and 127.374 processor seconds. Cold model/tokenizer setup is a separate 3.320 seconds. Shared calls: four, no retries. Known valid answers fit at most 50 of 160 generated positions. The two different task cohorts do not identify a direction or causal size for the prompt change.

[Raw receipt](qualification-raw.json) SHA-256 `5a25968decc395bdc125b423af9ebcb8bc575d4d99c393df604b5cbed39308e1`; [audit](audit.py) reproduces [summary](qualification-summary.json) and refuses six altered ledgers. The reported byte streams are retained even on strict refusal. No remote model API or billed inference took place.

~~~sh
baml-cli generate --from baml_src
BAML_LOG=off PYTHONHASHSEED=37 python -B audit.py qualification-raw.json | cmp qualification-summary.json -
BAML_LOG=off PYTHONHASHSEED=91 python -B audit.py qualification-raw.json | cmp qualification-summary.json -
~~~

To proceed without weakening the gate, use a prospectively assigned actual bare/fenced native generation condition (or a separately qualified producer whose exact bare reply can pass both checks). If a controlled generation condition shapes presentation, disclose it as such; its held-out comparison cannot estimate unconstrained fence prevalence. No claim of production LLMLang publication, semantic normalization benefit, or retry savings can be made here.
