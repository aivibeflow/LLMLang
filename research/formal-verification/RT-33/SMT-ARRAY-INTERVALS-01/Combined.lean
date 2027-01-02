import Frames

open ArrayFrame

namespace ArrayIntervals

/-- Two nonnegative offsets select addresses in disjoint half-open intervals. -/
theorem distinct_indices (src dst n readOffset writeOffset : Int)
    (separated : src + n ≤ dst) (readAt : 0 ≤ readOffset ∧ readOffset < n)
    (writeAt : 0 ≤ writeOffset ∧ writeOffset < n) :
    src + readOffset ≠ dst + writeOffset := by omega

/-- Joining the arithmetic indices to the array operation preserves the read-side frame. -/
theorem joined_frame (memory : Int → Int) (src dst n readOffset writeOffset r w value : Int)
    (separated : src + n ≤ dst) (readAt : 0 ≤ readOffset ∧ readOffset < n)
    (writeAt : 0 ≤ writeOffset ∧ writeOffset < n) (bindRead : r = src + readOffset)
    (bindWrite : w = dst + writeOffset) : write memory w value r = memory r := by
  have distinct := distinct_indices src dst n readOffset writeOffset separated readAt writeAt
  apply frame
  omega

/-- An unbound write index permits the same changed read despite disjoint arithmetic ranges. -/
theorem missing_write_binding :
    ∃ (memory : Int → Int) (src dst n readOffset writeOffset r w value : Int),
      src + n ≤ dst ∧ 0 ≤ readOffset ∧ readOffset < n ∧ 0 ≤ writeOffset ∧ writeOffset < n ∧
      r = src + readOffset ∧ write memory w value r ≠ memory r := by
  refine ⟨fun _ => 0, 0, 1, 1, 0, 0, 0, 0, 1, ?_⟩
  decide

/-- An inclusive read endpoint aliases the next interval at the adjacent boundary. -/
theorem inclusive_boundary :
    ∃ (memory : Int → Int) (src dst n readOffset writeOffset r w value : Int),
      src + n = dst ∧ 0 ≤ readOffset ∧ readOffset ≤ n ∧ 0 ≤ writeOffset ∧ writeOffset < n ∧
      r = src + readOffset ∧ w = dst + writeOffset ∧ write memory w value r ≠ memory r := by
  refine ⟨fun _ => 0, 0, 1, 1, 1, 0, 1, 1, 1, ?_⟩
  decide

#print axioms distinct_indices
#print axioms joined_frame
#print axioms missing_write_binding
#print axioms inclusive_boundary

end ArrayIntervals
