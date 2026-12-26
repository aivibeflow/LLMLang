---- MODULE Concrete ----
EXTENDS Naturals, FiniteSets

CONSTANTS LostWake, DoubleClaim, EarlyPublish, FairDispatch
VARIABLES jobs, ready
vars == <<jobs,ready>>
Tasks == 1..2
Workers == 1..2

RightGuard(owner, generation, worker, epoch) == ((owner = worker) /\ (generation = epoch))
WakeGuard(registered, given) == (registered = given)
PublishGuard(life, complete) == ((life = 5) /\ (complete = 1))

Init ==
    /\ jobs = [t \in Tasks |-> [p |-> 0, w |-> 0, e |-> 0, used |-> 0,
                              reg |-> 0, pending |-> 0, cancel |-> 0,
                              result |-> 0, cleaned |-> 0, wakes |-> 0]]
    /\ ready = Tasks

View == [t \in Tasks |->
    LET j == jobs[t]
        exposed == IF j.p <= 1 THEN j.p ELSE j.p - 1
    IN [p |-> exposed, w |-> j.w, e |-> j.e, used |-> j.used, reg |-> j.reg,
        signaled |-> j.pending, cancel |-> j.cancel, result |-> j.result,
        cleaned |-> j.cleaned, wakes |-> j.wakes]]

Abstraction == INSTANCE Abstract WITH abstract <- View
Refinement == Abstraction!ASpec

Claim(t,w) ==
    /\ t \in ready /\ jobs[t].e < 3
    /\ (DoubleClaim \/ \A other \in Tasks : jobs[other].w # w)
    /\ jobs' = [jobs EXCEPT ![t].p = 1, ![t].w = w, ![t].e = @ + 1]
    /\ ready' = ready \ {t}

Cleanup(j, choice) == [j EXCEPT !.p = 4, !.w = 0, !.reg = 0, !.pending = 0, !.result = choice]
Own(j,w,e) == RightGuard(j.w,j.e,w,e)

Register(t,w,e) ==
    /\ LET j == jobs[t]
       IN /\ j.p = 1 /\ Own(j,w,e)
          /\ (j.used < 2 \/ j.cancel = 1)
          /\ jobs' = [jobs EXCEPT ![t] = IF j.cancel = 1 THEN Cleanup(j,2)
                                        ELSE [j EXCEPT !.p = 2, !.reg = j.used + 1]]
    /\ UNCHANGED ready

Wake(t,g) ==
    /\ LET j == jobs[t]
       IN /\ WakeGuard(j.reg,g)
          /\ IF j.p = 2
             THEN /\ j.pending = 0
                  /\ jobs' = [jobs EXCEPT ![t].pending = IF LostWake THEN 0 ELSE 1,
                                          ![t].wakes = @ + 1]
                  /\ UNCHANGED ready
             ELSE /\ j.p = 3
                  /\ jobs' = [jobs EXCEPT ![t].p = 0, ![t].reg = 0, ![t].used = @ + 1, ![t].wakes = @ + 1]
                  /\ ready' = ready \cup {t}

Commit(t,w,e) ==
    LET j == jobs[t]
    IN /\ j.p = 2 /\ Own(j,w,e)
       /\ IF j.cancel = 1
          THEN /\ jobs' = [jobs EXCEPT ![t] = Cleanup(j,2)] /\ UNCHANGED ready
          ELSE IF j.pending = 1
               THEN /\ jobs' = [jobs EXCEPT ![t].p = 0, ![t].w = 0, ![t].reg = 0,
                                           ![t].pending = 0, ![t].used = @ + 1]
                    /\ ready' = ready \cup {t}
               ELSE /\ jobs' = [jobs EXCEPT ![t].p = 3, ![t].w = 0] /\ UNCHANGED ready

Return(t,w,e) ==
    LET j == jobs[t]
    IN /\ j.p \in {1,2} /\ Own(j,w,e)
       /\ (j.cancel = 1 \/ (j.p = 1 /\ j.used = 2))
       /\ jobs' = [jobs EXCEPT ![t] = Cleanup(j, IF j.cancel = 1 THEN 2 ELSE 1)]
       /\ UNCHANGED ready

Cancel(t) ==
    LET j == jobs[t]
    IN /\ j.cancel = 0 /\ j.p \in 0..3
       /\ IF j.p \in {1,2}
          THEN /\ jobs' = [jobs EXCEPT ![t].cancel = 1] /\ UNCHANGED ready
          ELSE /\ jobs' = [jobs EXCEPT ![t] = Cleanup([j EXCEPT !.cancel = 1],2)]
               /\ ready' = ready \ {t}

Finish(t) ==
    /\ jobs[t].p = 4
    /\ jobs' = [jobs EXCEPT ![t].p = 5, ![t].cleaned = 1]
    /\ UNCHANGED ready

Publish(t) ==
    /\ (PublishGuard(jobs[t].p,jobs[t].cleaned) \/ (EarlyPublish /\ jobs[t].p = 4))
    /\ jobs' = [jobs EXCEPT ![t].p = 6]
    /\ UNCHANGED ready

Dispatch(t) == \E w \in Workers : Claim(t,w)
RegisterAny(t) == \E w \in Workers, e \in 1..3 : Register(t,w,e)
CommitAny(t) == \E w \in Workers, e \in 1..3 : Commit(t,w,e)
ReturnAny(t) == \E w \in Workers, e \in 1..3 : Return(t,w,e)
WithRight(t) == RegisterAny(t) \/ CommitAny(t) \/ ReturnAny(t)
ParkedWake(t) == jobs[t].p = 3 /\ (\E g \in 1..2 : Wake(t,g))
Stale(t,w,e) == ~Own(jobs[t],w,e) /\ UNCHANGED vars
Next == \E t \in Tasks :
    Dispatch(t) \/ WithRight(t) \/ Cancel(t) \/ Finish(t) \/ Publish(t)
    \/ (\E g \in 1..2 : Wake(t,g)) \/ (\E w \in Workers, e \in 1..3 : Stale(t,w,e))

Safety ==
    /\ \A w \in Workers : Cardinality({t \in Tasks : jobs[t].w = w}) <= 1
    /\ \A t \in Tasks :
         LET j == jobs[t]
         IN /\ (t \in ready) = (j.p = 0)
            /\ (j.w # 0) = (j.p \in {1,2})
            /\ (j.reg # 0) = (j.p \in {2,3})
            /\ (j.pending = 1 => j.p = 2)
            /\ (j.reg # 0 => j.reg = j.used + 1)
            /\ j.used \in 0..2 /\ j.e \in 0..3 /\ j.wakes \in 0..2
            /\ (j.p = 6 => j.cleaned = 1 /\ j.result # 0)

SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A t \in Tasks :
          WF_vars(RegisterAny(t)) /\ WF_vars(CommitAny(t)) /\ WF_vars(ReturnAny(t))
          /\ WF_vars(ParkedWake(t)) /\ WF_vars(Finish(t)) /\ WF_vars(Publish(t))
          /\ (IF FairDispatch THEN WF_vars(Dispatch(t)) ELSE TRUE))
Settled == <> (\A t \in Tasks : jobs[t].p = 6)
====
