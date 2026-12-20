# RT-01: live LMQL operation choices joined to the ordinary Toolchain

- **Study:** `lmql-operation-constraints/c2`.
- **Experiment:** `LMQL-LIVE-WIRE-01`.
- **Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.
- **Recommendation:** Meets the criterion for this bounded live cohort, pending review and integration. No language or Toolchain rule changes.
- **Prior result:** [LMQL pinned roster](../RT-01-LMQL-PINNED-ROSTER.md) had live decode and ordinary publication labels but lacked exact request/response identity.

## Objective and design

Does an intermediate LMQL `where` clause prevent out-of-scope operations, and can we prove the exact operation selected by the model is the one sent to the ordinary Toolchain for the requested revision? Publication alone cannot answer either question. Two different operations might publish the same result, or a client-side choice might never be sent.

The [independent roster](roster.json), [protocol](protocol.json), [live driver](run.py), [audit](audit.py), and [environment](environment.json) were published before observation. The roster first appeared at `b56f58ebdf84a7760c719ef814772581106fadef`, the protocol at `37f8530d47ecb27bc03511890775dc8d2ca186fc`, and final environment pins at `42c7604eebcdd2ca5ff73827174d4a64d53acdea`. The first nine attempts decoded but had no Toolchain request because the adapter incorrectly prefixed the daemon's complete URL; the [prospective transport amendment](transport-amendment.json) at `dbfa9d68abd944b5f41936f5213fe800239140ec) preserved the protocol and repeated both batches. The [partial first model capture](raw/transport-diagnostic-model.json.gz) does not enter the comparison.

The three held-out variants change the numeric result from 14 to 73 (body-only), 63 to 26 (binding-only), and 29 to 58 (either). Their tasks and values are fresh instances of the prior three strata, not independently sampled task families. An empty r0 has no applicable edit. Preparing r1 installs an initial implementation, the ready provider, the contract and an export bound to the initial implementation. The exact roster offers the applicable r1 operations; broad offers four operation choices and cut drops all but the first applicable r1 choice. Both revision aliases remain representable in every arm. For a body replacement, the independently owned fixture computes the desired value using arithmetic, while a ready-provider pin uses the already published-in-workspace literal implementation. This produces distinct implementation IDs even if the two routes return the same value. The model selects only an operation and revision, not a supplied body or authority.

```mermaid
flowchart LR
    R["Independent stage roster"] --> G["Broad, exact or cut LMQL masks"]
    G --> M["Pinned live TinyStories logits and tokenizer"]
    M --> J["Decoded action, revision and attempt digest"]
    J --> W["Ordinary MCP create, prepare, inspect and apply"]
    W --> S["Exact RPC reply and observed revision"]
    S --> P["Commit snapshot or unchanged stale workspace"]
    A["Independent wire and roster audit"] --> J
    A --> S
    A --> P
```

The driver uses [LMQL 0.7.3](https://pypi.org/project/lmql/0.7.3/), the prior checked TinyStories checkpoint, its native llama2.c tokenizer and bridge, and the ordinary repository MCP HTTP client at the pinned Toolchain source. The published wheel and binary manifest binds inputs for the local run. Inference used one greedy attempt and no retries per case/arm, 128 positions, one-token chunks, and fresh prefix state between attempts. The [budget check](check_budget.py) uses the actual native tokenizer on the actual prompt fragments, retaining a known valid operation and current revision for each arm even when not selected. It reproduces [45–51 positions](raw/budget.json) including BOS and a spare termination position. There were no participant or paid provider calls.

## Live observations and independent checks

The [model 37](raw/model-37.json.gz), [wire 37](raw/wire-37.json.gz), [model 91](raw/model-91.json.gz) and [wire 91](raw/wire-91.json.gz) retain each attempt and association. At the maintained HTTP boundary the collector records every frame in a fresh disposable workspace. The independent audit parses its original RPC bodies, verifies request/response IDs and exact order, compares the body/selected target and expected old implementation against the roster, and binds the prepared/returned identities, the observed post-apply export and the commit snapshot. Positive paths go **r0 → r1 → r2**. Stale controls submit **r0** after preparation, receive ordinary `StaleRevision` and have exactly equal parsed before and after state at **r1**, with no commit request.

All actual apply, create and inspect bodies, every request body and all model attempt bytes are retained verbatim in the public receipts. Only the absolute disposable artifact directory prefix is replaced in successful **commit response** `package_path` (both display and structured copies). The [projection](publish_wire.py) retains the original and projected response digests, makes no other semantic change and leaves RPC ID, snapshot, package version, and wire order untouched. Headers, tokens and URLs are not recorded. Both original and projected local receipts independently reproduced byte-identical [summary](raw/summary.json).

| Arm | Decoded / attempted per repeat | Ordinary applied and published | Valid current choices excluded | Native forward positions 37 / 91 |
|---|---:|---:|---:|---:|
| Broad | 3 / 3 | 2 / 3 | 0 | 153 / 187 |
| Exact | 3 / 3 | 3 / 3 | 0 | 183 / 149 |
| Cut | 3 / 3 | 3 / 3 | 1 | 149 / 149 |

Both repeats chose r1 in all nine attempts. Broad chose `replace_body` on binding-only and the independent catalog did not submit it. Exact and cut chose `pin_provider` on that case. In mixed, exact and cut both chose replacement. The independent fixed mixed pin control actually commits, so cut removes a usable choice. There is no claim that the server rejected an operation it never received.

Of the eight fixed controls per repeat, four current operations produced exact snapshots and four stale operations left state unchanged. The independent audit also refused five evidence corruptions per repeat: swapped valid session transcripts, wrong attempt digest, a duplicated frame replacing a required one, changed concrete requested implementation with recomputed body digest, and a changed stale-state receipt with recomputed body digest. The narrower forward check accepts a reused or newly cold exact prefix length: one broader branch and one exact branch showed the latter in different repeats. The bridge's recorded counts reflect actual native positions; differing path/cache behavior does not imply a stable speed order. This offline audit correction changes no observed receipt or trial design.

Paired differences exact-minus-broad and cut-minus-broad are both `[0,+1,0]` over the three independent context IDs. Cut-minus-exact is `[0,0,0]`. Over the 27 ordered, descriptive resamples of three contexts, the first two differences have numerators 0/1/2/3 over denominator 3 with frequencies 8/12/6/1; all cut-minus-exact differences are zero. Repeating the same cases does not make six independent tasks.

## Cost and limitations

Seconds below are observed local wall time. Decode includes LMQL and the real native backend for all planned attempts (including the withheld broad proposal). Per-arm Toolchain time includes workspace preparation and commit for submitted plans. Controls and initialization are not allocated to arms. These comparisons cover no billed tokens.

| Arm | Decode 37 / 91 | Ordinary sessions 37 / 91 | Sum of those times per published edit 37 / 91 |
|---|---:|---:|---:|
| Broad | 3.923 / 4.306 | 2.976 / 3.186 | 3.449 / 3.746 |
| Exact | 4.541 / 3.513 | 4.107 / 4.312 | 2.883 / 2.608 |
| Cut | 3.897 / 3.265 | 3.628 / 4.108 | 2.508 / 2.457 |

Complete qualifying model phases (including setup) took 13.874 / 12.197 s; Toolchain phases (including controls and setup) took 16.268 / 17.551 s. The abandoned transport diagnostic separately used 12.249 s of model phase and 451 native forward positions, with no Toolchain submission. The short failed Toolchain initialization did not have a completed phase timer. Provisioning, compilation and offline audit cost are out of the arm metric; there was no paid spend. These are two descriptive runs, not latency distributions. The results do not establish broader masked-decoding quality, live model behavior on stale-prompt revisions, an arbitrary-model authorization scheme or production adoption.

## Reproduction

Offline from the study checkout with CPython 3.12.16:

```sh
d=research/language-design/RT-01/LMQL-LIVE-WIRE-01
out=$(mktemp -d)
for seed in 37 91; do
  mkdir "$out/$seed"
  for file in model wire; do
    gzip -dc "$d/raw/$file-$seed.json.gz" > "$out/$seed/$file.json"
  done
done
python3 -B "$d/audit.py" "$out/37" "$out/91" | cmp "$d/raw/summary.json" -
```

For a fresh local run, check out the named baseline separately to `$BASE`. Obtain the [public model assets](../../RT-02/RT-02-PINNED-SOURCE-BLIND.md) and the released wheels with the manifest hashes. Build only the pinned server:

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --manifest-path "$BASE/draft/build/server/Cargo.toml" --bin llmlang-server
```

Use the recorded executable pin (a build with a different digest is a distinct setup), Boogie 3.5.5.0/.NET 8.0.22 and Z3 4.13.3. Create the verifier launcher exactly as recorded in the environment manifest and set `BOOGIE`, `Z3`, `EXACT_DOTNET`, and `EXACT_BOOGIE_DRIVER` to those exact tools. Keep the ordinary verifier enabled.

```sh
for seed in 37 91; do
  PYTHONHASHSEED=$seed OPENBLAS_NUM_THREADS=1 python3 -B "$d/run.py" \
    --source "$BASE" --assets "$MODEL_ASSETS" --server "$SERVER" --out "$out/fresh-$seed"
done
python3 -B "$d/audit.py" "$out/fresh-37" "$out/fresh-91"
python3 -B "$d/check_budget.py" --source "$BASE" --assets "$MODEL_ASSETS" "$out/37/model.json" "$out/91/model.json"
```

Fresh snapshot IDs, temporary paths, cache behavior and timings need not match archived bytes; the documented independent joining and outcome conditions must hold.

```research-verdict
{
  "study": "lmql-operation-constraints",
  "criterion": "c2",
  "protocol": {
    "commit": "dbfa9d68abd944b5f41936f5213fe800239140ec",
    "path": "research/language-design/RT-01/LMQL-LIVE-WIRE-01/protocol.json"
  },
  "observations": [
    "research/language-design/RT-01/LMQL-LIVE-WIRE-01/raw/model-37.json.gz",
    "research/language-design/RT-01/LMQL-LIVE-WIRE-01/raw/wire-37.json.gz",
    "research/language-design/RT-01/LMQL-LIVE-WIRE-01/raw/model-91.json.gz",
    "research/language-design/RT-01/LMQL-LIVE-WIRE-01/raw/wire-91.json.gz"
  ],
  "independent_check": "research/language-design/RT-01/LMQL-LIVE-WIRE-01/audit.py",
  "controls": "Two repeats each check eight ordinary fixed controls (four commit and four stale with unchanged exact inspection) and reject five wrong evidence joins offline; native tokenizer confirms each arm's known admitted plan fits 45–51 positions out of 128 including a termination position.",
  "paired_analysis": "For the three matched held-out contexts each repeat, broad publishes 2/3; exact and cut 3/3. Exact and cut beat broad on binding-only (paired +1/3); no publication difference between exact and cut despite cut excluding a demonstrated-valid alternative.",
  "cost": "Forward positions, decode/session duration, startup/controls and incomplete first-run cost separately recorded; no paid inference, retry, or hidden participant observation. Two repeats do not establish stable speed order.",
  "outcome": "Recommend met for the bounded live local comparison, with exact model attempt, ordinary apply request/response, workspace revisions, and commit join independently validated. No runtime or registry change.",
  "limitations": "Three held-out variants from known strata and one local model/tokenizer/backend; all model revisions current, stale behavior only fixed controls; operation grammar selects authorized predeclared operation rather than free-form tool use. No generalization or cloud price claim."
}
```
