---- MODULE ReadersWriter ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS AllowBypass, CollideWriter, FairX
VARIABLES queue, holders, phases, issued
vars == <<queue, holders, phases, issued>>
Readers == 1..2
Writers == 3..4
Clients == Readers \cup Writers
Values(items) == {items[i] : i \in DOMAIN items}
BoolCode(v) == IF v THEN 1 ELSE 0

RequestGuard(state) == (state = 0)
ReaderGuard(state, writer_holds, writer_ahead) == ((state = 1) /\ (writer_holds = 0) /\ (writer_ahead = 0))
WriterGuard(state, front, empty) == ((state = 1) /\ (front = 1) /\ (empty = 1))
ReleaseGuard(state) == (state = 2)

Init == /\ queue = <<>>
        /\ holders = {}
        /\ phases = <<0, 0, 0, 0>>
        /\ issued = <<>>

Request(c) ==
    /\ RequestGuard(phases[c])
    /\ queue' = Append(queue, c)
    /\ phases' = [phases EXCEPT ![c] = 1]
    /\ issued' = Append(issued, c)
    /\ UNCHANGED holders

WriterAhead(c) ==
    \E i,j \in DOMAIN queue : i < j /\ queue[i] \in Writers /\ queue[j] = c

Eligible(c) ==
    IF c \in Readers THEN
        ReaderGuard(phases[c], BoolCode(holders \cap Writers /= {}), BoolCode(~AllowBypass /\ WriterAhead(c)))
    ELSE
        WriterGuard(phases[c], BoolCode(IF queue = <<>> THEN FALSE ELSE Head(queue) = c),
                    BoolCode(holders = {} \/ (CollideWriter /\ Cardinality(holders) = 1 /\ holders \subseteq Readers)))

Grant(c) ==
    /\ Eligible(c)
    /\ queue' = SelectSeq(queue, LAMBDA item : item /= c)
    /\ phases' = [phases EXCEPT ![c] = 2]
    /\ holders' = holders \cup {c}
    /\ UNCHANGED issued

Release(c) ==
    /\ ReleaseGuard(phases[c])
    /\ holders' = holders \ {c}
    /\ phases' = [phases EXCEPT ![c] = 3]
    /\ UNCHANGED <<queue, issued>>

Next == \E c \in Clients : Request(c) \/ Grant(c) \/ Release(c)
SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A c \in Clients : WF_vars(Release(c)))
    /\ (\A c \in Clients \ {3} : WF_vars(Grant(c)))
    /\ (IF FairX THEN WF_vars(Grant(3)) ELSE TRUE)

EarlierWriter(c) ==
    \E i,j \in DOMAIN issued : i < j /\ issued[j] = c /\ issued[i] \in Writers /\ phases[issued[i]] = 1

Safety ==
    /\ phases \in [Clients -> 0..3]
    /\ Len(issued) = Cardinality(Values(issued))
    /\ Values(issued) = {c \in Clients : phases[c] /= 0}
    /\ queue = SelectSeq(issued, LAMBDA c : phases[c] = 1)
    /\ holders = {c \in Clients : phases[c] = 2}
    /\ Values(queue) \cap holders = {}
    /\ (holders \cap Writers /= {} => Cardinality(holders) = 1)
    /\ (\A c \in holders \cap Readers : ~EarlierWriter(c))

EventuallyFinished == \A c \in Clients : (phases[c] = 1) ~> (phases[c] = 3)
====
