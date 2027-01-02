# EXACT-CALL-REFERENCE-01 preregistration

RT-32 spg-lean-translation/c3, exploratory only. Base 7f6d0362835251c33394d31409536511716800a8.
Can isolated signed test evidence distinguish issuer lifecycle and exact consumed
premises even where native call identity and query remain invariant? Leave c3
open without a maintained authenticated transition and consumption operation.
No service writes or product credentials. This text fixes the design before measurement.

Use sibling STORED-CALLEE-ISSUER-01/evidence.json ordinary_spg and
STORED-CALLEE-CHECKER-REPLAY-01/{evidence,exact-37,exact-91}.json only.
Recompute context, call d788bb5d7c6c63ffd447b582a0b2dfcdd82e75d0327c96679cc11d97487a12dd,
both scalar aliases from implementation and required contract, raw Boogie digest
06e78abc57598a4f115a195cbe8bb2f819844bdcbfd089f997ea04c1a7349a6c,
body, call and ensures correspondence and both versioned bindings.
Check generated Lean 4.36.0 literal pair (value, error), modular caller using
both value and zero error, composition and empty axiom lists. Reject a changed
literal and omission of each necessary premise. Bind executable, source,
role, edge, query, binding and exact consumed roster in detached test statements.

Generate once in memory two disjoint throwaway X.509 test chains A and B
with signed empty and A-revoking CRLs and Ed25519 detached signatures.
Retain public bytes only. At fixed 2030-01-01 UTC evaluate A current, A expired
(at 2031-01-01 UTC), A after root replacement by B, A after signed revocation,
and fresh B. Cross each with both actual binding targets and original, missing
either, duplicate, expanded or empty premise sets. Also test fresh matching
replacement binding, wrong query, signature corruption, missing CRL, wrong
subject and mixed retired/current evidence. Require unique exact coverage,
matching bytes and valid current chain for every consumed role. Only complete
current matches may pass. Any mismatch falsifies the reference result.
Independently compare OpenSSL path/CRL and signature results to Python
cryptography checks and a separate fixed-case oracle. Reject changed verdicts,
omissions and duplicates on replay. One finite matrix, repeat from retained
bytes, no sampling. Budget 30 seconds per Lean/OpenSSL invocation. Record
failures and amendments. No inference to maintained publication or deployment.
