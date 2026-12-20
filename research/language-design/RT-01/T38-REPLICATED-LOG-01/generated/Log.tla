---- MODULE Log ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS UseLogLength, FairAcknowledgment
VARIABLES leader, replica, sent, ack_sent, acknowledged, committed, applied
vars == <<leader, replica, sent, ack_sent, acknowledged, committed, applied>>
Followers == 1..2
Entries == 1..2

AppendGuard(index, length) == ((index = 1) /\ (length = 0)) \/ ((index = 2) /\ (length = 1))
AckGuard(incoming, recorded) == (incoming > recorded)
ApplyGuard(bound, count) == (bound > count)

Init ==
    /\ leader = <<>>
    /\ replica = <<0,0>>
    /\ sent = <<{},{}>>
    /\ ack_sent = <<{},{}>>
    /\ acknowledged = <<0,0>>
    /\ committed = 0
    /\ applied = <<>>

LeaderAppend(key) ==
    /\ key \notin {leader[i] : i \in DOMAIN leader}
    /\ leader' = Append(leader, key)
    /\ UNCHANGED <<replica,sent,ack_sent,acknowledged,committed,applied>>

Send(f, index) ==
    /\ index \in DOMAIN leader
    /\ index > acknowledged[f]
    /\ index \notin sent[f]
    /\ sent' = [sent EXCEPT ![f] = @ \cup {index}]
    /\ UNCHANGED <<leader,replica,ack_sent,acknowledged,committed,applied>>

Replicate(f, index) ==
    /\ index \in sent[f]
    /\ AppendGuard(index, replica[f])
    /\ replica' = [replica EXCEPT ![f] = index]
    /\ UNCHANGED <<leader,sent,ack_sent,acknowledged,committed,applied>>

Emit(f) ==
    /\ replica[f] > 0
    /\ replica[f] \notin ack_sent[f]
    /\ ack_sent' = [ack_sent EXCEPT ![f] = @ \cup {replica[f]}]
    /\ UNCHANGED <<leader,replica,sent,acknowledged,committed,applied>>

Maximum(pair) == IF pair[1] > pair[2] THEN pair[1] ELSE pair[2]

Acknowledge(f, index) ==
    /\ index \in ack_sent[f]
    /\ AckGuard(index, acknowledged[f])
    /\ acknowledged' = [acknowledged EXCEPT ![f] = index]
    /\ committed' = Maximum(acknowledged')
    /\ UNCHANGED <<leader,replica,sent,ack_sent,applied>>

Apply ==
    /\ ApplyGuard(IF UseLogLength THEN Len(leader) ELSE committed, Len(applied))
    /\ applied' = Append(applied, leader[Len(applied) + 1])
    /\ UNCHANGED <<leader,replica,sent,ack_sent,acknowledged,committed>>

Offer == \E f \in Followers, i \in Entries : Send(f, i)
ReplicateAny == \E f \in Followers, i \in Entries : Replicate(f, i)
EmitAny == \E f \in Followers : Emit(f)
AcknowledgeAny == \E f \in Followers, i \in Entries : Acknowledge(f, i)
AppendAny == \E key \in Entries : LeaderAppend(key)
Next == \/ AppendAny
        \/ Offer
        \/ ReplicateAny
        \/ EmitAny
        \/ AcknowledgeAny
        \/ Apply

SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A index \in Entries : WF_vars(Send(1,index)) /\ WF_vars(Replicate(1,index)))
    /\ WF_vars(Emit(1))
    /\ (IF FairAcknowledgment THEN (\A index \in Entries : WF_vars(Acknowledge(1,index))) ELSE TRUE)
    /\ WF_vars(Apply)

Safety ==
    /\ \A f \in Followers :
       /\ acknowledged[f] <= replica[f]
       /\ replica[f] <= Len(leader)
       /\ ack_sent[f] \subseteq 1..replica[f]
    /\ committed = Maximum(acknowledged)
    /\ Len(applied) <= committed
    /\ applied = SubSeq(leader,1,Len(applied))
    /\ Len(leader) = Cardinality({leader[i] : i \in DOMAIN leader})

EventuallyApplied == (Len(leader) = 2) ~> (Len(applied) = 2)
====
