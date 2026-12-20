import Lean

namespace ArrayFrame

/-- Immutable memory update with an explicit equality test for the address. -/
def write [DecidableEq Addr] (memory : Addr → Value) (address : Addr) (value : Value) : Addr → Value :=
  fun index => if index = address then value else memory index

/-- Selecting the updated address yields the written value. -/
theorem read_after_write [DecidableEq Addr] (memory : Addr → Value) (i : Addr) (v : Value) :
    write memory i v i = v := by simp [write]

/-- An address other than the destination retains its original value. -/
theorem frame [DecidableEq Addr] (memory : Addr → Value) (i j : Addr) (v : Value) (apart : i ≠ j) :
    write memory i v j = memory j := by simp [write, Ne.symm apart]

/-- Writing the same value keeps the entire extensional memory unchanged. -/
theorem same_value [DecidableEq Addr] (memory : Addr → Value) (i : Addr) :
    write memory i (memory i) = memory := by
  funext address
  by_cases h : address = i <;> simp [write, h]

/-- Stores at distinct addresses commute as final arrays. -/
theorem commute [DecidableEq Addr] (memory : Addr → Value) (i j : Addr) (v w : Value) (apart : i ≠ j) :
    write (write memory i v) j w = write (write memory j w) i v := by
  funext address
  by_cases hi : address = i
  · subst address
    simp [write, apart]
  · by_cases hj : address = j
    · subst address
      simp [write, Ne.symm apart]
    · simp [write, hi, hj]

/-- Restoring the saved value recovers the entire original array. -/
theorem restored [DecidableEq Addr] (memory : Addr → Value) (i : Addr) (v : Value) :
    write (write memory i v) i (memory i) = memory := by
  funext address
  by_cases h : address = i <;> simp [write, h]

/-- At aliased addresses a different write breaks the outside-frame conclusion. -/
theorem alias_frame_witness :
    ∃ (m : Nat → Nat) (i j v : Nat), i = j ∧ m i ≠ v ∧ write m i v j ≠ m j := by
  exact ⟨fun _ => 0, 0, 0, 1, rfl, by decide, by decide⟩

/-- Reversing two different writes to an aliased address changes the final array. -/
theorem alias_order_witness :
    ∃ (m : Nat → Nat) (i j v w : Nat), i = j ∧ v ≠ w ∧
      write (write m i v) j w ≠ write (write m j w) i v := by
  refine ⟨fun _ => 0, 0, 0, 1, 2, rfl, by decide, ?_⟩
  intro equal
  have selected := congrFun equal 0
  contradiction

/-- Equal final memory can hide a distinct intermediate observation. -/
theorem restored_trace_witness :
    ∃ (m : Nat → Nat) (i v : Nat), write (write m i v) i (m i) = m ∧ write m i v i ≠ m i := by
  exact ⟨fun _ => 0, 0, 1, restored _ _ _, by decide⟩

#print axioms read_after_write
#print axioms frame
#print axioms same_value
#print axioms commute
#print axioms restored
#print axioms alias_frame_witness
#print axioms alias_order_witness
#print axioms restored_trace_witness

end ArrayFrame
