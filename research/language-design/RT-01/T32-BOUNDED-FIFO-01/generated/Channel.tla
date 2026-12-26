---- MODULE Channel ----
EXTENDS Naturals, Sequences

CONSTANTS WrongEnd, FairRemoval
VARIABLES queue, put_count, is_closed, posted, received, receivers
vars == <<queue, put_count, is_closed, posted, received, receivers>>
Producers == 1..2
Consumers == 1..2
Item(p, n) == (p - 1) * 2 + n
BoolCode(v) == IF v THEN 1 ELSE 0

PutGuard(submitted, size) == ~((submitted >= 2) \/ (size >= 2))
TakeGuard(size, closed) == ~((size <= 0))

Init == /\ queue = <<>>
        /\ put_count = <<0, 0>>
        /\ is_closed = FALSE
        /\ posted = <<>>
        /\ received = <<>>
        /\ receivers = <<>>

Put(p) ==
    /\ PutGuard(put_count[p], Len(queue))
    /\ LET value == Item(p, put_count[p] + 1)
       IN /\ queue' = Append(queue, value)
          /\ posted' = Append(posted, value)
          /\ put_count' = [put_count EXCEPT ![p] = @ + 1]
          /\ is_closed' = (Len(posted') = 4)
    /\ UNCHANGED <<received, receivers>>

Take(c) ==
    /\ TakeGuard(Len(queue), BoolCode(is_closed))
    /\ IF WrongEnd THEN
       /\ received' = Append(received, queue[Len(queue)])
       /\ queue' = SubSeq(queue, 1, Len(queue) - 1)
       ELSE
       /\ received' = Append(received, Head(queue))
       /\ queue' = Tail(queue)
    /\ receivers' = Append(receivers, c)
    /\ UNCHANGED <<put_count, is_closed, posted>>

Remove == \E c \in Consumers : Take(c)
Next == (\E p \in Producers : Put(p)) \/ Remove
SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A p \in Producers : WF_vars(Put(p)))
    /\ (IF FairRemoval THEN WF_vars(Remove) ELSE TRUE)

Safety ==
    /\ Len(queue) <= 2
    /\ put_count \in [Producers -> 0..2]
    /\ is_closed = (Len(posted) = 4)
    /\ Len(received) = Len(receivers)
    /\ received \o queue = posted
    /\ \A p \in Producers :
       SelectSeq(posted, LAMBDA item : (item - 1) \div 2 + 1 = p)
       = [i \in 1..put_count[p] |-> Item(p, i)]

EventuallyDrained == <>(is_closed /\ queue = <<>>)
FullEventuallyVacant == (Len(queue) = 2) ~> (Len(queue) < 2)
====
