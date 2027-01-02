
theorem direct_O1 (bytes : List UInt8) (request : Int) (entered : admitted bytes request) :
    bounded bytes (reference bytes.length request) := by
  unfold admitted at entered
  unfold bounded reference
  omega

theorem alternative_O1 (bytes : List UInt8) (request : Int) (entered : admitted bytes request) :
    bounded bytes (alternative bytes.length request) := by
  unfold admitted at entered
  unfold bounded alternative
  omega

theorem direct_O2 (bytes : List UInt8) (request : Int) (entered : admitted bytes request) :
    observe reference bytes request = requestedResult bytes request entered := by
  have guard : bounded bytes request := direct_O1 bytes request entered
  simp [observe, entered, guard, reference, requestedResult]

theorem alternative_O2 (bytes : List UInt8) (request : Int) (entered : admitted bytes request) :
    observe alternative bytes request = requestedResult bytes request entered := by
  have equality : alternative bytes.length request = request := by
    unfold alternative
    omega
  have guard : bounded bytes request := direct_O1 bytes request entered
  simp [observe, entered, guard, equality, requestedResult]

-- An originally admissible request selects an out-of-range candidate.
example : admitted [128] 0 ∧ ¬ bounded [128] (shifted 1 0) := by decide
example : (observe shifted [128] 0).actual = none := by decide

-- Identical bytes do not imply identical element selection.
example : (observe shifted [128, 128] 0).byte = (observe reference [128, 128] 0).byte :=
  by decide
example : (observe shifted [128, 128] 0).slot ≠ (observe reference [128, 128] 0).slot :=
  by decide

theorem invalid_computed_index_has_no_load (select : Index) (bytes : List UInt8)
    (request : Int) (entered : admitted bytes request)
    (bad : ¬ bounded bytes (select bytes.length request)) :
    (observe select bytes request).actual = none := by
  simp [observe, entered, bad]

theorem signed_intermediates (bytes : List UInt8) (request : Int)
    (entered : admitted bytes request) :
    0 ≤ request ∧ request ≤ 2 ∧
    1 ≤ (bytes.length : Int) - request ∧ (bytes.length : Int) - request ≤ 3 ∧
    1 ≤ shifted bytes.length request ∧ shifted bytes.length request ≤ 3 := by
  unfold admitted at entered
  unfold shifted
  omega

#print axioms invalid_computed_index_has_no_load
#print axioms signed_intermediates
#print axioms direct_O1
#print axioms direct_O2
#print axioms alternative_O1
#print axioms alternative_O2
#print axioms physical_safe
#print axioms reached_cast_exact

def main : IO Unit := do
  let values : List UInt8 := [0, 128, 255]
  let make := fun tails => values.flatMap fun value => tails.map (value :: ·)
  let one := make [[]]
  let two := make one
  let three := make two
  for bytes in [[]] ++ one ++ two ++ three do
    for request in ([-1, 0, 1, 2, 3] : List Int) do
      for (label, select) in [("reference", reference), ("alternative", alternative), ("shifted", shifted)] do
        let seen := observe select bytes request
        let target := select bytes.length request
        let parts := [label, toString bytes, toString request, toString target,
                      toString seen.slot, toString seen.byte,
                      match seen.actual with | none => "-" | some slot => toString slot.val]
        IO.println (String.intercalate "\t" parts)
