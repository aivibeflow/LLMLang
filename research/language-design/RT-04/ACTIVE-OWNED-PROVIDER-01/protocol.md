# RT04-ACTIVE-OWNED-PROVIDER-01

type-provider-composition c2 at 055e6ea56938ee4a404549c6af979cbcfe85938e.
Test an owned record with an explicit receiver and invariant. Compare
admission, inferred effects, ownership transfer and typestate across
alternative representations and provider changes. Prior OWNED-PINNED-CALL-01
did not verify contracted moves. Use separate implementation source
847e5623efc607f5dd52b983de9e5094a5a744e1, ordinary HTTP MCP via
unified-conformance on Linux x86-64. Check create on default and research
baseline separately. No claim of production enablement.

## Matched inputs and disconfirmation

Provider vault owns Ticket, with copying forbidden. Compact has I64 phase,
I64 credit and Bool ready. Tagged adds leading I64 stamp 73. Require phase
in [0,1] at exit, ready at write and unchanged credit before/after. Start
phase 0 or 1 and ready true, with arbitrary credit. Provider v1 puts
source.phase in dest.phase. v2 also touches dest.credit without changing
it and sets dest.phase to 1. Both take explicit source and exclusive dest.
The consuming form returns source, shared form returns old dest.phase.
Client reverses slots, reborrows dest and forwards either the move or a
shared loan. Keep function contract plain in the principal cells, check
the required hash and the actual structure rules. Also try a stronger
function promise, mismatched passing mode, missing type, stale provider,
use after move, overlapping arguments, local owner move before call,
managed handle and C foreign signature. Test one copyable variant as
a separate admission control. Change provider to phase 2, transient false
ready and changed credit individually. Do not run a rejected publication.

Use two layouts x two versions x two modes. Verify each provider, wrapper
and committed selection. Rebind both operations and repin the same local
functions. Compare each cold import with its exact saved provider and
rebuild at O0/O3. For both initial source phases and opposite destination
phase check return, retained source after borrow, post-destination,
stamp and unchanged opposite signed credits independently. Require native
moved input refusal. If an ordinary route fails record first refusal and
exercise surviving cells independently. One matched run per cell, MCP
client default timeout, rustc 60 s and witness 15 s. Preserve adjustments
and failures. No statistical extrapolation.

Require exact call edges, ownership modes, inferred field accesses,
invariants, transitions, independent output checks and exclusion controls.
A stale verified pin, surviving illegal move, false invariant admission
or wrong output falsifies the comparison. Track nominal retyping, managed,
foreign and cleanup limits explicitly. No closure from mere execution or
inferred source effects alone. Mutate evidence for omission, duplication,
wrong role, stale selection, verdict and output. Keep unsupported separate.
