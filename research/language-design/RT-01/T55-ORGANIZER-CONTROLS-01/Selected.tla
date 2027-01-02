---- MODULE Selected ----
EXTENDS Concrete

SelectedInit ==
    /\ jobs = <<[p |-> 0, w |-> 0, e |-> 0, used |-> 0, reg |-> 0, pending |-> 0,
                  cancel |-> 0, result |-> 0, cleaned |-> 0, wakes |-> 0],
                 [p |-> 6, w |-> 0, e |-> 0, used |-> 0, reg |-> 0, pending |-> 0,
                  cancel |-> 1, result |-> 2, cleaned |-> 1, wakes |-> 0]>>
    /\ ready = {1}

SelectedBase == SelectedInit /\ [][Next]_vars
KeepFair ==
    /\ (\A t \in Tasks :
          WF_vars(RegisterAny(t)) /\ WF_vars(CommitAny(t)) /\ WF_vars(ReturnAny(t))
          /\ WF_vars(ParkedWake(t)) /\ WF_vars(Finish(t)) /\ WF_vars(Publish(t)))
    /\ WF_vars(Dispatch(2))
SelectedFullFair == SelectedBase /\ KeepFair /\ WF_vars(Dispatch(1))
SelectedWithoutAClaim == SelectedBase /\ KeepFair
SelectedStutter == SelectedInit /\ [][UNCHANGED vars]_vars /\ KeepFair

====
