# Exact selected libm obligations

On both File and SQLite, the focused run regenerated **all 388 IDs** of
linux-core libm `a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`.
It verified 155 and left 233 UNKNOWN. The package remained UNKNOWN and
commit failed on each store. The [record](implementation-080-selected-float.json)
lists both sets, the recorded run IDs for each successful cold check,
toolchain and cache counters, the floating premises and the rejected model.

## Reconciliation

The [previous exercise](implementation-080-extended-float.md) had 388
check occurrences across twelve workspaces, with 378 distinct IDs. The
full selection has 388 distinct IDs. A diagnostic join removed only the
obligation ID and context hash to compare endpoints. This was never used
to authorize a proof. Identical IDs also required identical complete rows.

| Comparison | Active IDs | Isolated IDs | Active verified here |
|---|---:|---:|---:|
| Identical direct compatibility | 69 | 69 | 27 |
| Same body endpoint, different context | 58 | 93 | 42 |
| Same implementation/public contract, different context | 54 | 54 | 46 |
| Other body endpoint | 74 | 54 | 23 |
| Other public endpoint | 89 | 54 | 17 |
| Other compatibility endpoint | 44 | 54 | 0 |

The 54 synthetic callers add their own bodies, interface refinements
and calls. Some provider bodies occur in several different isolated
contexts. The endpoint comparison cannot distinguish individual alias
bindings with the same implementation and public contract. The actual
refinement hash includes the binding.

* [Direct compatibility](../src/server/obligations.rs) uses the language
  version and registry, both provided hashes and the dependency list.
  The record includes caller, callee and required contract. A bound
  call uses the resolved binding in the context instead of that list.
* For floating bodies and public refinements,
  [projection_input and obligation](../src/server/verification_runs.rs)
  bind the revision name, manifest, selection, semantic tables, resolved
  compatibility graph, selected dependency publications and Linux target.
  The body includes its contract and a public refinement includes its
  binding. Adding wrappers or omitting unrelated publication rows changes
  the projection even for a byte-identical provider. The 112 active
  endpoints shared with different contexts therefore required fresh
  projection. The other 207 unmatched active IDs lack an isolated endpoint.
* The recorded run toolchain changed from `1d16d58495fe…` to
  `3b53f2fe930d…`. The historical 1,519 attempts supplied no proof here.
  The narrow floating receipt uses the complete current typed job,
  language, registry, server and solver fingerprint, host, environment
  and scheduling constants. Reuse also checks the current direct or
  bound summaries. Twenty cold floating checks recorded direct summaries.
  No new hardware, foreign, or certificate premise was introduced.

## Focused execution

Code `2c93c24d6014a23458ce7176d56e612b4671909b`, based on
`931ea8a85b031da9c5c73f96371cb512d84d7974`. In the unpublished
unified-conformance server only, **LLMLANG_FLOAT_PROOF_FOCUS** accepts
comma-separated lowercase implementation hashes. A bare pin selects
its jobs including its outgoing call refinements. A `public:` prefix
selects only that implementation's public refinements. The selection
is process-local and part of the existing environment fingerprint.
With no setting, normal scheduling is unchanged.

The driver uses ordinary import, open, verify and raw workspace inspection
on disposable copies. Every unselected floating job is prepared and
reported UNKNOWN before receipt lookup. It contributes no summary, proof,
or extra deadline credit. Full revision admission and other backends
remain active. Focused attempts write genuine partial history to the
draft, so use a separate state directory. The driver checks fresh run
IDs against the pre-existing publication IDs on each pass.

| Phase | File seconds | SQLite seconds | Direct Z3 starts per store | Verdict hits / misses |
|---|---:|---:|---:|---:|
| Cold | 33.734 | 28.905 | 440 | 0 / 133 |
| Warm | 6.662 | 4.608 | 0 | 133 / 0 |
| Restart | 6.329 | 7.659 | 0 | 133 / 0 |
| Wrong binding | 7.292 | 5.367 | 5 | 132 / 1 |

Seconds measure verify only. The 122 selected floating checks consist
of 43 body proofs, 52 public refinements and 27 call refinements.
They cover typed conversions, F80 rounding/sign, FP8 roots and word
operations, and the two wide root providers' public refinements.
All 122 reused exact local receipts on warm and restart. Eleven other
local history hits belong to the ordinary platform checks. The unchanged
platform backends contributed 22 body and 11 public records to the 155.
No package-history hit or certificate replay is claimed.

Of the 319 previously unmatched IDs, **128** now have fresh exact
evidence in this run, including 33 platform records. Forty-two of
the prior 69 identical compatibility records were outside the focus.
The remaining 233 UNKNOWN records comprise 67 body, 80 public and 86
compatibility IDs. This count is specific to the current execution.

## F80 square root and controls

The selected provider `2dc8e188e8b3…` proved the implication from
provided `b08a5d3f7fa1…` to public `5da180de7856…` for both aliases,
obligations `3c21c2ae43bb…` and `5c40891008f0…`. The publication
has **no incoming edge** to this provider. A synthetic forwarder would
change its revision. The reverse implication from six public rules
to 98 strong clauses is not established. Its independent body
`60b34b5813c8…` and four outgoing calls remain UNKNOWN here. No
caller can consume that missing proof. The earlier limb experiment,
historical 131/134 coverage and full-package deadlines stand.

A stale expected implementation failed with Conflict without changing
the revision. Rebinding the FP8 E4M3FN root to the selected absolute
value implementation preserved the signature but failed the new
public refinement. At bits 0x41 (2.25), absolute value returns 0x41
while the root is 1.5 (0x3c). Both stores independently rejected it.
Only the 113 direct compatibility IDs survived this revision change.
The unchanged 121 floating queries still reused local evidence. Commit
was refused both on the wrong binding and on an untouched partial run.

## Reproduction

Use a locked unified-conformance release server with Z3 4.13.3 and the
test and bootstrap modules on the Python path. OUT must be fresh.
The optional isolated directory contains the earlier groups' raw
obligations.json files. Omit the flag to run only the selected checks.

```sh
for store in file sqlite
do
  python -B tools/bootstrap/check_selected_float_proofs.py \
    "$SERVER" "$OUT/$store" "$store" --isolated "$EXTENDED_GROUPS"
done
```

The floating_native and floating_terms Rust filters passed 11/11
including ignored tests. Unified coverage passed. No full-package
solver campaign, grouped FP8 contention replay or release matrix ran.
