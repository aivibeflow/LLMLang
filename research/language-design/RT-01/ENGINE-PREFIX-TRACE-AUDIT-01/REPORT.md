# RT-01 — Independent admission of paired prefix trace counters

**Study:** `vllm-sglang-prefix-reuse/c3` (open). **Outcome:** the offline receipt checker passed its frozen controls. Neither engine ran. No throughput, latency, reset success, attention-work savings or preference between engines was measured.

The [paired streaming driver](../RT-01-ENGINE-PREFIX-TRACE.md) retains raw usage and first-text timing for each request. A reset HTTP 200 with absent cold hit telemetry is not an observed zero. Dropping such pairs would also change the denominator. To preserve the distinction, the independent [consumer](audit.py) classifies all structurally valid pairs and refuses conflicting or incomplete evidence. It imports no producer or model code. It compares first streamed text, not first token, and counts response-text disagreements independently of cache observations.

**Prospective inputs.** The parent baseline was bc31783af0a3a690fe7b2d70046ba52172c9eb74. The [protocol](PROTOCOL.md) was published as 80d232025a635cac9315dd83cc1b72037da558ab. The exact checker and deterministic [fixtures and mutations](controls.py) were published in f85388221364593064d3f0387cdf6abe6d225a22. The PR head and three file blobs were checked before executing the controls in a clean checkout of that revision. No retrospective protocol amendment, engine install, held-out input or model request was needed.

| Synthetic control | Expected and observed disposition |
| --- | --- |
| Complete 7 trials × 2 scenarios × 2 engines | All 28 pairs had a cold zero and warm positive count; all 14 four-response groups agreed on text. |
| Omit cold or warm telemetry, report a cold hit, or report a warm zero | In each of four separate rosters, exactly one pair was reclassified and 27 remained in the positive category. No pair was dropped. |
| Change only one decoded response | One four-response group disagreed; this is not a cache-counter failure. |
| Omit, duplicate or reorder a row; substitute a request/schema; forge a projected count, rate or median; use a boolean count or impossible event time | Each of ten mutated inputs was refused. The [receipt](evidence.json) records the rejection reason. |

The fixture's signed-off trial order, 192 synthetic warm hits and two completion tokens were generated rather than sampled. The checker instead reads raw usage per row, recomputes rates and medians, and checks the caller's expected hashes. Two hash seeds gave identical JSON using CPython 3.12.16. The table substitutes for a chart because the observations are classifications, not timing measurements.

Run in this directory:

```sh
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B controls.py > "$out/$seed.json" || exit 1
  cmp "$out/$seed.json" evidence.json || exit 1
done
```

For a future captured driver receipt run `python3 -B audit.py receipt.json pins.json`. Supply the expected SHA-256 values of the two canonical request byte streams (keys `free`, `schema`) and the exact schema file (`schema_sha256`) from the frozen input configuration, **not from the receipt being checked**. Synthetic pins must never be used for live evidence. This checks consistency, not authenticity: separately bind engine binaries, tokenizer, weights, flags, hardware and instrumentation. Obtain true first-token time, decoded token IDs, and post-hit reset observations separately. The checker does not independently prove those properties; the original matched live comparison remains necessary.
