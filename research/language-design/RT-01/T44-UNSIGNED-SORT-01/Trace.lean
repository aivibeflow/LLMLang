import Passes

namespace UnsignedSort

open LLMLang.DafnyP03.Passes

inductive Access where
  | read (address : Nat)
  | write (address : Nat)
  deriving DecidableEq, Repr

def Access.address : Access → Nat
  | .read address | .write address => address

def scanTrace (read : Nat → Int) (stop cursor best : Nat) : Nat × List Access :=
  if cursor < stop then
    let next := scanTrace read stop (cursor + 1) (if read cursor < read best then cursor else best)
    (next.1, .read cursor :: .read best :: next.2)
  else (best, [])
termination_by stop - cursor
decreasing_by omega

theorem scan_same (read : Nat → Int) (stop cursor best : Nat) :
    (scanTrace read stop cursor best).1 = scanBest read stop cursor best := by
  rw [scanTrace, scanBest]
  by_cases active : cursor < stop
  · simp only [ite_eq_left active]
    apply scan_same
  · simp only [ite_eq_right active]
termination_by stop - cursor
decreasing_by omega

theorem scan_frame (read : Nat → Int) (lo stop cursor best : Nat)
    (admitted : lo ≤ best ∧ best < cursor ∧ cursor ≤ stop) :
    let result := scanTrace read stop cursor best
    (lo ≤ result.1 ∧ result.1 < stop) ∧
      (∀ event ∈ result.2, lo ≤ event.address ∧ event.address < stop) := by
  rw [scanTrace]
  have ⟨start, preceding, bounded⟩ := admitted
  by_cases active : cursor < stop
  · rw [ite_eq_left active]
    let next := if read cursor < read best then cursor else best
    have within : lo ≤ next ∧ next < cursor + 1 ∧ cursor + 1 ≤ stop := by
      dsimp [next]
      split <;> omega
    have result := scan_frame read lo stop (cursor + 1) next within
    refine ⟨result.1, ?_⟩
    intro event observed
    simp only [List.mem_cons] at observed
    rcases observed with (rfl | rfl | prior)
    · exact ⟨by simp [Access.address]; omega, active⟩
    · exact ⟨start, by simp [Access.address]; omega⟩
    · exact result.2 event prior
  · rw [ite_eq_right active]
    simp only [List.not_mem_nil, false_implies, implies_true, and_true]
    exact ⟨start, by omega⟩
termination_by stop - cursor
decreasing_by omega

def passTrace (read : Nat → Int) (head stop : Nat) : List Access :=
  let checked := scanTrace read stop (head + 1) head
  checked.2 ++
    if checked.1 = head then []
    else [.read head, .read checked.1, .write head, .write checked.1]

theorem pass_frame (read : Nat → Int) (lo head stop : Nat)
    (lower : lo ≤ head) (active : head < stop) :
    ∀ event ∈ passTrace read head stop, lo ≤ event.address ∧ event.address < stop := by
  intro event observed
  have within := scan_frame read lo stop (head + 1) head ⟨lower, by omega, by omega⟩
  simp only [passTrace, List.mem_append] at observed
  rcases observed with scan | swap
  · exact within.2 event scan
  · split at swap
    · simp at swap
    · simp only [List.mem_cons, List.not_mem_nil, or_false] at swap
      rcases swap with rfl | rfl | rfl | rfl
      · exact ⟨lower, active⟩
      · exact within.1
      · exact ⟨lower, active⟩
      · exact within.1

def loopTrace (readAtPass : Nat → Nat → Int) (head stop : Nat) : List Access :=
  if head < stop then
    passTrace (readAtPass head) head stop ++ loopTrace readAtPass (head + 1) stop
  else []
termination_by stop - head
decreasing_by omega

theorem loop_frame (readAtPass : Nat → Nat → Int) (lo head stop : Nat) (lower : lo ≤ head) :
    ∀ event ∈ loopTrace readAtPass head stop, lo ≤ event.address ∧ event.address < stop := by
  intro event observed
  rw [loopTrace] at observed
  by_cases active : head < stop
  · rw [ite_eq_left active] at observed
    rcases List.mem_append.mp observed with current | later
    · exact pass_frame _ _ _ _ lower active event current
    · exact loop_frame readAtPass lo (head + 1) stop (by omega) event later
  · simp [active] at observed
termination_by stop - head
decreasing_by omega

theorem counters {lo hi head scan best length base : Nat}
    (ordered : lo ≤ head ∧ head < hi ∧ hi ≤ length)
    (candidate : head ≤ best ∧ best < hi) (inner : head < scan ∧ scan < hi)
    (extent : base + 8 * (length - 1) < 2 ^ 64) (u64 : length < 2 ^ 64) :
    head + 1 < 2 ^ 64 ∧ scan + 1 < 2 ^ 64 ∧ best < 2 ^ 63 ∧ scan < 2 ^ 63 ∧
      hi - (head + 1) < hi - head ∧ hi - (scan + 1) < hi - scan := by
  omega

theorem full_sort (before view after : List Int) :
    let result := execute false view.length before view after
    (sort false view.length view).Pairwise (· ≤ ·) ∧ (sort false view.length view).Perm view ∧
      result.1.take before.length = before ∧ result.1.drop (before.length + view.length) = after := by
  obtain ⟨counts, left, right, _⟩ := allBudgets view.length before view after
  exact ⟨completeOrder _ _ (Nat.le_refl _), counts, left, right⟩

theorem controls :
    execute true 2 [] [2, 1] [] = ([1, 1], 2) ∧
      ([1, 1] : List Int).Pairwise (· ≤ ·) ∧
      ([1, 1] : List Int).count 2 ≠ ([2, 1] : List Int).count 2 :=
  duplicateWitness

theorem sum_and_set_insufficient :
    let a : List Int := [0, 0, 1, 1, 1, 2, 2]
    let b : List Int := [0, 0, 0, 1, 2, 2, 2]
    a.length = b.length ∧ a.sum = b.sum ∧ a.eraseDups = b.eraseDups ∧ a.count 1 ≠ b.count 1 := by
  decide

theorem restored_guard_fails_frame :
    Access.write 0 ∈ [Access.read 0, .write 0, .write 0] ∧
      ¬(1 ≤ (Access.write 0).address) := by
  decide

#print axioms scan_same
#print axioms scan_frame
#print axioms pass_frame
#print axioms loop_frame
#print axioms counters
#print axioms full_sort
#print axioms controls
#print axioms sum_and_set_insufficient
#print axioms restored_guard_fails_frame

end UnsignedSort
