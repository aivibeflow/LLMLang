# RT-01 context for ordinary two-unit changes on existing CLI projects

- **Scope:** Stage 7 `agent-workflow-pilot` bounded context workflow;
  no global c2/c3 closure or semantic-vs-text comparison.
- **Baseline:** `eba4baacbc1186dfae121f380c049f173ed7a0e9`;
  unchanged maintained draft tree `42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`.
- **Experimental projects:** public whole Hello World and Echo packages,
  tested with pinned normal Linux x86-64 provider packages.

## Goal and causal contrast

The prior [whole-project text gate](https://github.com/aivibeflow/LLMLang/blob/2cd5166f5afe131696e0bc6e0a6a253a11224fd7/research/language-design/RT-01/PUBLIC-CALCULATOR-TEXT-ROUTE-01/REPORT.md)
found no equivalent supported text authoring route on this maintained tree.
The prior [incumbent readback pilot](https://github.com/aivibeflow/LLMLang/blob/fbd4f09e73ca8dc04d18932b29c1ddc4dfc75127/research/language-design/RT-01/AGENT-INCUMBENT-READBACK-01/REPORT.md)
observed real READ and EDIT operations in simple generated projects, not
a live edit of both existing implementation and contract. This separate
pilot asks about **matched context** inside the same ordinary semantic
workflow. Focused receives the exact current editable source and public
process cases. Expanded receives exactly those same contents plus factual
current signature, identity, binding-role, version and dependency metadata.
Neither arm receives the independent judge, revised expected outcomes,
other arm's outputs or its arm label in the brief. The two arms have the
same native model, limited action interface, tools and budgets, and no
external paid access.

The existing [Hello World](../../../../examples/0001-hello-world.md) project
must change to its public readiness greeting. The distinct public
[Echo](../../../../examples/0002-echo.md) project must separate arguments
with a bar while preserving bytes inside each argument, including existing
bars, whitespace and arbitrary byte values, final LF and errors. These are
purpose-built public change requests on existing whole projects, not
production commits or private benchmark assignments. A candidate needs two
pieces: an actual source payload choice plus its own complete changed
stdout contract values per affected scenario. The adapter cannot infer the
second piece from the first or remove cases. Allowing only that unique
source payload and existing case expectations is a constrained editing
trial; it is not unrestricted ability to engineer a project.

```mermaid
flowchart LR
  A["Exact public existing snapshot"] --> C["Fresh ordinary workspace"]
  C --> Q["Freeze and check baseline, positive and two one-sided controls"]
  Q -->|passed| F["Focused or same plus live exact graph"]
  F --> M["Native producer writes two separately checked units"]
  M --> V["Actual revision-checked apply, process verification and commit"]
  V -->|admitted| J["Isolated source/native judge"]
  V -->|refused or malformed| R["Same generic one-reply repair budget"]
  J --> D["Freeze development outcome before distinct public test"]
```

The prior source route failure remains in force. All stages here use
documented ordinary MCP calls. Tools and evaluator reset scratch on each
attempt, and artifacts are never published to a shared production catalog.

## Prior publication and initial diagnostic

1. Preregistered [protocol](protocol.json), original [cases](baseline-cases.json),
   [source and tool pins](pins.json), native behavior checker and eight gate
   controls at `c53b06bfd70b028ec8de58b6c011955b30e4bd24`, before any observations.
2. An initial ordinary run reached all controls. The extra native echo test
   exposed a prewritten expected-literal error: the existing bar inside
   one argument required one additional bar beyond the three inserted
   separators. The cloud reboot destroyed the exact original receipts
   before they were archived. That first run does not qualify the study.
   The reported diagnostic and one-literal prospective correction are
   recorded in [the amendment](gate-literal-amendment.json) at
   `4f962afaf41381c1c253304371d60c1e2c6c8ab0`. No model generation occurred
   before that correction. No prior immutable report was rewritten.
3. The actual producer router, pinned local model runtime and independent
   receipt attribution code were frozen at
   `b780f98385247b4719570f9e1f262e49a57b5f48`, before any live inference.

## Exact ordinary mutation qualification

The exact stock server was rebuilt byte-for-byte as
`54c44787f1867483036717251693a39d325849f6870aa89d5b8fac0329865d3a`
with the locked Rust 1.85.1/GCC 14.2.0 build. The corrected complete
[control summary](gate-summary.json) and original ordinary
[Hello](gate-hello-raw.jsonl.gz)/[Echo](gate-echo-raw.jsonl.gz) phase logs
were reachable at `7b358b0d7db1a9a878a1f784da9eaf95ef598c8a` before
starting any model generation.

| Public project | Existing and changed ordinary status | Independently observed native cases per positive build | Body-only and contract-only controls |
| --- | --- | ---: | --- |
| Hello World | TESTED_WITH_ASSUMPTIONS, 5 ProcessCases | 6/6 | Both refused commit at all 3 changed success outputs, unchanged catalog |
| Echo | PARTIALLY_VERIFIED_AND_TESTED, 9 ProcessCases | 10/10 | Both refused commit at all 5 changed outputs, unchanged catalog |

The two body+contract positive snapshots in the fresh ordinary daemon are
`0955d8eeb0fb03f3a792b0b8c1b0f08093de12e11cde6825a3e99dcb8f9a468a`
and `2b1c7a76b899c76a59c4f59f522960e2b80e5aefd9368c774a4946672bb8e745`.
The unchanged version-1 snapshots remain registered in every ordinary
catalog. The separate native judge invokes the exact built artifact as a
process, consumes stdout and stderr byte-for-byte, handles broken and full
output sinks, and checks the exact available status. Each positive build
also includes a separate extra case, so the four successful
baseline/changed builds cover 32 executions. They are scoped contract cases
and independent behavior checks, not claims of complete formal I/O proof
or a topically broad agent evaluation. The isolated judge receives only the
public project identifier, target policy, and artifact path, not the
producer context label. All refusal controls and their unchanged catalogs
are recorded; no negative control was built as a published candidate.

The [independent gate audit](audit_gate.py) cross-checks exact observed
ordinary source, the imported prior snapshot, workspace and revision,
provided/public contract case rows, required binding, exact commit refusal
or build, and independently expected native bytes. It rejects modified
native data and modified catalog-preservation evidence.

## Actual matched development and stop decision

The [development raw archive](dev-raw.jsonl.gz) and its independently
recomputed [summary](dev-summary.json) are reachable at
`fa3c601692c07946fd55eddc17050b5b34d2ba4c`. Actual acquisition used the
pinned CPU Qwen checkpoint and native sampler, same greedy settings and
context limit, and two actual replies per condition. The model was not
fed an accepted body or a list of candidate answers. The calibration
continuations for both projects encode both required units and fit the
registered output language; they are not model observations. The live
runner kept raw responses, exact prompts/token traces, current project
readbacks, and ordinary RPC inputs and responses. The independent live
audit recomputed the paired first-prompt equality after removing only the
expanded, current graph block, including matching actual source/contract
readback identities.

| Hello World development | Genuine replies | Source payload text | Contract reply behavior | Accepted |
| --- | ---: | --- | --- | ---: |
| Focused | 2 | Both select the intended greeting | Both repeat the old greeting in case text, misassign readonly or unknown case IDs, and do not supply the required exact changed rows | 0/1 |
| Expanded | 2 | Both select the intended greeting | Both end at `CASE T-0001-01` without the required value or remaining case rows | 0/1 |

All four replies really sampled a stop token inside the 224-position
budget; none was a timeout, fabricated zero, or successful body-only
submission. The adapter rejected them as `invalid-reply` before sending
an apply request because neither produced a complete representable
two-unit patch. The real preparatory imports/open/inspection requests
remain in the receipt; no live apply, test, candidate publication or
native independent execution occurred. That is a workflow outcome
attributable to these actual responses, not a Toolchain defect or evidence
that the ordinary authoring route cannot work. The separate controls
prove it can admit coordinated changes and reject either omitted unit.

| Development acquisition cost | Focused | Expanded |
| --- | ---: | ---: |
| Actual native forward positions | 1,240 | 1,583 |
| Sampled positions, including native stops | 302 | 32 |
| Live model wall, both replies | 30.380 s | 29.566 s |
| Ordinary RPC wall, both fresh workspace preparations/readbacks | 10.654 s | 11.046 s |
| Native candidate-evaluator wall | Not reached | Not reached |
| Cost per accepted change | Undefined (0 accepted) | Undefined (0 accepted) |

The tiny pair compares only this local model with these bounded contexts.
Its final paired difference is zero on one project but is not an
equivalence estimate or an arm latency ranking. More sampled output did
not imply correct work. Numerical values are observed wall or forward
counts, not API billing, retries with missing measurements, or costs of
held-out actions. Constructing and qualifying exact input programs was
kept separate from the measured live attempts.

**The preregistered development gate was not met.** Echo's ordinary
baseline and reference/negative controls are real, but the distinct Echo
exercise was never passed into model inference. No held-out performance,
relative ranking, adoption recommendation or global c2/c3 closure is
claimed. A later trial could qualify independent body and per-case
contract submission as explicit separate operations on fresh development
families before freezing and trying another held-out pair. This study
does not assert that such a workflow improves outcomes.

## Reproduce and audit

Use the exact stock server and package inputs pinned in [pins.json](pins.json)
and the pinned verifier/compiler environment already described for
[fbd4f09e](https://github.com/aivibeflow/LLMLang/blob/fbd4f09e73ca8dc04d18932b29c1ddc4dfc75127/research/language-design/RT-01/AGENT-INCUMBENT-READBACK-01/runtime-lock.json).
Use the public model lock in [model-lock.json](model-lock.json),
the pinned native sampler from the specified repository path, exact local
assets and a fresh scratch directory. No login or hardware beyond the
named local ordinary environment is necessary for archive replay. Example:

```sh
p=research/language-design/RT-01/PUBLIC-PROCESS-CONTEXT-01
gzip -cd "$p/gate-hello-raw.jsonl.gz" "$p/gate-echo-raw.jsonl.gz" > "$OUT/archived-gate.jsonl"
python3 -B "$p/audit_gate.py" "$OUT/archived-gate.jsonl" | cmp - "$p/gate-summary.json"
gzip -cd "$p/dev-raw.jsonl.gz" > "$OUT/archived-dev.jsonl"
python3 -B "$p/audit_live.py" "$OUT/archived-dev.jsonl" dev | cmp - "$p/dev-summary.json"

# Fresh controls, using the ordinary MCP tool environment.
timeout 1200s python3 -B "$p/gate.py" --source "$SOURCE" --server "$SERVER" --scratch "$OUT" --output "$OUT/gate.jsonl"
python3 -B "$p/audit_gate.py" "$OUT/gate.jsonl"
# Only after freezing a qualified preparation on the exact inputs:
timeout 1200s taskset -c 4-7 python3 -B "$p/live.py" --split dev --source "$SOURCE" --server "$SERVER" --scratch "$OUT" --output "$OUT/dev.jsonl" --model "$MODEL" --sampler "$NATIVE_SAMPLER"
python3 -B "$p/audit_live.py" "$OUT/dev.jsonl" dev
```

Do not run held-out under this frozen protocol unless fresh development
actually meets its preregistered gate; the archived development did not.
For new observations, compare categorical and token decisions separately
from clocks and session labels. Request and response checksums record the
exact projected bodies with their original digests; authorized headers or
private reasoning are never recorded.
