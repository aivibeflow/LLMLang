---- MODULE Order ----
EXTENDS Naturals, FiniteSets

CONSTANTS WorkerScoped, FairReceipt
VARIABLES supply, accepted, prepared, votes, decision, settled, acks, membership, worker,
          requests, dispatches, reply_ready, terminal
vars == <<supply, accepted, prepared, votes, decision, settled, acks, membership, worker,
          requests, dispatches, reply_ready, terminal>>
Sites == 1..2
Workers == 1..2
Active == membership /= 1

ShipGuard(verdict, count) == ((verdict = 1) /\ (count = 2))

Init ==
    /\ supply \in [Sites -> 0..1]
    /\ accepted = FALSE
    /\ prepared = <<0,0>>
    /\ votes = <<0,0>>
    /\ decision = 0
    /\ settled = {}
    /\ acks = {}
    /\ membership = 0
    /\ worker = 1
    /\ requests = {}
    /\ dispatches = {}
    /\ reply_ready = FALSE
    /\ terminal = 0

Submit ==
    /\ Active /\ ~accepted
    /\ accepted' = TRUE
    /\ UNCHANGED <<supply,prepared,votes,decision,settled,acks,membership,worker,
                    requests,dispatches,reply_ready,terminal>>

Prepare(i) ==
    /\ accepted /\ i \notin settled /\ prepared[i] = 0
    /\ prepared' = [prepared EXCEPT ![i] = IF supply[i] = 1 THEN 1 ELSE 2]
    /\ UNCHANGED <<supply,accepted,votes,decision,settled,acks,membership,worker,
                    requests,dispatches,reply_ready,terminal>>

Vote(i) ==
    /\ Active /\ decision = 0 /\ prepared[i] /= 0 /\ votes[i] = 0
    /\ votes' = [votes EXCEPT ![i] = prepared[i]]
    /\ decision' = IF 0 \in {votes'[1],votes'[2]} THEN 0
                   ELSE IF votes' = <<1,1>> THEN 1 ELSE 2
    /\ UNCHANGED <<supply,accepted,prepared,settled,acks,membership,worker,
                    requests,dispatches,reply_ready,terminal>>

Cancel ==
    /\ Active /\ accepted /\ decision = 0
    /\ decision' = 2
    /\ UNCHANGED <<supply,accepted,prepared,votes,settled,acks,membership,worker,
                    requests,dispatches,reply_ready,terminal>>

Settle(i) ==
    /\ decision /= 0 /\ i \notin settled
    /\ settled' = settled \cup {i}
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,acks,membership,worker,
                    requests,dispatches,reply_ready,terminal>>

Ack(i) ==
    /\ Active /\ i \in settled \ acks
    /\ acks' = acks \cup {i}
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,membership,worker,
                    requests,dispatches,reply_ready,terminal>>

Freeze ==
    /\ membership = 0
    /\ membership' = 1
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,acks,worker,
                    requests,dispatches,reply_ready,terminal>>

Resume ==
    /\ membership = 1
    /\ membership' = 2
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,acks,worker,
                    requests,dispatches,reply_ready,terminal>>

Takeover ==
    /\ worker = 1
    /\ worker' = 2
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,acks,membership,
                    requests,dispatches,reply_ready,terminal>>

RequestShip ==
    /\ terminal = 0 /\ ShipGuard(decision, Cardinality(acks)) /\ worker \notin requests
    /\ requests' = requests \cup {worker}
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,acks,membership,
                    worker,dispatches,reply_ready,terminal>>

Dispatch ==
    /\ terminal = 0 /\ worker \in requests
    /\ (IF WorkerScoped THEN worker \notin dispatches ELSE dispatches = {})
    /\ dispatches' = dispatches \cup {worker}
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,acks,membership,
                    worker,requests,reply_ready,terminal>>

EmitReceipt ==
    /\ dispatches /= {} /\ ~reply_ready
    /\ reply_ready' = TRUE
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,acks,membership,
                    worker,requests,dispatches,terminal>>

Fulfill ==
    /\ Active /\ terminal = 0 /\ reply_ready
    /\ terminal' = 1
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,acks,membership,
                    worker,requests,dispatches,reply_ready>>

Cancelled ==
    /\ Active /\ terminal = 0 /\ decision = 2 /\ acks = Sites
    /\ terminal' = 2
    /\ UNCHANGED <<supply,accepted,prepared,votes,decision,settled,acks,membership,
                    worker,requests,dispatches,reply_ready>>

PrepareAny == \E i \in Sites : Prepare(i)
VoteAny == \E i \in Sites : Vote(i)
SettleAny == \E i \in Sites : Settle(i)
AckAny == \E i \in Sites : Ack(i)
Next == \/ Submit \/ PrepareAny \/ VoteAny \/ Cancel \/ SettleAny \/ AckAny
        \/ Freeze \/ Resume \/ Takeover \/ RequestShip \/ Dispatch \/ EmitReceipt \/ Fulfill \/ Cancelled
SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A i \in Sites : WF_vars(Prepare(i)) /\ WF_vars(Vote(i)) /\ WF_vars(Settle(i)) /\ WF_vars(Ack(i)))
    /\ WF_vars(Resume) /\ WF_vars(RequestShip) /\ WF_vars(Dispatch) /\ WF_vars(EmitReceipt) /\ WF_vars(Cancelled)
    /\ (IF FairReceipt THEN WF_vars(Fulfill) ELSE TRUE)
EventuallyTerminal == accepted ~> (terminal /= 0)

Safety ==
    /\ (decision = 1 => votes = <<1,1>>)
    /\ acks \subseteq settled
    /\ Cardinality(dispatches) <= 1
    /\ (dispatches /= {} => (decision = 1 /\ acks = Sites /\ prepared = <<1,1>>))
    /\ (terminal = 1 => reply_ready /\ decision = 1 /\ dispatches /= {})
    /\ (terminal = 2 => decision = 2 /\ dispatches = {} /\ settled = Sites)
====
