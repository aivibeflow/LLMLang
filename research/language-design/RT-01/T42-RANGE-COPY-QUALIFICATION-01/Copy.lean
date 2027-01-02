import Lean

/-- Mathematical memory at one admitted byte address. -/
abbrev Memory := Nat → Fin 256

/-- Ordered architecturally visible access in the range-copy model. -/
inductive Access
  | read : Nat → Access
  | write : Nat → Access
deriving DecidableEq

/-- Change the one specified byte and preserve every other address. -/
def store (memory : Memory) (address : Nat) (value : Fin 256) : Memory :=
  fun index => if index = address then value else memory index

/-- Complete the first n iterations with a memory and ordered access result. -/
def run (src dst : Nat) (initial : Memory) : Nat → Memory × List Access
  | 0 => (initial, [])
  | n + 1 =>
    let previous := run src dst initial n
    (store previous.1 (dst + n) (previous.1 (src + n)),
     previous.2 ++ [Access.read (src + n), Access.write (dst + n)])

/-- Locations outside the destination prefix keep their initial value. -/
theorem outside (src dst : Nat) (initial : Memory) (n index : Nat)
    (far : index < dst ∨ dst + n ≤ index) :
    (run src dst initial n).1 index = initial index := by
  induction n with
  | zero => rfl
  | succ n ih =>
    have prior : index < dst ∨ dst + n ≤ index := by omega
    have different : index ≠ dst + n := by omega
    change store (run src dst initial n).1 (dst + n) ((run src dst initial n).1 (src + n)) index = _
    rw [store, ite_eq_right different, ih prior]

/-- Under disjointness each copied byte comes from the entry-state source. -/
theorem copied (src dst : Nat) (initial : Memory) (n index : Nat)
    (disjoint : src + n ≤ dst ∨ dst + n ≤ src) (inside : index < n) :
    (run src dst initial n).1 (dst + index) = initial (src + index) := by
  induction n with
  | zero => omega
  | succ n ih =>
    change store (run src dst initial n).1 (dst + n) ((run src dst initial n).1 (src + n)) (dst + index) = _
    by_cases last : index = n
    · subst index
      have outsideSrc : src + n < dst ∨ dst + n ≤ src + n := by omega
      rw [store, ite_eq_left rfl, outside src dst initial n (src + n) outsideSrc]
    · have prior : index < n := by omega
      have separated : src + n ≤ dst ∨ dst + n ≤ src := by omega
      have different : dst + index ≠ dst + n := by omega
      rw [store, ite_eq_right different, ih separated prior]

/-- The allowed addresses are relative to the two admitted ranges. -/
def legal (src dst n : Nat) : Access → Prop
  | .read address => src ≤ address ∧ address < src + n
  | .write address => dst ≤ address ∧ address < dst + n

/-- Every recorded operation, including temporary writes, stays in bounds. -/
theorem access_frame (src dst : Nat) (initial : Memory) (n : Nat) (event : Access)
    (present : event ∈ (run src dst initial n).2) : legal src dst n event := by
  induction n with
  | zero => simp [run] at present
  | succ n ih =>
    change event ∈ (run src dst initial n).2 ++ [Access.read (src + n), Access.write (dst + n)] at present
    rcases List.mem_append.mp present with prior | latest
    · have bound := ih prior
      cases event <;> simp [legal] at bound ⊢ <;> omega
    · simp at latest
      rcases latest with equal | equal <;> subst event <;> simp [legal] <;> omega

/-- The natural measure n entails two events per iteration and no empty accesses. -/
theorem access_count (src dst : Nat) (initial : Memory) (n : Nat) :
    (run src dst initial n).2.length = 2 * n := by
  induction n with
  | zero => rfl
  | succ n ih =>
    change ((run src dst initial n).2 ++ [Access.read (src + n), Access.write (dst + n)]).length = _
    simp [ih]
    omega

/-- Valid end-address premises are sufficient for representable accesses. -/
theorem within_u64 (src dst n : Nat) (event : Access) (inRange : legal src dst n event)
    (srcEnd : src + n ≤ 2^64) (dstEnd : dst + n ≤ 2^64) :
    match event with
    | .read a => a < 2^64
    | .write a => a < 2^64 := by
  cases event <;> simp [legal] at inRange <;> omega

/-- An explicit empty input witnesses nonvacuity with no valid dereference needed. -/
example : (run (2^64) (2^64) (fun _ => 0) 0).2 = [] := rfl

/-- A nonempty disjoint input can witness the required copied value. -/
example : (run 1 4 (fun index => if index = 1 then 7 else 0) 1).1 4 = 7 := by decide

/-- A shifted store on an equal-byte buffer keeps the value and breaks the access frame. -/
theorem shift_is_visible :
    (run 1 5 (fun _ => 0) 1).1 4 = 0 ∧
    Access.write 5 ∈ (run 1 5 (fun _ => 0) 1).2 ∧ ¬legal 1 4 1 (Access.write 5) := by
  simp [run, store, legal]

#print axioms outside
#print axioms copied
#print axioms access_frame
#print axioms access_count
#print axioms within_u64
#print axioms shift_is_visible

/-- Render one observed access without relying on memory identity. -/
def formatAccess : Access → Lean.Json
  | .read address => .arr #[.str "read", Lean.toJson address]
  | .write address => .arr #[.str "write", Lean.toJson address]

/-- Provide a distinct-byte case and an equal-byte adversarial case. -/
def fixtureMemory (pattern address : Nat) : Fin 256 :=
  if pattern = 0 then 0 else ⟨(address * 17 + 13) % 256, Nat.mod_lt _ (by decide)⟩

/-- Execute the theorem's model over the independent runner's bounded corpus. -/
def main : IO Unit := do
  for pattern in List.range 2 do
    for src in List.range 3 do
      for dst in List.range 3 do
        for count in List.range 5 do
          for shift in List.range 2 do
            let (memory, events) := run src (32 + dst + shift) (fixtureMemory pattern) count
            let addresses := (List.range 8) ++ (List.range 8).map (· + 32)
            let values := addresses.map fun address => Lean.toJson (memory address).val
            IO.println <| Lean.Json.compress <| .arr #[
              Lean.toJson pattern, Lean.toJson src, Lean.toJson dst, Lean.toJson count, Lean.toJson shift,
              .arr values.toArray, .arr (events.map formatAccess).toArray]
