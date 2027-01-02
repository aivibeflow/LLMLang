---- MODULE TwoPhase ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS OmitAbortMarker, FairDelivery
VARIABLES stock, votes, held, confirmed, settled, recorded, decision, acknowledged, sent
vars == <<stock, votes, held, confirmed, settled, recorded, decision, acknowledged, sent>>
Sites == 1..2
Messages == 1..8
Prepare(i) == i
Vote(i) == 2 + i
Decide(i) == 4 + i
Ack(i) == 6 + i
Final == acknowledged = Sites

PrepareGuard(vote, terminal) == ((vote = 0) /\ (terminal = 0))
CommitGuard(first, second) == ((first = 1) /\ (second = 1))

Init ==
    /\ stock \in [Sites -> 0..1]
    /\ votes = <<0,0>>
    /\ held = <<0,0>>
    /\ confirmed = <<0,0>>
    /\ settled = <<0,0>>
    /\ recorded = <<0,0>>
    /\ decision = 0
    /\ acknowledged = {}
    /\ sent = {}

MaySend(m) ==
    CASE m \in 1..2 -> decision = 0 /\ recorded[m] = 0
      [] m \in 3..4 -> votes[m-2] /= 0
      [] m \in 5..6 -> decision /= 0 /\ (m-4) \notin acknowledged
      [] OTHER -> settled[m-6] /= 0

Retry(m) ==
    /\ m \notin sent
    /\ MaySend(m)
    /\ sent' = sent \cup {m}
    /\ UNCHANGED <<stock,votes,held,confirmed,settled,recorded,decision,acknowledged>>

Cancel ==
    /\ decision = 0
    /\ decision' = 2
    /\ UNCHANGED <<stock,votes,held,confirmed,settled,recorded,acknowledged,sent>>

ReceivePrepare(i) ==
    /\ Prepare(i) \in sent
    /\ PrepareGuard(votes[i], IF OmitAbortMarker THEN 0 ELSE settled[i])
    /\ votes' = [votes EXCEPT ![i] = IF stock[i] = 1 THEN 1 ELSE 2]
    /\ held' = [held EXCEPT ![i] = stock[i]]
    /\ UNCHANGED <<stock,confirmed,settled,recorded,decision,acknowledged,sent>>

ReceiveVote(i) ==
    /\ Vote(i) \in sent
    /\ decision = 0
    /\ recorded[i] = 0
    /\ recorded' = [recorded EXCEPT ![i] = votes[i]]
    /\ IF recorded'[1] = 0 \/ recorded'[2] = 0 THEN decision' = 0
       ELSE decision' = (IF CommitGuard(recorded'[1], recorded'[2]) THEN 1 ELSE 2)
    /\ UNCHANGED <<stock,votes,held,confirmed,settled,acknowledged,sent>>

ReceiveDecision(i) ==
    /\ Decide(i) \in sent
    /\ settled[i] = 0
    /\ settled' = [settled EXCEPT ![i] = decision]
    /\ confirmed' = [confirmed EXCEPT ![i] = IF decision = 1 THEN held[i] ELSE 0]
    /\ held' = [held EXCEPT ![i] = 0]
    /\ UNCHANGED <<stock,votes,recorded,decision,acknowledged,sent>>

ReceiveAck(i) ==
    /\ Ack(i) \in sent
    /\ i \notin acknowledged
    /\ acknowledged' = acknowledged \cup {i}
    /\ UNCHANGED <<stock,votes,held,confirmed,settled,recorded,decision,sent>>

Deliver(m) ==
    CASE m \in 1..2 -> ReceivePrepare(m)
      [] m \in 3..4 -> ReceiveVote(m-2)
      [] m \in 5..6 -> ReceiveDecision(m-4)
      [] OTHER -> ReceiveAck(m-6)

RetryAny == \E m \in Messages : Retry(m)
DeliverAny == \E m \in Messages : Deliver(m)
Next == \/ RetryAny
        \/ DeliverAny
        \/ Cancel
SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A m \in Messages : WF_vars(Retry(m)))
    /\ (IF FairDelivery THEN (\A m \in Messages : WF_vars(Deliver(m))) ELSE TRUE)

Safety ==
    /\ (decision = 1 => recorded = <<1,1>>)
    /\ \A i \in Sites :
       /\ held[i] + confirmed[i] <= stock[i]
       /\ (settled[i] /= 0 => (settled[i] = decision /\ held[i] = 0))
       /\ (settled[i] = 1 => votes[i] = 1 /\ confirmed[i] = 1)
       /\ (settled[i] /= 1 => confirmed[i] = 0)
       /\ (settled[i] = 0 /\ votes[i] = 1 => held[i] = 1)
       /\ (recorded[i] /= 0 => recorded[i] = votes[i])
       /\ (i \in acknowledged => settled[i] /= 0 /\ settled[i] = decision)

EventuallyFinal == <>Final
====
