---- MODULE Bank ----
EXTENDS Naturals, Integers, Sequences, FiniteSets

CONSTANTS DoubleDebit, SplitPublish, FairFirst
VARIABLES home, balances, bindings, stages, journal
vars == <<home, balances, bindings, stages, journal>>
Accounts == 1..3
IDs == 1..3
Workers == 1..2
Payloads == << <<1,2,1>>, <<1,2,2>>, <<1,3,1>>, <<1,3,2>>,
               <<2,1,1>>, <<2,1,2>>, <<2,3,1>>, <<2,3,2>>,
               <<3,1,1>>, <<3,1,2>>, <<3,2,1>>, <<3,2,2>> >>
Sum(b) == b[1] + b[2] + b[3]
Cap == {<<a,b,c>> : a,b,c \in 0..2}
InitialBalances == {vector \in Cap : Sum(vector) = 3}
Members(items) == {items[i] : i \in DOMAIN items}

SubmitGuard(phase) == (phase = 0)
SettleGuard(phase) == (phase = 1)
CoveredGuard(available, quantity) == (available >= quantity)

Init ==
    /\ home \in InitialBalances
    /\ balances = home
    /\ bindings = <<0,0,0>>
    /\ stages = <<0,0,0>>
    /\ journal = <<>>

Transfer(b, p, factor) == [b EXCEPT ![p[1]] = @ - factor * p[3], ![p[2]] = @ + factor * p[3]]

Submit(worker, id, payload) ==
    /\ worker \in Workers
    /\ SubmitGuard(stages[id])
    /\ bindings' = [bindings EXCEPT ![id] = payload]
    /\ stages' = [stages EXCEPT ![id] = 1]
    /\ UNCHANGED <<home, balances, journal>>

Settle(worker, id) ==
    /\ worker \in Workers
    /\ SettleGuard(stages[id])
    /\ LET p == Payloads[bindings[id]]
           covered == CoveredGuard(balances[p[1]], p[3])
       IN /\ balances' = IF covered THEN Transfer(balances, p, IF DoubleDebit THEN 2 ELSE 1) ELSE balances
          /\ stages' = [stages EXCEPT ![id] = IF covered THEN 2 ELSE 3]
          /\ journal' = IF SplitPublish THEN journal ELSE Append(journal, id)
    /\ UNCHANGED <<home, bindings>>

Resolve(id) == \E worker \in Workers : Settle(worker, id)
Next == (\E worker \in Workers, id \in IDs, payload \in DOMAIN Payloads : Submit(worker, id, payload))
        \/ (\E id \in IDs : Resolve(id))
SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A id \in 2..3 : WF_vars(Resolve(id)))
    /\ (IF FairFirst THEN WF_vars(Resolve(1)) ELSE TRUE)

RECURSIVE Replay(_)
Replay(n) == IF n = 0 THEN [state |-> home, ok |-> TRUE]
    ELSE LET before == Replay(n - 1)
             id == journal[n]
             p == Payloads[bindings[id]]
             paid == (before.state)[p[1]] >= p[3]
         IN [state |-> IF paid THEN Transfer(before.state, p, 1) ELSE before.state,
             ok |-> before.ok /\ stages[id] = (IF paid THEN 2 ELSE 3)]

Safety ==
    /\ balances \in [Accounts -> 0..3]
    /\ Sum(balances) = 3
    /\ \A id \in IDs : (stages[id] = 0) = (bindings[id] = 0)
    /\ Members(journal) = {id \in IDs : stages[id] \in 2..3}
    /\ Len(journal) = Cardinality(Members(journal))
    /\ Replay(Len(journal)).ok
    /\ Replay(Len(journal)).state = balances

EventuallySettled == \A id \in IDs : (stages[id] = 1) ~> (stages[id] \in 2..3)
====
