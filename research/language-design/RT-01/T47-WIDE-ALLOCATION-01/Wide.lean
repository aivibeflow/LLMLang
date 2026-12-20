import Std

namespace WideAllocation

def base : Nat := 2 ^ 32

def lowProduct (m f : Nat) : Nat := m % base * f
def upperProduct (m f : Nat) : Nat := m / base * f + lowProduct m f / base

theorem product_identity (m f : Nat) :
    base * upperProduct m f + lowProduct m f % base = m * f := by
  have h := Nat.mod_add_div m base
  have low := Nat.mod_add_div (lowProduct m f) base
  unfold upperProduct
  rw [Nat.mul_add]
  calc
    _ = lowProduct m f + base * (m / base * f) := by omega
    _ = (m % base + base * (m / base)) * f := by
      simp [lowProduct, Nat.add_mul, Nat.mul_assoc]
    _ = m * f := by rw [h]

theorem limb_bounds (m f : Nat) (wide : m < 2 ^ 64) (narrow : f < 2 ^ 32) :
    lowProduct m f < 2 ^ 64 ∧ upperProduct m f < 2 ^ 64 := by
  have b : 0 < base := by decide
  have rem := Nat.mod_lt m b
  have small : f < base := narrow
  have boundProduct := Nat.lt_of_le_of_lt (Nat.mul_le_mul_left m (Nat.le_of_lt small))
    (Nat.mul_lt_mul_of_pos_right wide b)
  have right : m * f < base * (2 ^ 64) := by
    simpa only [Nat.mul_comm base (2 ^ 64)] using boundProduct
  have eq := product_identity m f
  have upper : base * upperProduct m f < base * (2 ^ 64) := by omega
  refine ⟨?_, Nat.lt_of_mul_lt_mul_left upper⟩
  change m % base * f < 2 ^ 64
  exact Nat.lt_of_le_of_lt (Nat.mul_le_mul_left _ (Nat.le_of_lt small))
    (by simpa [base] using Nat.mul_lt_mul_of_pos_right rem b)

def advance (divisor : Nat) (state : Nat × Nat) (bit : Nat) : Nat × Nat :=
  let doubled := 2 * state.2 + bit
  if divisor ≤ doubled then (2 * state.1 + 1, doubled - divisor)
  else (2 * state.1, doubled)

theorem step_invariant (d q r bit : Nat) (bounded : r < d) (digit : bit ≤ 1) :
    let next := advance d (q, r) bit
    next.1 * d + next.2 = 2 * (q * d + r) + bit ∧ next.2 < d := by
  unfold advance
  dsimp only
  split
  · simp only [Nat.add_mul, Nat.mul_assoc, Nat.one_mul, Nat.mul_add]
    omega
  · simp only [Nat.mul_assoc, Nat.mul_add]
    omega

def digits (bits : List Nat) (state : Nat × Nat) (d : Nat) : Nat × Nat :=
  bits.foldl (advance d) state

def decodeFrom (bits : List Nat) (seen : Nat) : Nat :=
  bits.foldl (fun accumulated bit => 2 * accumulated + bit) seen

theorem divide_invariant (bits : List Nat) (d : Nat) (valid : ∀ bit ∈ bits, bit ≤ 1)
    (state : Nat × Nat) (bounded : state.2 < d) :
    let final := digits bits state d
    final.1 * d + final.2 = decodeFrom bits (state.1 * d + state.2) ∧ final.2 < d := by
  induction bits generalizing state with
  | nil => exact ⟨rfl, bounded⟩
  | cons bit rest ih =>
      have step := step_invariant d state.1 state.2 bit bounded (valid bit (by simp))
      have tail := ih (fun value member => valid value (by simp [member])) (advance d state bit) step.2
      simpa only [digits, decodeFrom, List.foldl_cons, step.1] using tail

theorem remainder_fits (d remainder bit : Nat)
    (divisor : d < 2 ^ 38) (under : remainder < d) (binary : bit ≤ 1) :
    2 * remainder + bit < 2 ^ 64 := by omega

def roundMagnitude (q r d : Nat) : Nat :=
  if 2 * r > d ∨ (2 * r = d ∧ q % 2 = 1) then q + 1 else q

theorem half_even (q r d : Nat) (half : 2 * r = d) : roundMagnitude q r d % 2 = 0 := by
  unfold roundMagnitude
  split <;> omega

theorem nearest_neighbor (q r d : Nat) (residue : r < d) :
    let chosen := roundMagnitude q r d
    let distance := if chosen = q then r else d - r
    (chosen = q ∨ chosen = q + 1) ∧ distance ≤ r ∧ distance ≤ d - r := by
  unfold roundMagnitude
  split <;> simp <;> omega

theorem min_magnitude (x : Int) (low : -(2 ^ 63) ≤ x) (negative : x < 0) :
    -(x + 1) + 1 = -x ∧ 0 ≤ -(x + 1) ∧ -(x + 1) < 2 ^ 63 := by omega

theorem overflow_examples :
    roundMagnitude (2 ^ 63) 0 1 = 2 ^ 63 ∧
    roundMagnitude (2 ^ 63 - 1) 1 2 > 2 ^ 63 - 1 ∧
    roundMagnitude 2 1 2 = 2 ∧ roundMagnitude 3 1 2 = 4 := by decide

theorem weight_bound (count total : Nat) (n : count ≤ 64) (weights : total ≤ count * (2 ^ 32 - 1)) :
    total < 2 ^ 38 := by omega

def floors (m w : Nat) (weights : List Nat) := weights.map (fun rate => m * rate / w)
def residues (m w : Nat) (weights : List Nat) := weights.map (fun rate => m * rate % w)

theorem quota_partition (m w : Nat) (weights : List Nat) :
    m * weights.sum = w * (floors m w weights).sum + (residues m w weights).sum := by
  induction weights with
  | nil => simp [floors, residues]
  | cons first tail ih =>
      have division := Nat.mod_add_div (m * first) w
      simp only [List.sum_cons, floors, residues, List.map_cons, Nat.mul_add] at *
      omega

theorem leftovers (m : Nat) (weights : List Nat) (positive : weights.sum > 0) :
    let w := weights.sum
    let spent := (floors m w weights).sum
    spent ≤ m ∧ w * (m - spent) = (residues m w weights).sum := by
  let w := weights.sum
  change (floors m w weights).sum ≤ m ∧
    w * (m - (floors m w weights).sum) = (residues m w weights).sum
  have partition := quota_partition m w weights
  have expand : m * weights.sum = w * m := Nat.mul_comm _ _
  rw [expand] at partition
  have within : w * (floors m w weights).sum ≤ w * m := by omega
  refine ⟨Nat.le_of_mul_le_mul_left within positive, ?_⟩
  rw [Nat.mul_sub_left_distrib]
  omega

def positiveCount : List Nat → Nat
  | [] => 0
  | entry :: tail => (if 0 < entry then 1 else 0) + positiveCount tail

theorem positive_residue_bound (w : Nat) (remainders : List Nat)
    (valid : ∀ r ∈ remainders, r < w) :
    remainders.sum ≤ (w - 1) * positiveCount remainders := by
  induction remainders with
  | nil => simp [positiveCount]
  | cons r tail ih =>
      have within := valid r (by simp)
      have bound := ih (fun value present => valid value (by simp [present]))
      by_cases positive : 0 < r
      · simp only [List.sum_cons, positiveCount, ite_eq_left positive, Nat.mul_add, Nat.mul_one]
        omega
      · simp only [List.sum_cons, positiveCount, ite_eq_right positive, Nat.zero_add]
        omega

theorem winners_exclude_zero (w leftover : Nat) (remainders : List Nat)
    (someExtra : leftover > 0) (weight : w > 0) (total : w * leftover = remainders.sum)
    (valid : ∀ r ∈ remainders, r < w) : leftover < positiveCount remainders := by
  have bound := positive_residue_bound w remainders valid
  by_cases enough : leftover < positiveCount remainders
  · exact enough
  · have tooMany : positiveCount remainders ≤ leftover := by omega
    have limit := Nat.mul_le_mul_left (w - 1) tooMany
    have gap := Nat.mul_lt_mul_of_pos_right (show w - 1 < w by omega) someExtra
    omega

theorem exchange (whole rHigh rLow : Nat) (inside : rHigh ≤ whole) (order : rLow ≤ rHigh) :
    whole - rHigh + rLow ≤ whole - rLow + rHigh ∧
      (rLow < rHigh → whole - rHigh + rLow < whole - rLow + rHigh) := by omega

def magnitudeShares (floors : List Nat) (awarded : List Bool) : List Nat :=
  List.zipWith (fun q extra => q + if extra then 1 else 0) floors awarded

theorem conserve_shares (floors : List Nat) (awarded : List Bool)
    (same : floors.length = awarded.length) :
    (magnitudeShares floors awarded).sum = floors.sum + awarded.count true := by
  induction floors generalizing awarded with
  | nil =>
      cases awarded
      · rfl
      · simp at same
  | cons first tail ih =>
      cases awarded with
      | nil => simp at same
      | cons extra rest =>
          have lengths : tail.length = rest.length := by simpa using same
          have tailSum := ih rest lengths
          unfold magnitudeShares at tailSum
          cases extra <;> simp [magnitudeShares, tailSum, Nat.add_assoc, Nat.add_left_comm, Nat.add_comm]

#print axioms product_identity
#print axioms limb_bounds
#print axioms step_invariant
#print axioms divide_invariant
#print axioms remainder_fits
#print axioms half_even
#print axioms nearest_neighbor
#print axioms min_magnitude
#print axioms overflow_examples
#print axioms weight_bound
#print axioms quota_partition
#print axioms leftovers
#print axioms winners_exclude_zero
#print axioms exchange
#print axioms conserve_shares

end WideAllocation
