---- MODULE Parked ----
EXTENDS Queue

ParkedInit ==
    /\ outcomes = <<1,1,1>>
    /\ head = 0 /\ next = 2
    /\ slots = <<<<1,0,1>>,<<2,1,2>>>>
    /\ tokens = <<0,1,3>> /\ phase = <<1,2,0>>
    /\ issued = <<1,2>> /\ delivered = <<>> /\ consumers = <<>>
    /\ stale = 0

ParkedBase == ParkedInit /\ [][Next]_vars
KeepFair ==
    /\ (\A p \in Producers : WF_vars(Reserve(p)))
    /\ WF_vars(Resolve(2)) /\ WF_vars(Resolve(3))
    /\ WF_vars(TakeAny)

ParkedFullFair == ParkedBase /\ KeepFair /\ WF_vars(Resolve(1))
ParkedWithoutPResolve == ParkedBase /\ KeepFair

====
