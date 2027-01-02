# RT31-LOCAL-EDIT-01 prospective protocol

For syntax-profile-trials/c2 under ADR-022, does changing only the starter
surface change exact acceptance by one local learned editor? Any discordant
supported pair falsifies equal sample performance. No ranking or closure
from this narrow pilot. Base 1233bb1dc2c38873df7735e62ec8f39e9300a982.
Reuse RT31-NATIVE-UNMASKED-01/backend.py and its protocol.json backend
blob set unchanged. CPython 3.12.14 standard library, Linux CPU, one thread.
No downloaded weights, endpoint, tools, reasoning setting or assistance.
LocalEdit/1 is a new statistical baseline, separate from the prior LLM arms.

Train from scratch for each call on identical pooled single edits generated
by run.py. No competing models. Prompt is the ordered request and live
rendered starter. Return a full replacement preserving everything else or
UNSUPPORTED. Only the rendering varies. No syntax-aware decoding or retry.
The model can copy, substitute learned tokens or copy the first request
number, and can refuse. It cannot insert or delete tokens. All golds fit
that edit class. Sealed from model input by isolated stdin-only data flow,
not a hostile-code sandbox. No evaluator code, targets, scores or history
are provided to the producer. Commit the development selection before
opening the heldout split. Publish both phases on the dedicated branch.

cases.json fixes split and within-family order. Seed 3125 shuffles three
arms per task. One cold process per slot. Require at least one accepted
supported edit per profile in development or stop. Before each phase
check canonical graphs, independent arithmetic and event order for seven
signed inputs and both branches, malformed, stale, equal-value reordered
and unsupported controls. Exact raw grade only. Byte tokens, 2048 prompt
plus 512 response bytes including one end marker, 10 seconds per process
including fitting, maximum 39 calls and 390 process-wall seconds, no fees.
Timeout, cap or crash fails, missing slots invalidate phase. Record wall
and child CPU including failures and unsupported, separate evaluator time.
Freeze outputs before judging. Report right minus left acceptance, losses,
gains and central 95% nearest-rank percentiles of all 256 resamples of
four paired compound families, two variants each. Unsupported separate.
Families share primitives, so intervals are descriptive. No inference to
other models, human editors, arbitrary edits or production tasks.
