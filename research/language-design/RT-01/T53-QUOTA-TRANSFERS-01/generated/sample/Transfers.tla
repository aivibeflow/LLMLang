---- MODULE Transfers ----
EXTENDS Naturals, Sequences

CONSTANTS RelocateSpending, FairCloseX
VARIABLES caps, use_amount, outcome, group, left, status, charged, spent, spend_from, replies
vars == <<caps,use_amount,outcome,group,left,status,charged,spent,spend_from,replies>>
Jobs == 1..2
Groups == 1..2
Commands == 1..3
Id(j,k) == 3 * (j - 1) + k
Remaining(g, location, reservation, life) ==
    (IF location[1] = g /\ life[1] = 0 THEN reservation[1] ELSE 0) +
    (IF location[2] = g /\ life[2] = 0 THEN reservation[2] ELSE 0)
OriginalSpending(g) ==
    (IF spend_from[1] = g THEN use_amount[1] ELSE 0) +
    (IF spend_from[2] = g THEN use_amount[2] ELSE 0)

MoveGuard(charge, amount, cap) == ((charge + amount) <= cap)
UseGuard(amount, rest) == (amount <= rest)

Init ==
    /\ caps \in {<<4,3,2>>,<<5,3,3>>}
    /\ use_amount \in [Jobs -> 1..3]
    /\ outcome \in [Jobs -> 1..2]
    /\ group \in [Jobs -> Groups]
    /\ left \in [Jobs -> 1..3]
    /\ status = <<0,0>>
    /\ charged = <<left[1] + left[2], Remaining(1,group,left,status), Remaining(2,group,left,status)>>
    /\ \A node \in 1..3 : charged[node] <= caps[node]
    /\ spent = <<0,0>> /\ spend_from = <<0,0>>
    /\ replies = <<0,0,0,0,0,0>>
    /\ caps = <<4,3,2>> /\ use_amount = <<2,1>> /\ outcome = <<2,1>>
    /\ group = <<1,2>> /\ left = <<3,1>>

Move(j) ==
    LET source == group[j]
        dest == 3 - source
        amount == left[j]
        past == IF RelocateSpending /\ spend_from[j] = source THEN use_amount[j] ELSE 0
        delta == amount + past
    IN IF MoveGuard(charged[dest+1], amount, caps[dest+1])
       THEN /\ group' = [group EXCEPT ![j] = dest]
            /\ charged' = [charged EXCEPT ![source+1] = @ - delta, ![dest+1] = @ + delta]
            /\ spent' = [spent EXCEPT ![source] = @ - past, ![dest] = @ + past]
            /\ replies' = [replies EXCEPT ![Id(j,1)] = 3]
       ELSE /\ replies' = [replies EXCEPT ![Id(j,1)] = 4]
            /\ UNCHANGED <<group,charged,spent>>

Use(j) ==
    IF UseGuard(use_amount[j], left[j])
    THEN /\ left' = [left EXCEPT ![j] = @ - use_amount[j]]
         /\ spent' = [spent EXCEPT ![group[j]] = @ + use_amount[j]]
         /\ spend_from' = [spend_from EXCEPT ![j] = group[j]]
         /\ replies' = [replies EXCEPT ![Id(j,2)] = 5]
    ELSE /\ replies' = [replies EXCEPT ![Id(j,2)] = 2]
         /\ UNCHANGED <<left,spent,spend_from>>

Close(j) ==
    /\ status' = [status EXCEPT ![j] = outcome[j]]
    /\ left' = [left EXCEPT ![j] = 0]
    /\ charged' = [charged EXCEPT ![1] = @ - left[j], ![group[j]+1] = @ - left[j]]
    /\ replies' = [replies EXCEPT ![Id(j,3)] = 6]

First(j,k) ==
    /\ replies[Id(j,k)] = 0
    /\ UNCHANGED <<caps,use_amount,outcome>>
    /\ IF status[j] # 0
       THEN /\ replies' = [replies EXCEPT ![Id(j,k)] = 1]
            /\ UNCHANGED <<group,left,status,charged,spent,spend_from>>
       ELSE CASE k = 1 -> Move(j) /\ UNCHANGED <<left,status,spend_from>>
              [] k = 2 -> Use(j) /\ UNCHANGED <<group,status,charged>>
              [] k = 3 -> Close(j) /\ UNCHANGED <<group,spent,spend_from>>

Replay(j,k) == /\ replies[Id(j,k)] # 0 /\ UNCHANGED vars
Next == \E j \in Jobs, k \in Commands : First(j,k) \/ Replay(j,k)
SafetySpec == Init /\ [][Next]_vars
CloseX == First(1,3)
CloseY == First(2,3)
ProgressSpec == SafetySpec /\ WF_vars(CloseY) /\ (IF FairCloseX THEN WF_vars(CloseX) ELSE TRUE)
Settled == <>(status[1] # 0 /\ status[2] # 0)

Safety ==
    /\ \A node \in 1..3 : 0 <= charged[node] /\ charged[node] <= caps[node]
    /\ charged[1] = charged[2] + charged[3]
    /\ \A g \in Groups :
         /\ spent[g] = OriginalSpending(g)
         /\ charged[g+1] = OriginalSpending(g) + Remaining(g,group,left,status)
    /\ \A j \in Jobs :
         /\ (status[j] # 0 => left[j] = 0)
         /\ (replies[Id(j,2)] = 5) = (spend_from[j] # 0)
         /\ (status[j] # 0) = (replies[Id(j,3)] = 6)
====
