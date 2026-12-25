# RT38-PC99-SOURCE-CHAIN-01

Partial experiment for x64-m2-source-refinement c2 and c3 at
77ece82ea0c5914db87b1838e38d3eee32c27d0f. Can a common finite
state relation survive arbitrary sequences of the following projected
non-MCS operations, including reset/reuse and refusal? Compare with
the equations in [these files](upstream.sha256) under spec/abstract at
seL4/l4v 12c300e75bb0ca0c82f76496fafacd7e614c0aba. Use ordinary
hosted LLMLang via the baseline server. No kernel image tests.

Freeze the Cartesian fixture in this order. Four memory stages (fresh,
unmapped child, mapped child, spent without child), two endpoint
states (empty or sole blocked receiver), two receiver priorities
(250 or 255). One aligned normal 4096-byte untyped, one resolved CSlot,
one PTE, no aliases. Worker 1 competes with ready peer 2 at 252.
Commands numbered from zero in order

| Command | Fixture expectation |
|---|---|
| lookup | Null or page at resolved slot, even after revoke |
| retype | Only empty slot, resetting spent cursor before allocation |
| map | Only unmapped child |
| unmap | Existing page, unchanged if already unmapped |
| revoke | Empty or unmapped only, retain used offset |
| receive | Blocking worker on idle endpoint |
| send | Nonblocking non-call, deliver badge 7 to waiter or drop |
| choose | Highest available queue head |
| low, overflow, high | Set worker priority to 250, 256, 255 against MCP 255 |

Excluded transitions give local refusal with unchanged projection.
Range failure on 256 must preserve priority. No observation of register
payloads beyond badge or of post-switch execution. Test all 176 pairs
including unreachable combinations if any. Require Lean 4.36 kernel
proof of projected step agreement, trace closure, nonvacuity, exact
rendered bodies admitted and reimported, and full hosted outputs vs
independent Python oracle. One clean repetition. Budget per run 300s,
no search or held-out trials. Reject missing, duplicate, stale, wrong
input and altered result rows, and discriminate wrong cursor reset,
wrong wake and wrong priority choice. Preserve failed attempts.
Any mismatch, unknown or unproved obligation prevents corresponding
claim. Even success leaves both criteria open without upstream
correspondence, full coverage and provider discharge.
