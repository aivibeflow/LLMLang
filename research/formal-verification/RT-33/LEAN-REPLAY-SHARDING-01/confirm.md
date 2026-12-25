# Confirm the isolated path and disambiguate two controls

The initial axiom mutation changed the audit log but failed warnings-as-errors
because it left two proof hypotheses unused. Repeat separately with a proof
term that mentions them, preserving the extra axiom. Expect ordinary replay
to allow the added premise but exact identity and dependency checks to reject.
Also mirror the released target-list reversal observed in verbose output.
Repeat all four probe modes with the order Trace then Ordered and one
requested worker. Use the same bounds and fresh independent rebuild.
Re-run the positive route alone via shards.py, requiring object, import
and declaration equality, all eight singletons, and fresh Main.
This confirmation supplements the two prior freezes. Retain earlier
failures and measure one complete attempt after remote readback.
