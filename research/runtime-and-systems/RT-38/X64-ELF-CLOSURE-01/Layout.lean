import Lean

namespace X64Image

structure Segment where
  offset : Nat
  virtualBase : Nat
  physicalBase : Nat
  fileSize : Nat
  memorySize : Nat
  deriving DecidableEq

/-- Bound an exact higher-half segment and its dedicated physical load window. -/
def inProfile (imageSize : Nat) (segment : Segment) : Prop :=
  segment.fileSize ≤ segment.memorySize ∧
  segment.offset + segment.fileSize ≤ imageSize ∧
  0xffff800000000000 ≤ segment.virtualBase ∧
  segment.virtualBase + segment.memorySize ≤ 2^64 ∧
  0x100000 ≤ segment.physicalBase ∧
  segment.physicalBase + segment.memorySize ≤ 0x200000

/-- Interpret an admitted virtual byte address as a file offset or zero-fill byte. -/
def material (segment : Segment) (address : Nat) : Option (Option Nat) :=
  if segment.virtualBase ≤ address ∧ address < segment.virtualBase + segment.memorySize then
    if address < segment.virtualBase + segment.fileSize then
      some (some (segment.offset + (address - segment.virtualBase)))
    else some none
  else none

/-- File-backed material can only read inside the admitted image. -/
theorem file_in_image (s : Segment) (imageSize address offset : Nat)
    (profile : inProfile imageSize s) (loaded : material s address = some (some offset)) :
    offset < imageSize := by
  unfold inProfile at profile
  unfold material at loaded
  split at loaded
  · split at loaded <;> simp_all <;> omega
  · simp at loaded

/-- The remainder of an admitted segment maps to zero-fill until its exclusive end. -/
theorem tail_is_zero (s : Segment) (address : Nat)
    (tail : s.virtualBase + s.fileSize ≤ address ∧ address < s.virtualBase + s.memorySize) :
    material s address = some none := by
  unfold material
  have within : s.virtualBase ≤ address ∧ address < s.virtualBase + s.memorySize := by omega
  have afterFile : ¬address < s.virtualBase + s.fileSize := by omega
  simp [within, afterFile]

/-- Two ordered, disjoint virtual byte ranges cannot assign material at the same address. -/
theorem no_shared_virtual_byte (left right : Segment) (address : Nat)
    (disjoint : left.virtualBase + left.memorySize ≤ right.virtualBase)
    (present : material left address ≠ none) : material right address = none := by
  by_cases within : left.virtualBase ≤ address ∧ address < left.virtualBase + left.memorySize
  · have outside : ¬(right.virtualBase ≤ address ∧ address < right.virtualBase + right.memorySize) := by omega
    simp [material, outside]
  · exact False.elim (present (by simp [material, within]))

#print axioms file_in_image
#print axioms tail_is_zero
#print axioms no_shared_virtual_byte

end X64Image
