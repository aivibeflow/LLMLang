import Std

namespace QuotaTransfers

structure Charges where
  root : Int
  source : Int
  destination : Int
  deriving DecidableEq, Repr

def move (row : Charges) (remaining : Int) : Charges :=
  ⟨row.root, row.source - remaining, row.destination + remaining⟩

def close (row : Charges) (remaining : Int) : Charges :=
  ⟨row.root - remaining, row.source - remaining, row.destination⟩

theorem move_shared_root (row : Charges) (remaining cap : Int)
    (root : row.root = row.source + row.destination) (enough : 0 ≤ remaining ∧ remaining ≤ row.source)
    (accepts : row.destination + remaining ≤ cap) :
    let result := move row remaining
    result.root = row.root ∧ result.root = result.source + result.destination ∧
    0 ≤ result.source ∧ result.destination ≤ cap := by
  dsimp [move]
  omega

theorem zero_move (row : Charges) : move row 0 = row := by
  cases row
  simp [move]

theorem close_release (row : Charges) (remaining : Int) (root : row.root = row.source + row.destination)
    (enough : 0 ≤ remaining ∧ remaining ≤ row.source) :
    let result := close row remaining
    result.root = result.source + result.destination ∧ result.destination = row.destination ∧ 0 ≤ result.source := by
  dsimp [close]
  omega

theorem use_charge (spent remaining amount : Int) (bounded : 0 ≤ amount ∧ amount ≤ remaining) :
    (spent + amount) + (remaining - amount) = spent + remaining ∧
    0 ≤ remaining - amount := by omega

inductive Reply where
  | closed | denied | excess | moved | used | released
  deriving DecidableEq

inductive Command where
  | transfer (allowed : Bool)
  | consume (allowed : Bool)
  | settle
  deriving DecidableEq

def first (openJob : Bool) (action : Command) : Reply :=
  if !openJob then .closed else
    match action with
    | .transfer okay => if okay then .moved else .denied
    | .consume okay => if okay then .used else .excess
    | .settle => .released

def decideReply (saved : Option Reply) (openJob : Bool) (action : Command) : Reply × Bool :=
  match saved with
  | some already => (already, false)
  | none => (first openJob action, true)

theorem replay_immutable (reply : Reply) (state : Bool) (command : Command) :
    decideReply (some reply) state command = (reply, false) := rfl

theorem closed_first (command : Command) : decideReply none false command = (.closed, true) := rfl

theorem sample :
    let row : Charges := ⟨4, 3, 1⟩
    move row 1 = ⟨4, 2, 2⟩ ∧ close ⟨4, 2, 2⟩ 1 = ⟨3, 1, 2⟩ ∧
      move row 3 = ⟨4, 0, 4⟩ ∧ (move row 1).source ≠ (move row 3).source := by decide

#print axioms move_shared_root
#print axioms zero_move
#print axioms close_release
#print axioms use_charge
#print axioms replay_immutable
#print axioms closed_first
#print axioms sample

end QuotaTransfers
