---- MODULE Payment ----
EXTENDS Naturals, FiniteSets

CONSTANTS RefundAfterDispatch, FairReply
VARIABLES original_s, original_b, amount, wallet, bank, escrow, stage, verdict, cancel, dispatched, channel, last_loss
vars == <<original_s,original_b,amount,wallet,bank,escrow,stage,verdict,cancel,dispatched,channel,last_loss>>

HoldGuard(available, quantity) == (available >= quantity)
CreditGuard(baseline, quantity) == ((baseline + quantity) <= 4)

Init ==
    /\ original_s \in 0..3 /\ original_b \in 0..3 /\ amount \in 1..3
    /\ wallet = original_s /\ bank = original_b /\ escrow = 0
    /\ stage = 0 /\ verdict = 0 /\ cancel = 0 /\ dispatched = FALSE /\ channel = {} /\ last_loss = FALSE

Start ==
    /\ last_loss' = FALSE
    /\ stage = 0
    /\ IF HoldGuard(wallet, amount)
       THEN /\ wallet' = wallet - amount /\ escrow' = amount /\ stage' = 1
       ELSE /\ UNCHANGED <<wallet,escrow>> /\ stage' = 3
    /\ UNCHANGED <<original_s,original_b,amount,bank,verdict,cancel,dispatched,channel>>

Cancel ==
    /\ last_loss' = FALSE
    /\ stage # 0 /\ cancel = 0
    /\ IF stage = 1 \/ (RefundAfterDispatch /\ stage = 2)
       THEN /\ wallet' = wallet + escrow /\ escrow' = 0 /\ stage' = 4 /\ cancel' = 1
       ELSE /\ cancel' = 2 /\ UNCHANGED <<wallet,escrow,stage>>
    /\ UNCHANGED <<original_s,original_b,amount,bank,verdict,dispatched,channel>>

Dispatch ==
    /\ last_loss' = FALSE
    /\ stage = 1
    /\ stage' = 2 /\ dispatched' = TRUE
    /\ UNCHANGED <<original_s,original_b,amount,wallet,bank,escrow,verdict,cancel,channel>>

SendInstruction ==
    /\ last_loss' = FALSE
    /\ stage = 2 /\ 1 \notin channel
    /\ channel' = channel \cup {1}
    /\ UNCHANGED <<original_s,original_b,amount,wallet,bank,escrow,stage,verdict,cancel,dispatched>>

DeliverInstruction ==
    /\ last_loss' = FALSE
    /\ 1 \in channel
    /\ channel' = channel \ {1}
    /\ IF verdict # 0 THEN UNCHANGED <<bank,verdict>>
       ELSE IF CreditGuard(bank, amount)
            THEN /\ bank' = bank + amount /\ verdict' = 1
            ELSE /\ UNCHANGED bank /\ verdict' = 2
    /\ UNCHANGED <<original_s,original_b,amount,wallet,escrow,stage,cancel,dispatched>>

SendReply ==
    /\ last_loss' = FALSE
    /\ verdict # 0 /\ 2 \notin channel
    /\ channel' = channel \cup {2}
    /\ UNCHANGED <<original_s,original_b,amount,wallet,bank,escrow,stage,verdict,cancel,dispatched>>

DeliverReply ==
    /\ last_loss' = FALSE
    /\ 2 \in channel
    /\ channel' = channel \ {2}
    /\ IF stage = 2
       THEN /\ escrow' = 0
            /\ (IF verdict = 1 THEN stage' = 5 /\ UNCHANGED wallet
                 ELSE stage' = 6 /\ wallet' = wallet + escrow)
       ELSE UNCHANGED <<escrow,stage,wallet>>
    /\ UNCHANGED <<original_s,original_b,amount,bank,verdict,cancel,dispatched>>

Lose(message) ==
    /\ last_loss' = TRUE
    /\ message \in channel
    /\ channel' = channel \ {message}
    /\ UNCHANGED <<original_s,original_b,amount,wallet,bank,escrow,stage,verdict,cancel,dispatched>>

LoseAny == \E message \in {1,2} : Lose(message)
Restart == UNCHANGED vars
Next == Start \/ Cancel \/ Dispatch \/ SendInstruction \/ DeliverInstruction \/ SendReply \/ DeliverReply \/ LoseAny \/ Restart
SafetySpec == Init /\ [][Next]_vars
ReliableSuffix == <>[] (~last_loss)
ProgressSpec == SafetySpec /\ ReliableSuffix
    /\ WF_vars(Dispatch) /\ WF_vars(SendInstruction) /\ WF_vars(DeliverInstruction) /\ WF_vars(SendReply)
    /\ (IF FairReply THEN WF_vars(DeliverReply) ELSE TRUE)
Final == stage \in 3..6
Finality == (stage # 0) ~> Final

EconomicEscrow == IF verdict = 1 THEN 0 ELSE escrow
Safety ==
    /\ wallet \in 0..3 /\ bank \in 0..4 /\ escrow \in {0,amount}
    /\ wallet + bank + EconomicEscrow = original_s + original_b
    /\ (verdict # 0 => dispatched)
    /\ (verdict = 1 => bank = original_b + amount)
    /\ (verdict # 1 => bank = original_b)
    /\ (stage = 5 => verdict = 1 /\ escrow = 0)
    /\ (stage = 6 => verdict = 2 /\ escrow = 0)
    /\ (stage \in {1,2} => wallet + escrow = original_s /\ escrow = amount)
    /\ (stage = 3 => original_s < amount /\ ~dispatched)
    /\ (cancel = 1 => stage = 4)
====
