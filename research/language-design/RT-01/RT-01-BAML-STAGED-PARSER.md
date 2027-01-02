# RT-01 generated BAML parsing of staged edits

- **Registry study:** `baml-client-parsing`
- **Experiment:** BAML-STAGED-PARSER-01
- **Baseline:** `9048fc90632ccc58660bcb3f3eebf4dd26ed01c6`
- **Decision status:** Research evidence

The [BAML scalar replay](RT-01-BAML-SCALAR-REPLAY.md) finds that typed parsing can discard a conflicting duplicate field or recover a partial reply. The BAML client criterion in the [model-assisted authoring registry](../../research-management/registry/model-assisted-authoring.json) also asks whether normalization changes binding, allowed scope or ordered effects. This study measures that deterministic part on exact public inputs. Live replies, held-out tasks, retry costs and production publication remain separate.

## Recorded comparison

The design and receipt first appear together in `392073a0`. Published
history cannot verify their ordering.

The [frozen scope and falsifiers](BAML-STAGED-PARSER-01/preregister.json) define 68 fixed replies constructed from the [RT-31 staged corpus](../RT-31/RT-31-STAGED-AUTHORING-CORPUS-2026-11-25.md). The corpus supplies three two-step tasks in four syntax profiles, with independent public expectations for intermediate values, ordered events and changed graph selections. The comparison fixes the issued task and profile outside either parser. Each candidate carries a task, a profile and a list of stage objects with one source string and one binding each.

The experiment generates an ordinary BAML 0.226.3 client from [the staged type](BAML-STAGED-PARSER-01/baml_src/main.baml). It calls the client's supported synchronous `b.parse.Propose(raw_reply)` route directly. The independent strict reader parses the same bytes, refuses duplicate keys at any nesting level and requires the exact field set. The BAML route returns a typed ordered sequence. The strict route is a possible admission check for the original bytes before any normalization. It deliberately excludes Markdown fences and other material outside a JSON object.

```mermaid
flowchart LR
    Raw["One exact public reply"] --> Strict["Strict response parser"]
    Raw --> BAML["Generated BAML response parser"]
    Strict --> Scope["Check issued task, profile and stage count"]
    BAML --> Scope
    Scope --> Graph["Admit each stage using the pinned SPG fixture"]
    Graph --> Tests["Check result, ordered effects and changed slots"]
    Tests --> Outcome["Record each stage disposition"]
```

The arrows keep parsing separate from the experimental SPG gate. The runner derives the three tasks' expected results, ordered event labels and selection slots separately from the prior gate's expectation code. It uses the pinned fixture for parsing, graph admission and interpretation. Each admitted stage is evaluated on seven integer inputs and both Boolean branches. For example, the effect-order task always returns zero on the true branch, and its first change requires `right`, `left`, then `compute`. A candidate that keeps the original order has the same value and fails the trace check. The runner cross-checks its decisions with the earlier gate on all well-formed, correctly issued input sequences.

## Results

Both parsers project exactly the same task, profile, stage sequence, bindings and source strings on all 52 strict-valid replies. Those rows include the 12 reference replies, 24 existing semantic controls, 12 reversed stage lists and four wrong-task envelopes. Both routes accept all 12 references, refuse all 24 semantic controls at their archived boundaries, reject all 12 reversed stage lists at stage one's value check, and refuse the four wrong-task envelopes at the issued-scope check.

| Raw reply family | Rows | Strict route | Generated BAML route after the independent gate |
| --- | ---: | --- | --- |
| Public canonical references | 12 | 12 accepted | 12 accepted |
| Public semantic controls | 24 | 24 refused | 24 refused at the same boundaries |
| Same stages in reversed order | 12 | 12 refused at stage one | 12 refused at stage one |
| Neighboring task ID | 4 | 4 refused at issued scope | 4 refused at issued scope |
| Fenced correct reply | 4 | 4 refused during parsing | 4 accepted |
| Duplicate binding with valid first value | 4 | 4 refused during parsing | 4 accepted |
| Duplicate binding with invalid first value | 4 | 4 refused during parsing | 4 value failures at stage one |
| Duplicate source with wrong effect order in first body | 4 | 4 refused during parsing | 4 trace failures at stage two |
| **Total** | **68** | **52 parsed, 12 accepted** | **68 parsed, 20 accepted** |

The 16 BAML-only parses show two different classes of normalization. A fence leaves the recovered values unchanged. A conflicting duplicate inside a stage chooses a binding or body that the other occurrence contradicts. The BAML parser retained the first occurrence in all 12 duplicate controls. When the first binding is the expected one, the semantic gate accepts the normalized sequence while the raw envelope remains ambiguous. When the first body loses effect order, the unchanged values pass and the trace check refuses it. An acceptance rule that requires unambiguous raw JSON needs a raw admission check in addition to artifact verification. A policy that admits specific presentation wrappers can treat them separately from conflicting fields.

## Reproduction and scope

Use Git, CPython 3.12.14 and the prepared BAML 0.226.3, Pydantic 2.13.4 and Pydantic Core 2.46.4 dependencies. The [runner](BAML-STAGED-PARSER-01/check.py) verifies tracked source inputs at `9048fc90632ccc58660bcb3f3eebf4dd26ed01c6`. The [receipt](BAML-STAGED-PARSER-01/evidence.json) records the exact raw reply, both projections and dispositions for each row, plus the BAML native runtime and generated source hashes. Two hash seeds produced byte-identical receipts. The diagram was reviewed against the runner, with hosted rendering outside local validation. This categorical replay collected no timing, token counts or charged costs.

```sh
study=research/language-design/RT-01/BAML-STAGED-PARSER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONPATH="$BAML_DEPS" BAML_LOG=off PYTHONHASHSEED="$seed" \
    python3 -B "$study/check.py" > "$out/baml-staged-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/baml-staged-$seed.json" || exit 1
done
```

The generated parser is a normal supported entry point for already returned text. No model request, transport, production Toolchain call, private variant or participant output was used. The semantic observations concern the bounded public staged interpreter, with the live registry criterion still open for identical held-out replies, verified production edits and cost accounting.

## Quality review

The experiment traces its raw inputs and generated client to exact
identities. The independent arithmetic, ordered-event and binding
expectations give a second check of each delivered sequence. Negative
controls exercise wrong task, order and nested duplicate fields. The
declared semantic and live scope remains visible in the findings.
Separate technical review and hosted diagram rendering remain open.
