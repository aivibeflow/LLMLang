---- MODULE Selected ----
EXTENDS Payment

SelectedInit ==
    /\ original_s = 2 /\ original_b = 1 /\ amount = 1
    /\ wallet = 1 /\ bank = 2 /\ escrow = 1
    /\ stage = 2 /\ verdict = 1 /\ cancel = 0
    /\ dispatched = TRUE /\ channel = {2} /\ last_loss = FALSE

SelectedNext == Dispatch \/ SendInstruction \/ DeliverInstruction \/ SendReply \/ DeliverReply
SelectedBase == SelectedInit /\ [][SelectedNext]_vars
KeepFair == WF_vars(Dispatch) /\ WF_vars(SendInstruction) /\ WF_vars(DeliverInstruction) /\ WF_vars(SendReply)
SelectedFullFair == SelectedBase /\ KeepFair /\ WF_vars(DeliverReply)
SelectedWithoutReplyFair == SelectedBase /\ KeepFair

====
