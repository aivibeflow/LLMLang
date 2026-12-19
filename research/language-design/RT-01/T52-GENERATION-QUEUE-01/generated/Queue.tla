---- MODULE Queue ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS SlotOnly, FairResolution
VARIABLES outcomes, head, next, slots, tokens, phase, issued, delivered, consumers, stale
vars == <<outcomes, head, next, slots, tokens, phase, issued, delivered, consumers, stale>>
Producers == 1..3
Consumers == 1..2
Empty == <<0,3,0>>
Slot(seq) == (seq % 2) + 1

TokenGuard(owner, generation, state, producer, token) == ((owner = producer) /\ (generation = token) /\ (state = 1))
TakeGuard(state) == (state = 2)
TrimGuard(state) == (state = 3)

Init ==
    /\ outcomes \in [Producers -> 0..1]
    /\ head = 0 /\ next = 0
    /\ slots = <<Empty,Empty>>
    /\ tokens = <<3,3,3>>
    /\ phase = <<0,0,0>>
    /\ issued = <<>> /\ delivered = <<>> /\ consumers = <<>>
    /\ stale = 0

TrimOnce(h, rows, phases) ==
    IF TrimGuard(rows[Slot(h)][3])
    THEN <<h + 1, [rows EXCEPT ![Slot(h)] = Empty],
          [phases EXCEPT ![rows[Slot(h)][1]] = 5]>>
    ELSE <<h, rows, phases>>

TrimTwice(h, rows, phases) ==
    LET first == TrimOnce(h, rows, phases)
    IN TrimOnce(first[1], first[2], first[3])

Reserve(p) ==
    /\ phase[p] = 0
    /\ next - head < 2
    /\ tokens' = [tokens EXCEPT ![p] = next]
    /\ phase' = [phase EXCEPT ![p] = 1]
    /\ slots' = [slots EXCEPT ![Slot(next)] = <<p,next,1>>]
    /\ issued' = Append(issued, p)
    /\ next' = next + 1
    /\ UNCHANGED <<outcomes,head,delivered,consumers,stale>>

Resolve(p) ==
    /\ tokens[p] < 3
    /\ LET slot == Slot(tokens[p])
           owner == slots[slot][1]
           generation == slots[slot][2]
           state == slots[slot][3]
           valid == TokenGuard(owner, generation, state, p, tokens[p])
           choice == IF outcomes[p] = 1 THEN 2 ELSE 3
           update == TrimTwice(head, [slots EXCEPT ![slot] = <<owner,generation,choice>>],
                               [phase EXCEPT ![owner] = choice])
       IN /\ (IF SlotOnly THEN state = 1 ELSE valid)
          /\ head' = update[1] /\ slots' = update[2] /\ phase' = update[3]
          /\ stale' = IF valid THEN stale ELSE 1
    /\ UNCHANGED <<outcomes,next,tokens,issued,delivered,consumers>>

Take(c) ==
    /\ head < next
    /\ LET row == slots[Slot(head)]
           update == TrimTwice(head + 1, [slots EXCEPT ![Slot(head)] = Empty],
                               [phase EXCEPT ![row[1]] = 4])
       IN /\ TakeGuard(row[3])
          /\ head' = update[1] /\ slots' = update[2] /\ phase' = update[3]
          /\ delivered' = Append(delivered, row[1])
          /\ consumers' = Append(consumers, c)
    /\ UNCHANGED <<outcomes,next,tokens,issued,stale>>

ReserveAny == \E p \in Producers : Reserve(p)
ResolveAny == \E p \in Producers : Resolve(p)
TakeAny == \E c \in Consumers : Take(c)
Next == ReserveAny \/ ResolveAny \/ TakeAny
SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A p \in Producers : WF_vars(Reserve(p)))
    /\ (IF FairResolution THEN (\A p \in Producers : WF_vars(Resolve(p))) ELSE TRUE)
    /\ WF_vars(TakeAny)

ExpectedPrefix == SubSeq(issued, 1, head)
ExpectedDelivery == SelectSeq(ExpectedPrefix, LAMBDA producer : outcomes[producer] = 1)
IsLive(p) == phase[p] \in 1..3

Safety ==
    /\ stale = 0
    /\ head <= next /\ next <= 3 /\ next - head <= 2
    /\ Len(issued) = next /\ Len(delivered) = Len(consumers)
    /\ delivered = ExpectedDelivery
    /\ (\A i \in 1..next : tokens[issued[i]] = i - 1)
    /\ (\A i \in 1..2 :
          LET row == slots[i] IN
          IF row = Empty THEN ~\E n \in head..(next - 1) : n < next /\ Slot(n) = i
          ELSE row[2] \in head..(next - 1) /\ row[2] < next /\ Slot(row[2]) = i
               /\ row[1] = issued[row[2] + 1] /\ row[3] = phase[row[1]] /\ IsLive(row[1]))
    /\ (\A p \in Producers :
          IF phase[p] = 0 THEN tokens[p] = 3 ELSE
            IF IsLive(p) THEN tokens[p] >= head /\ tokens[p] < next ELSE tokens[p] < head)
    /\ (head = next \/ slots[Slot(head)][3] # 3)

Drain == <>(head = 3 /\ next = 3)
====
