import Copy

namespace T42

structure Cursor where
  src : Nat
  dst : Nat

def step (cursor : Cursor) (state : Memory × List Access) : Memory × List Access :=
  (store state.1 cursor.dst (state.1 cursor.src),
    state.2 ++ [Access.read cursor.src, Access.write cursor.dst])

/-- Execute a single-step pointer walk, using an index only in the abstraction. -/
def loop (origin : Cursor) (initial : Memory) : Nat → Memory × List Access
  | 0 => (initial, [])
  | n + 1 => step ⟨origin.src + n, origin.dst + n⟩ (loop origin initial n)

theorem full_trace_correspondence (origin : Cursor) (initial : Memory) (n : Nat) :
    loop origin initial n = run origin.src origin.dst initial n := by
  induction n with
  | zero => rfl
  | succ n ih => simp [loop, run, step, ih]

theorem disjoint_copy (origin : Cursor) (initial : Memory) (n i : Nat)
    (separate : origin.src + n ≤ origin.dst ∨ origin.dst + n ≤ origin.src) (inside : i < n) :
    (loop origin initial n).1 (origin.dst + i) = initial (origin.src + i) := by
  rw [full_trace_correspondence]
  exact copied _ _ _ _ _ separate inside

theorem all_accesses_framed (origin : Cursor) (initial : Memory) (n : Nat) (event : Access)
    (occurred : event ∈ (loop origin initial n).2) :
    legal origin.src origin.dst n event := by
  rw [full_trace_correspondence] at occurred
  exact access_frame _ _ _ _ _ occurred

theorem no_wrap_advance (origin : Cursor) (n i : Nat) (processed : i + 1 < n)
    (srcEnd : origin.src + n ≤ 2 ^ 64) (dstEnd : origin.dst + n ≤ 2 ^ 64) :
    origin.src + (i + 1) < 2 ^ 64 ∧ origin.dst + (i + 1) < 2 ^ 64 := by
  omega

theorem decreases (remaining : Nat) (hasWork : 0 < remaining) :
    remaining - 1 < remaining := by omega

theorem shifted_breaks_frame :
    Access.write 5 ∈ (loop ⟨1, 5⟩ (fun _ => 0) 1).2 ∧ ¬ legal 1 4 1 (Access.write 5) := by
  simp [loop, step, legal]

#print axioms T42.full_trace_correspondence
#print axioms T42.disjoint_copy
#print axioms T42.all_accesses_framed
#print axioms T42.no_wrap_advance
#print axioms T42.decreases
#print axioms T42.shifted_breaks_frame

end T42
