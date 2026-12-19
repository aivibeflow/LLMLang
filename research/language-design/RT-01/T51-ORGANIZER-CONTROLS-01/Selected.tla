---- MODULE Selected ----
EXTENDS Ledger

SelectedInit == Init /\ initial = <<3, 1>> /\ commands["X"] = -1 /\ commands["Y"] = 1
SelectedBase == SelectedInit /\ [][Next]_vars
SelectedFair == SelectedBase /\ ReadFair /\ PublishFair
SelectedWithoutXPublish == SelectedBase /\ ReadFair /\ WF_vars(Publish("Y"))

====
