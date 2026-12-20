import Frames

open ArrayFrame

namespace HeaderFrame

/-- A payload update at a positive offset preserves the header. -/
theorem positive_offset_frame (memory : Int → Int) (header offset value : Int)
    (positive : 1 ≤ offset) :
    write memory (header + offset) value header = memory header := by
  apply frame
  omega

/-- The two consecutive read equalities share the same intermediate state. -/
theorem composed (memory : Int → Int) (header firstOffset secondOffset : Int)
    (firstPayload : 1 ≤ firstOffset) (secondPayload : 1 ≤ secondOffset) :
    write (write memory (header + firstOffset) 10) (header + secondOffset) 20 header =
      memory header := by
  calc
    _ = write memory (header + firstOffset) 10 header :=
      positive_offset_frame _ _ _ _ secondPayload
    _ = memory header := positive_offset_frame _ _ _ _ firstPayload

/-- After dropping only the first premise, that write can change the header. -/
theorem missing_first :
    ∃ (memory : Int → Int) (header firstOffset secondOffset : Int),
      1 ≤ secondOffset ∧
      write (write memory (header + firstOffset) 10) (header + secondOffset) 20 header ≠
        memory header := by
  exact ⟨fun _ => 0, 0, 0, 1, by decide⟩

/-- After dropping only the second premise, the last write can change the header. -/
theorem missing_second :
    ∃ (memory : Int → Int) (header firstOffset secondOffset : Int),
      1 ≤ firstOffset ∧
      write (write memory (header + firstOffset) 10) (header + secondOffset) 20 header ≠
        memory header := by
  exact ⟨fun _ => 0, 0, 1, 0, by decide⟩

/-- The writers may share a payload cell, with ordinary last-write semantics. -/
theorem shared_payload :
    let initial : Int → Int := fun _ => 0
    let after := write (write initial (0 + 1) 10) (0 + 1) 20
    after 0 = initial 0 ∧ after 1 = 20 := by decide

#print axioms positive_offset_frame
#print axioms composed
#print axioms missing_first
#print axioms missing_second
#print axioms shared_payload

end HeaderFrame
