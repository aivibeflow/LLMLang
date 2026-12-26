------------------------------- MODULE Scheduler -------------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS FairDispatch, EarlyPublication
VARIABLES jobs, queue
vars == <<jobs, queue>>

Tasks == {"A", "B"}
Workers == {"X", "Y"}
Idle(worker) == \A t \in Tasks : jobs[t].owner # worker

InitialJob ==
    [phase |-> "absent", location |-> "none", owner |-> "none",
     claims |-> 0, cancel |-> FALSE, wait |-> 0, pending |-> FALSE,
     bodyUsed |-> FALSE, cleanupUsed |-> FALSE, cleaned |-> FALSE,
     outcome |-> "undecided"]

Init == /\ jobs = [t \in Tasks |-> InitialJob]
        /\ queue = <<>>

Admit(t) ==
    /\ jobs[t].phase = "absent"
    /\ jobs' = [jobs EXCEPT ![t].phase = "body", ![t].location = "ready"]
    /\ queue' = Append(queue, t)

Claim(t, worker) ==
    /\ Idle(worker)
    /\ Len(queue) > 0
    /\ queue[1] = t
    /\ LET skip == jobs[t].phase = "body" /\ jobs[t].cancel
       IN jobs' = [jobs EXCEPT ![t].location = "run", ![t].owner = worker,
                    ![t].claims = @ + 1,
                    ![t].phase = IF skip THEN "cleanup" ELSE @,
                    ![t].outcome = IF skip THEN "cancelled" ELSE @]
    /\ queue' = Tail(queue)

Dispatch(t) == \E w \in Workers : Claim(t, w)

Cancel(t) ==
    /\ jobs[t].phase = "body"
    /\ ~jobs[t].cancel
    /\ LET park == jobs[t].location = "park"
       IN /\ jobs' = [jobs EXCEPT ![t].cancel = TRUE,
                        ![t].location = IF park THEN "ready" ELSE @,
                        ![t].wait = IF park THEN 0 ELSE @]
          /\ queue' = IF park THEN Append(queue, t) ELSE queue

Arm(t) ==
    /\ jobs[t].location = "run"
    /\ jobs[t].wait = 0
    /\ LET body == jobs[t].phase = "body"
       IN /\ IF body THEN ~jobs[t].bodyUsed /\ ~jobs[t].cancel
             ELSE jobs[t].phase = "cleanup" /\ ~jobs[t].cleanupUsed /\ ~jobs[t].cleaned
          /\ jobs' = [jobs EXCEPT ![t].wait = IF body THEN 1 ELSE 2,
                        ![t].bodyUsed = @ \/ body, ![t].cleanupUsed = @ \/ ~body]
    /\ UNCHANGED queue

WakeBeforePark(t, generation) ==
    /\ jobs[t].location = "run"
    /\ jobs[t].wait = generation
    /\ ~jobs[t].pending
    /\ jobs' = [jobs EXCEPT ![t].pending = TRUE]
    /\ UNCHANGED queue

WakeParked(t, generation) ==
    /\ jobs[t].location = "park"
    /\ jobs[t].wait = generation
    /\ jobs' = [jobs EXCEPT ![t].location = "ready", ![t].wait = 0]
    /\ queue' = Append(queue, t)

Park(t) ==
    /\ jobs[t].location = "run"
    /\ jobs[t].wait > 0
    /\ LET ready == jobs[t].pending \/ (jobs[t].phase = "body" /\ jobs[t].cancel)
       IN /\ jobs' = [jobs EXCEPT ![t].location = IF ready THEN "ready" ELSE "park",
                        ![t].owner = "none", ![t].pending = FALSE,
                        ![t].wait = IF ready THEN 0 ELSE @]
          /\ queue' = IF ready THEN Append(queue, t) ELSE queue

BodyExit(t, outcome) ==
    /\ jobs[t].phase = "body"
    /\ jobs[t].location = "run"
    /\ jobs[t].wait = 0
    /\ outcome = "completed" \/ jobs[t].cancel
    /\ jobs' = [jobs EXCEPT ![t].phase = "cleanup", ![t].outcome = outcome]
    /\ UNCHANGED queue

Finish(t) ==
    /\ jobs[t].phase = "cleanup"
    /\ jobs[t].location = "run"
    /\ jobs[t].wait = 0
    /\ ~jobs[t].cleaned
    /\ jobs' = [jobs EXCEPT ![t].cleaned = TRUE]
    /\ UNCHANGED queue

Settle(t) ==
    /\ jobs[t].phase = "cleanup"
    /\ jobs[t].location = "run"
    /\ jobs[t].wait = 0
    /\ jobs[t].cleaned \/ EarlyPublication
    /\ jobs' = [jobs EXCEPT ![t].phase = "done", ![t].location = "none", ![t].owner = "none"]
    /\ UNCHANGED queue

WorkerStep(t) == Arm(t) \/ Park(t) \/ Finish(t) \/ Settle(t)
                 \/ (\E outcome \in {"completed", "cancelled"} : BodyExit(t, outcome))

Next == \E t \in Tasks :
    Admit(t) \/ Dispatch(t) \/ Cancel(t) \/ WorkerStep(t)
    \/ (\E g \in {1, 2} : WakeBeforePark(t, g) \/ WakeParked(t, g))

Safety ==
    /\ Len(queue) <= 2
    /\ \A i, j \in DOMAIN queue : i # j => queue[i] # queue[j]
    /\ \A w \in Workers : Cardinality({t \in Tasks : jobs[t].owner = w}) <= 1
    /\ \A t \in Tasks :
        /\ (jobs[t].location = "ready") <=> (\E i \in DOMAIN queue : queue[i] = t)
        /\ (jobs[t].location = "run") <=> (jobs[t].owner \in Workers)
        /\ jobs[t].claims \in 0..3
        /\ jobs[t].pending => (jobs[t].location = "run" /\ jobs[t].wait > 0)
        /\ jobs[t].location = "park" => (jobs[t].wait > 0 /\ ~jobs[t].pending)
        /\ jobs[t].wait # 0 => jobs[t].wait = (IF jobs[t].phase = "body" THEN 1 ELSE 2)
        /\ jobs[t].phase = "done" => (jobs[t].cleaned /\ jobs[t].outcome # "undecided")

SafetySpec == Init /\ [][Next]_vars
ProgressSpec == SafetySpec
    /\ (\A t \in Tasks :
           WF_vars(WorkerStep(t)) /\ (IF FairDispatch THEN WF_vars(Dispatch(t)) ELSE TRUE)
           /\ (\A generation \in {1, 2} : WF_vars(WakeParked(t, generation))))
EventuallyDone == \A t \in Tasks : (jobs[t].phase # "absent") ~> (jobs[t].phase = "done")

===============================================================================
