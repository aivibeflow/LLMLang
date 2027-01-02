import Lean

namespace LLMLang.DafnyP01.Snapshot

abbrev Byte := Fin 256
abbrev Memory := Nat → Byte

/-- Read observations of U8 storage rather than any pointer representation. -/
def write (memory : Memory) (address : Nat) (value : Byte) : Memory :=
  fun read => if read = address then value else memory read

/-- A loop prefix reads one immutable buffer and writes a disjoint second buffer. -/
def copyPrefix (source target : Memory) (src dst : Nat) : Nat → Memory
  | 0 => target
  | i + 1 => write (copyPrefix source target src dst i) (dst + i) (source (src + i))

theorem copiedPrefix (source target : Memory) (src dst n address : Nat) :
    copyPrefix source target src dst n address =
      if dst ≤ address ∧ address < dst + n then source (src + (address - dst)) else target address := by
  induction n with
  | zero =>
    have outside : ¬ (dst ≤ address ∧ address < dst + 0) := by omega
    rw [copyPrefix, ite_eq_right outside]
  | succ i ih =>
    rw [copyPrefix, write, ih]
    by_cases latest : address = dst + i
    · subst address
      have inside : dst ≤ dst + i ∧ dst + i < dst + (i + 1) := by omega
      rw [ite_eq_left rfl, ite_eq_left inside, Nat.add_sub_cancel_left]
    · rw [ite_eq_right latest]
      have same : (dst ≤ address ∧ address < dst + i) ↔
          (dst ≤ address ∧ address < dst + (i + 1)) := by omega
      simp only [same]

structure Result where
  data : Memory
  saved : Memory
  status : Int

/-- The first phase reads the entry data. The second reads the staged bytes. -/
def execute (shifted : Bool) (data scratch : Memory) (src dst n : Nat) : Result :=
  let saved := copyPrefix data scratch src 0 n
  let target := dst + if shifted then 1 else 0
  ⟨copyPrefix saved data 0 target n, saved, 0⟩

theorem stagedFrame (shifted : Bool) (data scratch : Memory) (src dst n address : Nat) :
    (execute shifted data scratch src dst n).saved address =
      if address < n then data (src + address) else scratch address := by
  change copyPrefix data scratch src 0 n address = _
  rw [copiedPrefix]
  simp

theorem dataEffect (shifted : Bool) (data scratch : Memory) (src dst n address : Nat) :
    let target := dst + if shifted then 1 else 0
    (execute shifted data scratch src dst n).data address =
      if target ≤ address ∧ address < target + n then data (src + (address - target)) else data address := by
  dsimp only
  let target := dst + if shifted then 1 else 0
  change copyPrefix (copyPrefix data scratch src 0 n) data 0 target n address =
    (if target ≤ address ∧ address < target + n then data (src + (address - target)) else data address)
  rw [copiedPrefix]
  by_cases inside : target ≤ address ∧ address < target + n
  · simp only [ite_eq_left inside, Nat.zero_add]
    rw [copiedPrefix]
    have valid : address - target < n := by omega
    simp [valid]
  · simp only [ite_eq_right inside]

theorem referenceCopy (data scratch : Memory) (src dst n : Nat) :
    let result := execute false data scratch src dst n
    (∀ i, i < n → result.data (dst + i) = data (src + i)) ∧
    (∀ address, (address < dst ∨ dst + n ≤ address) → result.data address = data address) ∧
    (∀ address, n ≤ address → result.saved address = scratch address) ∧ result.status = 0 := by
  refine ⟨?_, ?_, ?_, rfl⟩
  · intro i within
    rw [dataEffect]
    have active : dst ≤ dst + i ∧ dst + i < dst + n := by omega
    simp [active]
  · intro address outside
    rw [dataEffect]
    have inactive : ¬ (dst ≤ address ∧ address < dst + n) := by omega
    simp [inactive]
  · intro address outside
    rw [stagedFrame]
    simp [Nat.not_lt_of_ge outside]

/-- Both phases terminate and all computed nonnegative signed offsets fit I64. -/
theorem indexBounds (src dst n i shift : Nat) (step : i < n)
    (readEnd : (src : Int) + n ≤ 2^63) (writeEnd : (dst : Int) + shift + n ≤ 2^63)
    (countFits : (n : Int) < 2^63) :
    n - (i + 1) < n - i ∧
    (src : Int) + i < 2^63 ∧ (dst : Int) + i < 2^63 ∧
    (dst : Int) + i + shift < 2^63 ∧ (i : Int) + 1 < 2^63 := by
  omega

theorem shiftedWitness :
    let data : Memory := fun address => if address = 0 then 8 else if address = 1 then 1 else 0
    let result := execute true data (fun _ => 0) 0 1 1
    result.data 1 = 1 ∧ result.data 1 ≠ data 0 ∧ result.data 2 = 8 ∧ result.data 2 ≠ data 2 := by
  decide

#print axioms copiedPrefix
#print axioms stagedFrame
#print axioms dataEffect
#print axioms referenceCopy
#print axioms indexBounds
#print axioms shiftedWitness

end LLMLang.DafnyP01.Snapshot
