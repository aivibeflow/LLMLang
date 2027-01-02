# Live authoring across three syntax profiles with a common trace oracle

- **Registry study ID** `syntax-profile-trials`, criterion c2
- **Experiment** INHERITED-PROFILES-01
- **Status** Complete for the observed live pilot, registration timing unverified
- **Outcome** A bounded matched syntax comparison
- **Baseline** `8b162e7541b5c85ab3c05909d80cb536e8c660c5`
- **Evidence type** Live inherited assistant replies and checked finite observations
- **Decision status** Exploratory. No production syntax selected.

## Problem and hypotheses

Equivalent source profiles can elaborate to the same graph and
still differ in which edits an assistant makes correctly. This study
asks whether a shared source, binding and trace oracle can compare
infix, JSON-tree and S-expression edits on equivalent live prompts.
An edit preserving the scalar value while violating the ordered event
contract falsifies the use of scalar checking alone.

## Prior art and alternatives

The [three-profile prototype](RT-31-CROSS-PROFILE-SPG-2026-11-24.md)
compares deterministic conversions on shared typed inputs. The
[production scalar study](RT-31-PRODUCTION-SCALAR-PROFILES.md)
checks exact storage, proof and executable behavior for scoped
ordinary submissions. The [context tokenization study](RT-31-CONTEXT-TOKENIZATION.md)
isolates input encoding cost before inference. Here the existing
three frontends receive actual assistant-authored edits. These are
the restricted research adapters, with no ordinary production
authoring or verification change.

## Formal model and assumptions

The three baseline expressions compile to the exact same graph.
Each edit starts from that expression with an alternate provider
selected by the shared catalog. P pins the true branch call to the
primary implementation. Q changes the false branch offset to an
unseen value for the earlier comparison. R reverses two equal-valued
call arguments, preserving every value while changing effect order.
S requests asynchronous cancellation and cleanup, outside the
supported expression vocabulary.

```mermaid
flowchart LR
    P["Same task and semantic scope"] --> I["Infix syntax card and same base"]
    P --> J["JSON-tree card and same base"]
    P --> S["S-expression card and same base"]
    I --> A["Isolated assisted edit responses"]
    J --> A
    S --> A
    A --> G["Pinned parser, elaboration and graph"]
    O["Independent value and ordered-event oracle"] --> V["Match 14 input observations per executable edit"]
    G --> V
```

Source syntax and the mechanically corresponding syntax card are
the compared variable. The task instructions, common JSON response
envelope, binding and case order stay fixed. The checker compares
both the exact graph and independent observations. It records
parsing, graph, semantic and unsupported dispositions separately.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result | Remaining work |
| --- | --- | --- | --- |
| c2 · Compare three live profiles with matched checks, uncertainty and counterexamples | A profile sees a different task or the wrong effect order passes the oracle | See the exact paired results and controls below. | Independent replicated matched batches, representative unsupported and held-out task families, and model pinning. |

## Experiments and method

The [protocol](INHERITED-PROFILES-01/protocol.json) appears with the
results at `51c6cc70`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify that the
reported `8d66d819` preceded the producer calls. The [syntax cards](INHERITED-PROFILES-01/cards.json)
and [prompts](INHERITED-PROFILES-01/prompts.json) were frozen in the same
commit. The [deterministic preflight](INHERITED-PROFILES-01/preflight.json)
checked each adapter on all three edit controls before acquisition. Initial calls use separate isolated collaboration children
without inherited conversation, tools or model override. The producer
budget is one call per profile and no repair. The checker reads exact
pinned adapters and the recorded prototype sources, and uses an
independently written arithmetic and trace oracle on seven signed
inputs and both branches. The R control preserves scalar results
but retains the wrong effect order.

## Results and evidence classification

| Profile | Live calls | Accepted supported edits | Matched observations | Unsupported task | Visible UTF-8 reply bytes |
| --- | ---: | ---: | ---: | --- | ---: |
| Infix | 1 | 3/3 | 42/42 | Declared unsupported | 378 |
| JSON tree | 1 | 3/3 | 42/42 | Declared unsupported | 607 |
| S-expression | 1 | 3/3 | 42/42 | Declared unsupported | 492 |

The [capture](INHERITED-PROFILES-01/live-replies.json) preserves the
exact first replies and sent prompts. All nine supported edits match
their expected exact graph. No profile has a parse, graph or semantic
failure in the live replies. For every profile pair, all three tasks
agree on acceptance with zero discordances. Observations are paired
within each shared task and reported descriptively. Each profile has
one independent generation batch, so neither a variance estimate nor
a confidence interval for a syntax effect follows. Visible UTF-8
reply sizes include the response envelope and formatting and do not
estimate inference tokens or cost. A table conveys the categorical
and exact byte counts without a chart.

### Negative results, rejected options and UNKNOWN

Every profile's parser refuses a malformed offline input. The unedited
base used as R preserves values in 14 of 14 observations and changes
effect order in seven. These are controls on the checker. They do not
count as live model failures. An unsupported case stays outside the
accepted-edit denominator.

## Limitations and threats to validity

Three task outcomes in one reply share one inference context.
Per-task pairing is descriptive. There is no independent
replication within each arm, model fingerprint, timing or token
billing. The study cannot support a causal estimate of syntax
choice or an inferred advantage for another task distribution.
The shared expression language excludes declarations, generic
types, ownership and asynchronous cancellation. The finite
semantic oracle checks observations on its exact input roster.

## Decision boundary and recommendation

Keep the matched probes and explicit unsupported disposition as
a pilot for profile comparison. The next test should run several
independently randomized batches per profile with interchangeable
held-out edits, exact recorded producer settings and paired
batch uncertainty. The registry criterion remains open at
that wider scope.

## Draft impact and traceability

This study advances [PLAN §7.9](../../../PLAN.md#79-ai-oriented-syntax-experimentation-and-mcp-session-observability-rt-31)
without changing [ADR-022](../../../draft/adr/022-syntax-dialects-and-shared-semantics.md).
The [Stage 7 registry](../../research-management/registry/stage-7.json)
tracks the outstanding live comparison scope.

## Reproduction and quality-gate review

The [checker](INHERITED-PROFILES-01/check.py) uses CPython 3.12.14,
Git 2.56.1 and the repository's pinned archived adapters. The
[receipt](INHERITED-PROFILES-01/evidence.json) records exact message
and graph digests. Replay requires no new live call.

```sh
study=research/language-design/RT-31/INHERITED-PROFILES-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" | cmp - "$study/evidence.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --preflight | cmp - "$study/preflight.json" || exit 1
done
```

Q1–Q3 cover exact task identity, pinned adapters and evidence classes.
Q4 checks malformed syntax, effect-only divergence and observed
outcomes separately. Q5 retains unsupported scope and design limits.
Hosted rendering and separate human review remain pending.
