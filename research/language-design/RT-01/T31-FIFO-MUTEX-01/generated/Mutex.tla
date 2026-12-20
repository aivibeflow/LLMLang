---- MODULE Mutex ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Bypass, FairRelease
VARIABLES queue, owner, rounds, issued, retired
vars == <<queue, owner, rounds, issued, retired>>
Clients == 1..3
Tokens == 1..6
Token(c, r) == 2 * (c - 1) + r
Client(token) == IF token = 0 THEN 0 ELSE ((token - 1) \div 2) + 1
Values(sequence) == {sequence[i] : i \in DOMAIN sequence}
BoolCode(value) == IF value THEN 1 ELSE 0

RequestGuard(busy, count) == ((busy = 0) /\ (count < 2))
ClaimGuard(free, front) == ((free = 1) /\ (front = 1))
ReleaseGuard(owner_client, caller, presented, active) == ((owner_client = caller) /\ (presented = active) /\ (active > 0))

Init == /\ queue = <<>>
        /\ owner = 0
        /\ rounds = <<0, 0, 0>>
        /\ issued = <<>>
        /\ retired = {}

Request(c) ==
    /\ RequestGuard(BoolCode(Client(owner) = c \/ \E t \in Values(queue) : Client(t) = c), rounds[c])
    /\ LET token == Token(c, rounds[c] + 1)
       IN /\ rounds' = [rounds EXCEPT ![c] = @ + 1]
          /\ queue' = Append(queue, token)
          /\ issued' = Append(issued, token)
    /\ UNCHANGED <<owner, retired>>

Claim(c) ==
    /\ queue /= <<>>
    /\ LET matches == {t \in Values(queue) : Client(t) = c}
       IN /\ ClaimGuard(BoolCode(owner = 0), BoolCode(IF Bypass THEN matches /= {} ELSE Client(Head(queue)) = c))
          /\ \E t \in (IF Bypass THEN matches ELSE {Head(queue)}) :
               /\ owner' = t
               /\ queue' = SelectSeq(queue, LAMBDA item : item /= t)
    /\ UNCHANGED <<rounds, issued, retired>>

Release(c) ==
    /\ ReleaseGuard(Client(owner), c, owner, owner)
    /\ owner' = 0
    /\ retired' = retired \cup {owner}
    /\ UNCHANGED <<queue, rounds, issued>>

Next == \E c \in Clients : Request(c) \/ Claim(c) \/ Release(c)
SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A c \in Clients : WF_vars(Claim(c)))
    /\ (IF FairRelease THEN (\A c \in Clients : WF_vars(Release(c))) ELSE TRUE)

ExpectedTokens == UNION { {Token(c, r) : r \in 1..rounds[c]} : c \in Clients}
OwnerTokens == IF owner = 0 THEN {} ELSE {owner}
Outstanding == SelectSeq(issued, LAMBDA t : t \notin retired)
Safety ==
    /\ owner \in 0..6
    /\ rounds \in [Clients -> 0..2]
    /\ Values(issued) = ExpectedTokens
    /\ Len(issued) = Cardinality(Values(issued))
    /\ retired \subseteq Values(issued)
    /\ OwnerTokens \cap Values(queue) = {}
    /\ Values(queue) \cup OwnerTokens = Values(Outstanding)
    /\ Len(queue) = Cardinality(Values(queue))
    /\ retired = Values(SubSeq(issued, 1, Cardinality(retired)))
    /\ IF owner = 0 THEN queue = Outstanding ELSE
       (Outstanding /= <<>> /\ owner = Head(Outstanding) /\ queue = Tail(Outstanding))

EventuallyReleased == \A token \in Tokens : (token \in Values(issued)) ~> (token \in retired)
====
