import Std

abbrev Word := BitVec 16 × BitVec 64

def canonical (magnitude : Word) : Bool :=
  ((magnitude.1 &&& 0x7fff) != 0) == magnitude.2.getLsbD 63

def source (magnitude : Word) (donor : BitVec 16) : Word :=
  let exponent := magnitude.1 &&& 0x7fff
  let sign := donor &&& 0x8000
  let combined := (exponent ||| sign, magnitude.2)
  let valid := canonical combined
  (if valid then combined.1 else 0x7fff, if valid then combined.2 else 0xc000000000000000)

-- Word effects of the recognized linked O3 symbol under the declared ABI.
-- The two SETcc bytes encode nonzero masked exponent and nonnegative significand.
-- XOR sets the zero flag consumed by both CMOVNE instructions.
def loadedWords (magnitude : Word) (donor : BitVec 16) : Word :=
  let eax := magnitude.1.zeroExtend 32 &&& 0x00007fff
  let ecx := (donor.zeroExtend 32 &&& 0xffff8000) ||| eax
  let al := eax != 0
  let sil := !magnitude.2.getLsbD 63
  let move := al != sil
  (if move then ecx.extractLsb' 0 16 else 0x7fff,
   if move then magnitude.2 else 0xc000000000000000)

private theorem mask_after_copy (high donor : BitVec 16) :
    ((high &&& 0x7fff) ||| (donor &&& 0x8000)) &&& 0x7fff = high &&& 0x7fff := by
  rw [BitVec.and_or_distrib_right, BitVec.and_assoc, BitVec.and_assoc]
  simp

private theorem widened_mask (high : BitVec 16) :
    high.zeroExtend 32 &&& 0x00007fff = (high &&& 0x7fff).zeroExtend 32 := by
  simp

private theorem low16_after_merge (high donor : BitVec 16) :
    ((donor.zeroExtend 32 &&& 0xffff8000) |||
      (high.zeroExtend 32 &&& 0x00007fff)).extractLsb' 0 16 =
    (high &&& 0x7fff) ||| (donor &&& 0x8000) := by
  rw [← BitVec.setWidth_eq_extractLsb' (by decide : 16 ≤ 32)]
  simp [BitVec.or_comm]

private theorem widened_nonzero (x : BitVec 16) :
    (x.zeroExtend 32 != 0) = (x != 0) := by
  by_cases h : x = 0
  · simp [h]
  · have other : x.setWidth 32 ≠ 0 := by
      intro zero
      have narrow := congrArg (BitVec.setWidth 16) zero
      simp at narrow
      exact h narrow
    change (x.setWidth 32 != 0) = (x != 0)
    simp only [bne_eq, beq_false_of_ne other, beq_false_of_ne h]

private theorem condition (a b : Bool) : (a != !b) = (a == b) := by
  cases a <;> cases b <;> rfl

theorem selected_word_correspondence (magnitude : Word) (donor : BitVec 16) :
    loadedWords magnitude donor = source magnitude donor := by
  rcases magnitude with ⟨high, low⟩
  simp only [loadedWords, source, canonical]
  rw [low16_after_merge, widened_mask, widened_nonzero, condition]
  simp only [mask_after_copy]

theorem canonical_sign_copy (magnitude : Word) (donor : BitVec 16)
    (valid : canonical magnitude = true) :
    source magnitude donor = ((magnitude.1 &&& 0x7fff) ||| (donor &&& 0x8000), magnitude.2) := by
  rcases magnitude with ⟨high, low⟩
  simp only [canonical] at valid
  simp only [source, canonical, mask_after_copy, valid, ite_true]

#print axioms selected_word_correspondence
#print axioms canonical_sign_copy
