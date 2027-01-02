---- MODULE Joint ----
EXTENDS Naturals, FiniteSets

CONSTANTS OldBallot, NewBallot, IgnoreAccepted, FairPromises
VARIABLES ready_d, prepared_old, prepared_new, seen_old, seen_new, proposed_old, proposed_new,
          accepted_old, accepted_new, installed, learned
vars == <<ready_d, prepared_old, prepared_new, seen_old, seen_new, proposed_old, proposed_new,
         accepted_old, accepted_new, installed, learned>>
Members == 1..4
OldMembers == 1..3
NewMembers == 2..4
BoolCode(value) == IF value THEN 1 ELSE 0

JointGuard(a, b, c, d) == ((((a = 1) /\ (b = 1)) \/ ((a = 1) /\ (c = 1)) \/ ((b = 1) /\ (c = 1))) /\ (((b = 1) /\ (c = 1)) \/ ((b = 1) /\ (d = 1)) \/ ((c = 1) /\ (d = 1))))
VoteGuard(ballot, promise, ready) == ((ballot >= promise) /\ (ready = 1))

JointSet(s) == JointGuard(BoolCode(1 \in s), BoolCode(2 \in s), BoolCode(3 \in s), BoolCode(4 \in s))
Ready(a) == (a /= 4 \/ ready_d)
PromiseAt(a) == IF a \in prepared_new \cup accepted_new THEN 2
                ELSE IF a \in prepared_old \cup accepted_old THEN 1 ELSE 0

Init ==
    /\ ready_d = FALSE
    /\ prepared_old = {}
    /\ prepared_new = {}
    /\ seen_old = {}
    /\ seen_new = {}
    /\ proposed_old = 0
    /\ proposed_new = 0
    /\ accepted_old = {}
    /\ accepted_new = {}
    /\ installed = 0
    /\ learned = 0

Transfer ==
    /\ ~ready_d
    /\ ready_d' = TRUE
    /\ UNCHANGED <<prepared_old,prepared_new,seen_old,seen_new,proposed_old,proposed_new,
                    accepted_old,accepted_new,installed,learned>>

PrepareOld(a) ==
    /\ OldBallot
    /\ a \notin prepared_old
    /\ VoteGuard(1, PromiseAt(a), BoolCode(Ready(a)))
    /\ prepared_old' = prepared_old \cup {a}
    /\ UNCHANGED <<ready_d,prepared_new,seen_old,seen_new,proposed_old,proposed_new,
                    accepted_old,accepted_new,installed,learned>>

PrepareNew(a) ==
    /\ NewBallot
    /\ a \notin prepared_new
    /\ VoteGuard(2, PromiseAt(a), BoolCode(Ready(a)))
    /\ prepared_new' = prepared_new \cup {a}
    /\ UNCHANGED <<ready_d,prepared_old,seen_old,seen_new,proposed_old,proposed_new,
                    accepted_old,accepted_new,installed,learned>>

ReceiveOld(a) ==
    /\ installed = 0
    /\ proposed_old = 0
    /\ a \in prepared_old \ seen_old
    /\ seen_old' = seen_old \cup {a}
    /\ proposed_old' = IF JointSet(seen_old') THEN 1 ELSE 0
    /\ UNCHANGED <<ready_d,prepared_old,prepared_new,seen_new,proposed_new,
                    accepted_old,accepted_new,installed,learned>>

ReceiveNew(a) ==
    /\ installed = 0
    /\ proposed_new = 0
    /\ a \in prepared_new \ seen_new
    /\ seen_new' = seen_new \cup {a}
    /\ proposed_new' = IF JointSet(seen_new') THEN
         (IF ~IgnoreAccepted /\ seen_new' \cap accepted_old /= {} THEN 1 ELSE 2) ELSE 0
    /\ UNCHANGED <<ready_d,prepared_old,prepared_new,seen_old,proposed_old,
                    accepted_old,accepted_new,installed,learned>>

AcceptOld(a) ==
    /\ proposed_old /= 0
    /\ a \notin accepted_old
    /\ VoteGuard(1, PromiseAt(a), BoolCode(Ready(a)))
    /\ accepted_old' = accepted_old \cup {a}
    /\ UNCHANGED <<ready_d,prepared_old,prepared_new,seen_old,seen_new,proposed_old,proposed_new,
                    accepted_new,installed,learned>>

AcceptNew(a) ==
    /\ proposed_new /= 0
    /\ a \notin accepted_new
    /\ VoteGuard(2, PromiseAt(a), BoolCode(Ready(a)))
    /\ accepted_new' = accepted_new \cup {a}
    /\ UNCHANGED <<ready_d,prepared_old,prepared_new,seen_old,seen_new,proposed_old,proposed_new,
                    accepted_old,installed,learned>>

LearnOld ==
    /\ installed = 0
    /\ JointSet(accepted_old)
    /\ installed' = proposed_old
    /\ learned' = 1
    /\ UNCHANGED <<ready_d,prepared_old,prepared_new,seen_old,seen_new,proposed_old,proposed_new,
                    accepted_old,accepted_new>>

LearnNew ==
    /\ installed = 0
    /\ JointSet(accepted_new)
    /\ installed' = proposed_new
    /\ learned' = 2
    /\ UNCHANGED <<ready_d,prepared_old,prepared_new,seen_old,seen_new,proposed_old,proposed_new,
                    accepted_old,accepted_new>>

OldPrepareAny == \E a \in Members : PrepareOld(a)
NewPrepareAny == \E a \in Members : PrepareNew(a)
OldReplyAny == \E a \in Members : ReceiveOld(a)
NewReplyAny == \E a \in Members : ReceiveNew(a)
OldAcceptAny == \E a \in Members : AcceptOld(a)
NewAcceptAny == \E a \in Members : AcceptNew(a)
Next == \/ Transfer
        \/ OldPrepareAny
        \/ NewPrepareAny
        \/ OldReplyAny
        \/ NewReplyAny
        \/ OldAcceptAny
        \/ NewAcceptAny
        \/ LearnOld
        \/ LearnNew
SafetySpec == Init /\ [][Next]_vars

SuffixInit ==
    /\ ready_d = FALSE
    /\ prepared_old \in {{}, {2,3}}
    /\ seen_old = prepared_old
    /\ accepted_old = prepared_old
    /\ proposed_old = (IF prepared_old = {} THEN 0 ELSE 1)
    /\ prepared_new = {}
    /\ seen_new = {}
    /\ proposed_new = 0
    /\ accepted_new = {}
    /\ installed = 0
    /\ learned = 0

SuffixNext == (\E a \in {2,3} : PrepareNew(a) \/ ReceiveNew(a) \/ AcceptNew(a)) \/ LearnNew
ProgressSpec == SuffixInit /\ [][SuffixNext]_vars
    /\ (\A a \in {2,3} : WF_vars(PrepareNew(a)) /\ WF_vars(AcceptNew(a)))
    /\ (IF FairPromises THEN (\A a \in {2,3} : WF_vars(ReceiveNew(a))) ELSE TRUE)
    /\ WF_vars(LearnNew)
EventuallyInstall == <>(installed /= 0)

Safety ==
    /\ (4 \in prepared_old \cup prepared_new \cup accepted_old \cup accepted_new => ready_d)
    /\ seen_old \subseteq prepared_old
    /\ seen_new \subseteq prepared_new
    /\ (proposed_old /= 0 => JointSet(seen_old))
    /\ (proposed_new /= 0 => JointSet(seen_new))
    /\ (JointSet(accepted_old) /\ JointSet(accepted_new) => proposed_old = proposed_new)
    /\ (installed /= 0 => ((learned = 1 /\ JointSet(accepted_old) /\ installed = proposed_old)
                           \/ (learned = 2 /\ JointSet(accepted_new) /\ installed = proposed_new)))
====
