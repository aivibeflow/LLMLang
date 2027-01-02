import Std

namespace CF007

structure Bank where
  sender : Int
  receiver : Int
  reserved : Int
  bank : Int
  deriving DecidableEq, Repr

def BalanceValid (s : Bank) : Prop :=
  0 ≤ s.sender ∧ 0 ≤ s.receiver ∧ 0 ≤ s.reserved ∧ 0 ≤ s.bank

def total (s : Bank) : Int := s.sender + s.receiver + s.reserved + s.bank

def fee (amount : Int) : Int := min 50 ((amount + 99) / 100)

def reserve (s : Bank) (amount : Int) : Bank :=
  ⟨s.sender - amount, s.receiver, s.reserved + amount, s.bank⟩

def refund (s : Bank) (amount : Int) : Bank :=
  ⟨s.sender + amount, s.receiver, s.reserved - amount, s.bank⟩

def settle (s : Bank) (amount commission : Int) : Bank :=
  ⟨s.sender, s.receiver + amount, s.reserved - amount - commission, s.bank + commission⟩

theorem fee_bounds (x : Int) (hx : 0 < x) : 1 ≤ fee x ∧ fee x ≤ 50 := by
  simp [fee, Int.le_min, Int.min_le_left]
  omega

theorem reserve_valid (s : Bank) (value : Int) (initial : BalanceValid s)
    (positive : 0 < value) (funded : value ≤ s.sender) :
    BalanceValid (reserve s value) ∧
      total (reserve s value) = total s ∧ value ≤ (reserve s value).reserved := by
  rcases initial with ⟨a, b, r, c⟩
  simp [BalanceValid, total, reserve]
  omega

theorem denial_restores (s : Bank) (x : Int) :
    refund (reserve s (x + fee x)) (x + fee x) = s := by
  cases s with
  | mk a b r c =>
    simp [refund, reserve]

theorem approval_settles (s : Bank) (x : Int) :
    settle (reserve s (x + fee x)) x (fee x) =
      ⟨s.sender - x - fee x, s.receiver + x, s.reserved, s.bank + fee x⟩ := by
  cases s with
  | mk a b r c =>
    simp [settle, reserve]
    omega

theorem approval_preserves_total (s : Bank) (x : Int) :
    total (settle (reserve s (x + fee x)) x (fee x)) = total s := by
  rw [approval_settles]
  simp [total]
  omega

theorem mutant_preserves_total_but_violates_frame (s : Bank) (x : Int) (hx : 0 < x) :
    total (refund (reserve s (x + fee x)) x) = total s ∧
      (refund (reserve s (x + fee x)) x).reserved ≠ s.reserved := by
  have bound := (fee_bounds x hx).1
  simp [total, refund, reserve]
  omega

end CF007

namespace CF008

structure Transfer (α : Type) where
  consumed : List α
  written : List α
  pending : List α
  deriving DecidableEq, Repr

def Safe (limit : Nat) (s : Transfer α) : Prop :=
  s.consumed = s.written ++ s.pending ∧ s.consumed.length ≤ limit

def readChunk (s : Transfer α) (data : List α) : Transfer α :=
  ⟨s.consumed ++ data, s.written, data⟩

def acceptPrefix (s : Transfer α) (count : Nat) : Transfer α :=
  ⟨s.consumed, s.written ++ s.pending.take count, s.pending.drop count⟩

theorem read_preserves (s : Transfer α) (data : List α) (limit : Nat)
    (h : Safe limit s) (empty : s.pending = [])
    (available : s.consumed.length + data.length ≤ limit) :
    Safe limit (readChunk s data) := by
  rcases h with ⟨sequence, _⟩
  have same : s.consumed = s.written := by simpa [empty] using sequence
  exact ⟨by simp [readChunk, same], by simpa [readChunk] using available⟩

theorem write_preserves (s : Transfer α) (count limit : Nat) (h : Safe limit s) :
    Safe limit (acceptPrefix s count) := by
  rcases h with ⟨sequence, bounds⟩
  constructor
  · change s.consumed = (s.written ++ s.pending.take count) ++ s.pending.drop count
    rw [List.append_assoc, List.take_append_drop]
    exact sequence
  · exact bounds

theorem accepted_count_is_exact (s : Transfer α) (count : Nat)
    (legal : count ≤ s.pending.length) :
    (acceptPrefix s count).written.length = s.written.length + count := by
  simp [acceptPrefix, Nat.min_eq_left legal]

theorem positive_receipt_decreases_pending (s : Transfer α) (count : Nat)
    (positive : 0 < count) (legal : count ≤ s.pending.length) :
    (acceptPrefix s count).pending.length < s.pending.length := by
  simp [acceptPrefix]
  omega

theorem completed_transfer (s : Transfer α) (limit : Nat) (h : Safe limit s)
    (target : s.written.length = limit) :
    s.pending = [] ∧ s.consumed = s.written := by
  rcases h with ⟨sequence, bound⟩
  rw [sequence, List.length_append, target] at bound
  have empty : s.pending = [] := List.length_eq_zero_iff.mp (by omega)
  exact ⟨empty, by simpa [empty] using sequence⟩

theorem short_write_mutant_mismatches (s : Transfer α) (count : Nat) (short : count < s.pending.length) :
    (acceptPrefix s count).written.length ≠ s.written.length + s.pending.length := by
  have legal : count ≤ s.pending.length := Nat.le_of_lt short
  rw [accepted_count_is_exact s count legal]
  omega

end CF008

#print axioms CF007.fee_bounds
#print axioms CF007.reserve_valid
#print axioms CF007.denial_restores
#print axioms CF007.approval_settles
#print axioms CF007.approval_preserves_total
#print axioms CF007.mutant_preserves_total_but_violates_frame
#print axioms CF008.read_preserves
#print axioms CF008.write_preserves
#print axioms CF008.accepted_count_is_exact
#print axioms CF008.positive_receipt_decreases_pending
#print axioms CF008.completed_transfer
#print axioms CF008.short_write_mutant_mismatches
