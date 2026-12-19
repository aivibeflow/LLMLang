---- MODULE Abstract ----
EXTENDS Naturals

VARIABLES abstract
avs == <<abstract>>
Tasks == 1..2
Workers == 1..2

Set(t, row) == abstract' = [abstract EXCEPT ![t] = row]
AInit == abstract = [t \in Tasks |-> [p |-> 0, w |-> 0, e |-> 0, used |-> 0,
                                      reg |-> 0, signaled |-> 0, cancel |-> 0,
                                      result |-> 0, cleaned |-> 0, wakes |-> 0]]

Queued(j) == j.p = 0
Held(j) == j.p = 1
Waiting(j) == j.p = 2
Discharge(j, choice) == [j EXCEPT !.p = 3, !.w = 0, !.reg = 0,
                         !.signaled = 0, !.result = choice]

AClaim(t,w) ==
    LET j == abstract[t]
    IN /\ Queued(j) /\ j.e < 3
       /\ \A other \in Tasks : abstract[other].w # w
       /\ Set(t, [j EXCEPT !.p = 1, !.w = w, !.e = @ + 1])

APrivateRegister(t) ==
    LET j == abstract[t]
    IN /\ Held(j) /\ j.reg = 0 /\ j.used < 2 /\ j.cancel = 0
       /\ Set(t, [j EXCEPT !.reg = j.used + 1])

AWake(t) ==
    LET j == abstract[t]
    IN IF Held(j)
       THEN /\ j.reg > 0 /\ j.signaled = 0
            /\ Set(t, [j EXCEPT !.signaled = 1, !.wakes = @ + 1])
       ELSE /\ Waiting(j)
            /\ Set(t, [j EXCEPT !.p = 0, !.reg = 0, !.used = @ + 1, !.wakes = @ + 1])

ARelease(t) ==
    LET j == abstract[t]
    IN /\ Held(j)
       /\ IF j.cancel = 1
          THEN Set(t, Discharge(j,2))
          ELSE IF j.reg = 0
               THEN /\ j.used = 2 /\ Set(t, Discharge(j,1))
               ELSE IF j.signaled = 1
                    THEN Set(t, [j EXCEPT !.p = 0, !.w = 0, !.reg = 0, !.signaled = 0, !.used = @ + 1])
                    ELSE Set(t, [j EXCEPT !.p = 2, !.w = 0])

ACancel(t) ==
    LET j == abstract[t]
    IN /\ j.cancel = 0 /\ j.p \in 0..2
       /\ IF Held(j) THEN Set(t, [j EXCEPT !.cancel = 1])
          ELSE Set(t, [Discharge(j,2) EXCEPT !.cancel = 1])

AFinish(t) ==
    LET j == abstract[t]
    IN /\ j.p = 3 /\ Set(t, [j EXCEPT !.p = 4, !.cleaned = 1])

APublish(t) ==
    LET j == abstract[t]
    IN /\ j.p = 4 /\ Set(t, [j EXCEPT !.p = 5])

ANext == \E t \in Tasks :
    (\E w \in Workers : AClaim(t,w)) \/ APrivateRegister(t) \/ AWake(t) \/ ARelease(t)
    \/ ACancel(t) \/ AFinish(t) \/ APublish(t)
ASpec == AInit /\ [][ANext]_avs
====
