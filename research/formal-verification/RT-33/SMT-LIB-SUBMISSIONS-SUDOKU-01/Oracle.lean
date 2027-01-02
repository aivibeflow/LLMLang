import Lean

def common (cells columns rows board total : Int) : Prop :=
  cells ≥ 0 ∧ columns ≥ 0 ∧ rows ≥ 0 ∧ board ≥ 0 ∧ total ≥ 0 ∧
    columns = cells ∧ rows = cells ∧ total = board + cells ∧ total = 1

theorem rc02_witness : common 0 0 0 1 1 ∧ ¬ (2 ≤ (0 : Int)) := by
  unfold common
  decide

theorem rf03_witness : common 1 1 1 0 1 ∧ (1 : Int) ≥ 1 ∧ (1 : Int) ≥ 1 ∧ (1 : Int) ≥ 1 := by
  unfold common
  decide

theorem rc04_refuted (cells columns rows board total : Int)
    (assumptions : common cells columns rows board total) (guard : 3 ≤ board) : False := by
  rcases assumptions with ⟨cells_nonnegative, _, _, _, _, _, _, sum, one⟩
  omega

theorem swapped_rc02_refuted (cells columns rows board total : Int)
    (assumptions : common cells columns rows board total) (guard : ¬ (cells ≤ 2)) : False := by
  rcases assumptions with ⟨_, _, _, board_nonnegative, _, _, _, sum, one⟩
  omega

#print axioms rc02_witness
#print axioms rf03_witness
#print axioms rc04_refuted
#print axioms swapped_rc02_refuted
