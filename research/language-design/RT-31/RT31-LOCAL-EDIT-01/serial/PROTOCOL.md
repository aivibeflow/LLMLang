# RT31-LOCAL-EDIT-02 preregistration

A new prospective follow-up to 2b2e6533667c8bab8b6e7cb41b1fb3854571ab29.
Keep every [parent rule](../PROTOCOL.md) including the qualification gate,
resource limits (fresh 39 calls) and paired analysis, using serial/cases.json
and serial/study.py. LocalEdit/2 uses the same training examples and
perceptrons but retains six lexical context tokens, ignoring punctuation,
and applies clauses sequentially with literal " and " separation. No
feedback or extra calls. This bundles two changes relative to LocalEdit/1,
so only within-version surface comparisons are interpretable. Fresh holdout
requires changing both offsets, with or without also changing dispatch.
No such family in training, development or the earlier evaluation.
Test equal sample acceptance as before. No profile adoption. Keep c2 open.
