---- MODULE Ledger ----
EXTENDS Integers, Sequences
CONSTANT AllowStale
Clients == {"X", "Y"}
Moves == {-4, -3, -2, -1, 1, 2, 3, 4}
Balance == 0..5
Phases == {"pending", "ready", "done"}
Empty == <<0, 0, -1>>
VARIABLES initial, commands, a, b, rev, phase, saved, ledger
vars == <<initial, commands, a, b, rev, phase, saved, ledger>>

Decision(p, q, d) ==
  IF d > 0
  THEN IF p < d THEN <<"Insufficient", p, q>>
       ELSE IF q + d > 5 THEN <<"Full", p, q>>
            ELSE <<"Posted", p - d, q + d>>
  ELSE IF q < -d THEN <<"Insufficient", p, q>>
       ELSE IF p - d > 5 THEN <<"Full", p, q>>
            ELSE <<"Posted", p - d, q + d>>

Init ==
  /\ a \in Balance
  /\ b \in Balance
  /\ initial = <<a, b>>
  /\ commands \in [Clients -> Moves]
  /\ rev = 0
  /\ phase = [c \in Clients |-> "pending"]
  /\ saved = [c \in Clients |-> Empty]
  /\ ledger = <<>>

Read(c) ==
  /\ phase[c] = "pending"
  /\ phase' = [phase EXCEPT ![c] = "ready"]
  /\ saved' = [saved EXCEPT ![c] = <<a, b, rev>>]
  /\ UNCHANGED <<initial, commands, a, b, rev, ledger>>

Publish(c) ==
  /\ phase[c] = "ready"
  /\ saved' = [saved EXCEPT ![c] = Empty]
  /\ UNCHANGED <<initial, commands>>
  /\ IF saved[c][3] /= rev /\ ~AllowStale
     THEN /\ phase' = [phase EXCEPT ![c] = "pending"]
          /\ UNCHANGED <<a, b, rev, ledger>>
     ELSE LET decision == Decision(saved[c][1], saved[c][2], commands[c]) IN
          /\ a' = decision[2]
          /\ b' = decision[3]
          /\ rev' = rev + 1
          /\ ledger' = Append(ledger, <<c, decision[1], a', b', rev'>>)
          /\ phase' = [phase EXCEPT ![c] = "done"]

Next == \E c \in Clients : Read(c) \/ Publish(c)
Base == Init /\ [][Next]_vars
ReadFair == \A c \in Clients : WF_vars(Read(c))
PublishFair == \A c \in Clients : WF_vars(Publish(c))
Fair == Base /\ ReadFair /\ PublishFair
NoXPublishFair == Base /\ ReadFair /\ WF_vars(Publish("Y"))

Complete == <> (\A c \in Clients : phase[c] = "done")
Safety ==
  /\ a \in Balance
  /\ b \in Balance
  /\ a + b = initial[1] + initial[2]
  /\ rev = Len(ledger)
  /\ rev \in 0..2
  /\ phase \in [Clients -> Phases]
  /\ \A c \in Clients :
      (phase[c] = "done") = (\E idx \in 1..rev : ledger[idx][1] = c)
  /\ \A idx \in 1..rev :
        LET row == ledger[idx]
            pa == IF idx = 1 THEN initial[1] ELSE ledger[idx - 1][3]
            pb == IF idx = 1 THEN initial[2] ELSE ledger[idx - 1][4]
            wanted == Decision(pa, pb, commands[row[1]])
        IN row[2] = wanted[1] /\ row[3] = wanted[2] /\ row[4] = wanted[3] /\ row[5] = idx
  /\ (rev = 0 => <<a, b>> = initial)
  /\ (rev > 0 => <<a, b>> = <<ledger[rev][3], ledger[rev][4]>>)
====
