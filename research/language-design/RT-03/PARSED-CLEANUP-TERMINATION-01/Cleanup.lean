import Std

inductive WorkResult where
  | unknown
  | finite (completed : Bool) (events : List Nat)
  deriving DecidableEq, Repr

def prependStep (r : WorkResult) : WorkResult :=
  match r with
  | .unknown => .unknown
  | .finite completed events => .finite completed (81 :: events)

def visitWork (budget fuel todo : Nat) : WorkResult :=
  match budget, fuel, todo with
  | 0, _, _ => .unknown
  | _ + 1, _, 0 => .finite true [83]
  | _ + 1, 0, _ + 1 => .finite false [82]
  | n + 1, f + 1, t + 1 => prependStep (visitWork n f t)

theorem two_steps_cap_unknown : visitWork 2 2 3 = .unknown := rfl
theorem three_steps_cap_unknown : visitWork 2 3 3 = .unknown := rfl
theorem authored_two_exhausts : visitWork 5 2 3 = .finite false [81, 81, 82] := rfl
theorem authored_three_finishes : visitWork 5 3 3 = .finite true [81, 81, 81, 83] := rfl

theorem step_rank (todo : Nat) : todo < todo + 1 := Nat.lt_succ_self todo

inductive Point where
  | poll
  | left
  deriving DecidableEq

def cleanupStep (observer : Nat) (point : Point) : Point :=
  match point with
  | .poll => if observer == 0 then .poll else .left
  | .left => .left

def repeated (n : Nat) (observations : Nat → Nat) : Point :=
  match n with
  | 0 => .poll
  | k + 1 => cleanupStep (observations k) (repeated k observations)

theorem stable_zero_retains_poll (observations : Nat → Nat)
    (zero : ∀ k, observations k = 0) (n : Nat) :
    repeated n observations = .poll := by
  induction n with
  | zero => rfl
  | succ k previous =>
    rw [repeated, previous, zero k]
    rfl

theorem exits_after_nonzero :
    repeated 2 (fun k => if k = 0 then 0 else 1) = .left := rfl

#print axioms two_steps_cap_unknown
#print axioms three_steps_cap_unknown
#print axioms authored_two_exhausts
#print axioms authored_three_finishes
#print axioms step_rank
#print axioms stable_zero_retains_poll
#print axioms exits_after_nonzero
