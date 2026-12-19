---- MODULE Lease ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS IgnoreDeadline, FairDelivery
VARIABLES clock, owner, epoch, deadline, grants, receipts, total, log
vars == <<clock, owner, epoch, deadline, grants, receipts, total, log>>
Workers == 1..2
Keys == 1..2
Amounts == 1..2

AcquireGuard(now, due) == (now >= due)
LiveGuard(now, due, caller, holder, submitted, latest) == ((now < due) /\ (caller = holder) /\ (submitted = latest) /\ (latest > 0))

Init ==
    /\ clock = 0
    /\ owner = 0
    /\ epoch = 0
    /\ deadline = 0
    /\ grants = <<>>
    /\ receipts = <<<<0,0,0,0>>, <<0,0,0,0>>>>
    /\ total = 0
    /\ log = <<>>

PackedGrant(t, worker) == 2 * t + worker
GrantClock(value) == (value - 1) \div 2
GrantOwner(value) == ((value - 1) % 2) + 1

Tick ==
    /\ clock < 5
    /\ clock' = clock + 1
    /\ UNCHANGED <<owner, epoch, deadline, grants, receipts, total, log>>

Acquire(worker) ==
    /\ epoch < 3
    /\ AcquireGuard(clock, deadline)
    /\ owner' = worker
    /\ epoch' = epoch + 1
    /\ deadline' = clock + 2
    /\ grants' = Append(grants, PackedGrant(clock, worker))
    /\ UNCHANGED <<clock, receipts, total, log>>

Add(worker, token, key, units) ==
    /\ (IF IgnoreDeadline THEN (epoch > 0 /\ owner = worker /\ token = epoch)
        ELSE LiveGuard(clock, deadline, worker, owner, token, epoch))
    /\ receipts[key][1] = 0
    /\ total' = total + units
    /\ receipts' = [receipts EXCEPT ![key] = <<units, total', clock, token>>]
    /\ log' = Append(log, key)
    /\ UNCHANGED <<clock, owner, epoch, deadline, grants>>

GrantDelivery == \E worker \in Workers : Acquire(worker)
WriteDelivery == \E worker \in Workers, token \in 0..epoch, key \in Keys, units \in Amounts :
    Add(worker, token, key, units)
Next == \/ Tick
        \/ GrantDelivery
        \/ WriteDelivery
SafetySpec == Init /\ [][Next]_vars

DeliveryInit ==
    /\ clock = 0
    /\ owner = 1
    /\ epoch = 1
    /\ deadline = 2
    /\ grants = <<1>>
    /\ receipts = <<<<0,0,0,0>>, <<0,0,0,0>>>>
    /\ total = 0
    /\ log = <<>>
Delivery == Add(1, 1, 1, 2)
DeliverySpec == DeliveryInit /\ [][Delivery]_vars /\ (IF FairDelivery THEN WF_vars(Delivery) ELSE TRUE)
EventuallyApplied == <>(receipts[1][1] = 2)

Safety ==
    /\ clock \in 0..5
    /\ epoch \in 0..3
    /\ Len(grants) = epoch
    /\ (IF epoch = 0 THEN (owner = 0 /\ deadline = 0)
        ELSE (owner = GrantOwner(grants[epoch]) /\ deadline = GrantClock(grants[epoch]) + 2))
    /\ (\A e \in 2..epoch : GrantClock(grants[e]) >= GrantClock(grants[e-1]) + 2)
    /\ total = receipts[1][1] + receipts[2][1]
    /\ Len(log) = Cardinality({key \in Keys : receipts[key][1] > 0})
    /\ {log[i] : i \in DOMAIN log} = {key \in Keys : receipts[key][1] > 0}
    /\ (\A i \in DOMAIN log :
         LET key == log[i]
             payment == receipts[key]
             at == payment[3]
             e == payment[4]
         IN /\ e \in 1..epoch
            /\ at >= GrantClock(grants[e])
            /\ at < GrantClock(grants[e]) + 2
            /\ payment[2] = payment[1] + (IF i = 1 THEN 0 ELSE receipts[log[1]][1]))
====
