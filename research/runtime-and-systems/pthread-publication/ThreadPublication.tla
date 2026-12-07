------------------------ MODULE ThreadPublication ------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS Callers, Fault
VARIABLES start, worker, token, resource, winner, returns, wrote

vars == <<start, worker, token, resource, winner, returns, wrote>>

Init ==
    /\ start = "Idle"
    /\ worker = "Absent"
    /\ token = FALSE
    /\ resource = FALSE
    /\ winner = {}
    /\ returns = {}
    /\ wrote = FALSE

Prepare ==
    /\ start = "Idle"
    /\ start' = "Prepared"
    /\ resource' = TRUE
    /\ UNCHANGED <<worker, token, winner, returns, wrote>>

StartFailure ==
    /\ start = "Prepared"
    /\ start' = "Failed"
    /\ token' = (Fault = "PublishOnFailure")
    /\ resource' = (Fault = "LeakOnFailure")
    /\ UNCHANGED <<worker, winner, returns, wrote>>

StartSuccess ==
    /\ start = "Prepared"
    /\ start' = "Started"
    /\ worker' = "Running"
    /\ UNCHANGED <<token, resource, winner, returns, wrote>>

Publish ==
    /\ start = "Started"
    /\ start' = "Published"
    /\ token' = TRUE
    /\ UNCHANGED <<worker, resource, winner, returns, wrote>>

EntryReturns ==
    /\ worker = "Running"
    /\ worker' = "Cleaning"
    /\ wrote' = TRUE
    /\ UNCHANGED <<start, token, resource, winner, returns>>

Exit ==
    /\ worker = "Cleaning"
    /\ worker' = "Exited"
    /\ UNCHANGED <<start, token, resource, winner, returns, wrote>>

Claim(c) ==
    /\ token
    /\ resource
    /\ c \notin winner
    /\ winner' = winner \cup {c}
    /\ resource' = (Fault = "RetainClaim")
    /\ UNCHANGED <<start, worker, token, returns, wrote>>

Join(c) ==
    /\ c \in winner
    /\ c \notin returns
    /\ worker = "Exited" \/ (Fault = "JoinBeforeCleanup" /\ worker = "Cleaning")
    /\ returns' = returns \cup {c}
    /\ UNCHANGED <<start, worker, token, resource, winner, wrote>>

Next ==
    \/ Prepare
    \/ StartFailure
    \/ StartSuccess
    \/ Publish
    \/ EntryReturns
    \/ Exit
    \/ \E c \in Callers : Claim(c) \/ Join(c)

Spec == Init /\ [][Next]_vars

NoFailedPublication == start = "Failed" => ~token
NoFailedOwnership == start = "Failed" => ~resource
ExclusiveClaim == Cardinality(winner) <= 1
JoinObservesExit == returns # {} => worker = "Exited" /\ wrote
=============================================================================
