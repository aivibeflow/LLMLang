import Guards

open LRATTrace LRATTraceWire LRATDimacs
namespace Bridge

deriving instance DecidableEq for Action

structure Packet where
  vars : Nat
  rows : List Clause
  steps : List Action

def wordsOf {α : Type} [ToString α] (xs : List α) : String :=
  String.join (xs.map fun x => toString x ++ " ") ++ "0\n"

def formulaText (vars : Nat) (rows : List Clause) : String :=
  s!"p cnf {vars} {rows.length}\n" ++ String.join (rows.map fun c => wordsOf (canonicalLiterals c))

def proofText : Nat → List Action → String
  | _, [] => ""
  | top, .erase ids :: rest => s!"{top} d " ++ wordsOf ids ++ proofText top rest
  | _, .add id c hs :: rest =>
    s!"{id} " ++ String.join ((canonicalLiterals c).map fun x => toString x ++ " ") ++
    "0 " ++ wordsOf hs ++ proofText id rest

def ident (s : String) : Option Nat := do
  guard (s.length ≤ 2)
  let n ← natural s
  guard (0 < n ∧ n ≤ 96)
  return n

def ids (xs : List String) : Option (List Nat) := do
  let "0" :: before := xs.reverse | none
  before.reverse.mapM ident

def step (bound : Nat) (s : String) : Option Action := do
  let key :: rest := tokens ' ' s.toList [] | none
  let id ← ident key
  match rest with
  | "d" :: keys => return .erase (← ids keys)
  | _ =>
    let lits := rest.takeWhile (· != "0")
    let "0" :: hints := rest.drop lits.length | none
    let c ← encode bound (← lits.mapM literal)
    return .add id c (← ids hints)

/-- Outer checks precede string conversion and bound work on malformed bytes. -/
def parse (q p : ByteArray) : Option Packet := do
  guard (q.size ≤ 1024 ∧ 0 < p.size ∧ p.size ≤ 4096)
  let f ← decode (← String.fromUTF8? q)
  let proof ← String.fromUTF8? p
  let "" :: lines := (tokens '\n' proof.toList []).reverse | none
  guard (lines.length ≤ 64)
  return ⟨f.bound, f.clauses.map ParsedClause.code, ← lines.reverse.mapM (step f.bound)⟩

def exact (q p : ByteArray) (x : Packet) : Prop :=
  q.size ≤ 1024 ∧ 0 < p.size ∧ p.size ≤ 4096 ∧ 0 < x.vars ∧ x.vars ≤ 3 ∧
  x.rows.length ≤ 32 ∧ x.steps.length ≤ 64 ∧
  q = (formulaText x.vars x.rows).toUTF8 ∧ p = (proofText x.rows.length x.steps).toUTF8

instance (q p : ByteArray) (x : Packet) : Decidable (exact q p x) := by
  unfold exact
  infer_instance

def read (q p : ByteArray) : Option Packet :=
  match parse q p with
  | none => none
  | some x => if exact q p x then some x else none

def closed (x : Packet) : Bool :=
  checkTrace x.steps (initialState x.rows) x.rows.length

def accept (q p : ByteArray) : Bool := (read q p).any closed

def models (rows : List Clause) (v : Valuation) : Prop :=
  ∀ c ∈ rows, satisfied (canonicalLiterals c) v = true

theorem ending (steps : List Action) (live : Live) (top : Nat)
    (h : checkTrace steps live top = true) :
    ∃ front id hs, steps = front ++ [.add id 0 hs] ∧ hs ≠ [] := by
  induction steps generalizing live top with
  | nil => simp [checkTrace] at h
  | cons first rest ih =>
    suffices (∃ id hs, first = .add id 0 hs ∧ rest = [] ∧ hs ≠ []) ∨
        (∃ l t, checkTrace rest l t = true) by
      rcases this with ⟨id, hs, rfl, rfl, hn⟩ | ⟨l, t, ok⟩
      · exact ⟨[], id, hs, rfl, hn⟩
      · obtain ⟨xs, id, hs, rfl, hn⟩ := ih l t ok
        exact ⟨first :: xs, id, hs, rfl, hn⟩
    cases first with
    | erase keys =>
      simp only [checkTrace] at h
      split at h
      · exact .inr ⟨_, _, h⟩
      · contradiction
    | add id c hints =>
      simp only [checkTrace] at h
      split at h
      next valid =>
        cases found : resolve live hints with
        | none => simp [found] at h
        | some active =>
          simp only [found] at h
          split at h
          next =>
            split at h
            next empty =>
              have eq : c = 0 := Fin.ext empty
              subst c
              exact .inl ⟨id, hints, rfl, by simpa using h, valid.2⟩
            next => exact .inr ⟨_, _, h⟩
          next => contradiction
      next => contradiction

theorem read_exact (q p : ByteArray) (x : Packet) (h : read q p = some x) :
    parse q p = some x ∧ exact q p x := by
  unfold read at h
  split at h
  · contradiction
  next y hy =>
    split at h
    next ok =>
      cases h
      exact ⟨hy, ok⟩
    next => contradiction

theorem excludes (x : Packet) (h : closed x = true) (v : Valuation) : ¬ models x.rows v := by
  intro model
  apply sound x.steps (initialState x.rows) x.rows.length v h
  intro entry mem
  obtain ⟨pair, hp, rfl⟩ := List.mem_map.mp mem
  rw [← canonical_meaning pair.1 v]
  exact model pair.1 (List.fst_mem_of_mem_zipIdx hp)

theorem correspondence (q p : ByteArray) (h : accept q p = true) :
    ∃ x, parse q p = some x ∧ exact q p x ∧ closed x = true ∧
      (∃ front id hs, x.steps = front ++ [.add id 0 hs] ∧ hs ≠ []) ∧
      (∀ v, ¬ models x.rows v) := by
  unfold accept at h
  cases hr : read q p with
  | none => simp [hr] at h
  | some x =>
    have ok : closed x = true := by simpa [hr] using h
    have hx := read_exact q p x hr
    exact ⟨x, hx.1, hx.2, ok, ending _ _ _ ok, excludes x ok⟩

#print axioms correspondence

def pad (xs : List Nat) : List Nat :=
  xs ++ List.replicate (3-xs.length) 0

def pack (x : Packet) : Option (List Nat) := do
  guard (x.rows.length ≤ 3)
  let .add last c hs :: prev := x.steps.reverse | none
  guard (hs.length ≤ 3)
  let (d, prev) := match prev with
    | .erase [d] :: more => (d, more)
    | _ => (0,prev)
  let added ← match prev with
    | [] => some [0,0,0,0,0]
    | [.add key word hints] =>
      if hints.length ≤ 3 then some (key :: word.val :: pad hints) else none
    | _ => none
  return [x.rows.length] ++ pad (x.rows.map Fin.val) ++ added ++ [d,last,c.val] ++ pad hs

def unpack : List Nat → Option (List Clause × List Action)
  | [n,a,b,c,i,t,u,v,w,d,j,e,h,k,l] =>
    let word := fun z => Fin.ofNat 27 z
    let rows := ([a,b,c].take n).map word
    let hints := fun (xs : List Nat) => xs.takeWhile (· != 0)
    let adds : List Action := if i = 0 then [] else [.add i (word t) (hints [u,v,w])]
    let deletes : List Action := if d = 0 then [] else [.erase [d]]
    some (rows, adds ++ deletes ++ [.add j (word e) (hints [h,k,l])])
  | _ => none

def frame (x : Packet) : Option (List Nat) :=
  match pack x with
  | none => none
  | some ws => if unpack ws = some (x.rows, x.steps) then some ws else none

theorem frame_exact (x : Packet) (ws : List Nat) (h : frame x = some ws) :
    pack x = some ws ∧ unpack ws = some (x.rows, x.steps) := by
  unfold frame at h
  split at h
  · contradiction
  next y hy =>
    split at h
    next good =>
      cases h
      exact ⟨hy, good⟩
    next => contradiction

/-- Exact bounded VC fragment. A model is a counterexample to the signed obligation. -/
structure Context where
  revision : Nat
  scope : Nat
  vars : Nat
  premise : Int
  goal : Int
  positive : Bool
  deriving DecidableEq

def Context.rows (c : Context) : List (List Int) :=
  [[c.premise], [if c.positive then -c.goal else c.goal]]

def Context.query (c : Context) : ByteArray :=
  (s!"p cnf {c.vars} 2\n" ++ String.join (c.rows.map wordsOf)).toUTF8

def linked (c : Context) (q : ByteArray) : Option Formula := do
  guard (q.size ≤ 1024)
  let f ← decode (← String.fromUTF8? q)
  guard (f.bound = c.vars ∧ f.clauses.map ParsedClause.literals = c.rows)
  return f

def checks (c : Context) (v : Valuation) : Bool :=
  c.rows.all fun row => satisfied row v

def gate (c supplied : Context) (q p : ByteArray) (m : Int) : Bool :=
  if c = supplied ∧ q = c.query ∧ (linked c q).isSome = true then
    if m = -1 then accept q p
    else p.isEmpty && 0 ≤ m && m.toNat < 2^c.vars && checks c (Fin.ofNat 8 m.toNat)
  else false

theorem gate_binds (c s : Context) (q p : ByteArray) (m : Int) (h : gate c s q p m = true) :
    c = s ∧ q = c.query ∧ (linked c q).isSome = true := by
  unfold gate at h
  split at h
  · assumption
  · contradiction

theorem model_exact (c s : Context) (q p : ByteArray) (m : Int)
    (h : gate c s q p m = true) (hm : m ≠ -1) :
    p.isEmpty = true ∧ 0 ≤ m ∧ m.toNat < 2^c.vars ∧
      ∀ row ∈ c.rows, satisfied row (Fin.ofNat 8 m.toNat) = true := by
  unfold gate at h
  split at h
  · simpa [hm, checks, and_assoc] using h
  · contradiction

theorem parse_rows (q p : ByteArray) (x : Packet) (h : parse q p = some x) :
    ∃ text f, String.fromUTF8? q = some text ∧ decode text = some f ∧
      x.rows = f.clauses.map ParsedClause.code := by
  unfold parse at h
  simp only [Option.bind_eq_bind, Option.bind_eq_some_iff] at h
  obtain ⟨_, _, text, ht, f, hf, proof, _, rest⟩ := h
  refine ⟨text,f,ht,hf,?_⟩
  split at rest
  · simp only [Option.bind_eq_some_iff] at rest
    obtain ⟨_, _, steps, _, hx⟩ := rest
    cases hx
    rfl
  · contradiction

theorem proof_exact (c s : Context) (q p : ByteArray) (h : gate c s q p (-1) = true) :
    ∀ v, checks c v = false := by
  have key := gate_binds c s q p (-1) h
  have accepted : accept q p = true := by
    unfold gate at h
    rw [ite_eq_left key, ite_eq_left rfl] at h
    exact h
  obtain ⟨x, hx, _, _, _, noModel⟩ := correspondence q p accepted
  obtain ⟨text, f, ht, hf, hr⟩ := parse_rows q p x hx
  have linkedOK := key.2.2
  have rows : f.clauses.map ParsedClause.literals = c.rows := by
    unfold linked at linkedOK
    simp [ht, hf, guard, Option.bind_eq_bind] at linkedOK
    split at linkedOK
    · split at linkedOK
      next valid => exact valid.2
      next => contradiction
    · contradiction
  intro v
  cases truth : checks c v with
  | false => rfl
  | true =>
    exfalso
    apply noModel v
    intro code mem
    rw [hr] at mem
    obtain ⟨row, hrow, rfl⟩ := List.mem_map.mp mem
    rw [row.canonical]
    apply List.all_eq_true.mp truth
    rw [← rows]
    exact List.mem_map_of_mem hrow

#print axioms frame_exact
#print axioms gate_binds
#print axioms proof_exact
#print axioms model_exact
end Bridge

namespace Bridge

/-- No propagation shortcut permits an absent hint later in the list. -/
theorem all_live (l : Live) (hs : List Nat) (cs : List Clause)
    (found : resolve l hs = some cs) :
    ∀ k ∈ hs, (lookup l k).isSome = true := by
  induction hs generalizing cs with
  | nil => simp
  | cons key rest ih =>
    simp only [resolve, Option.bind_eq_bind, Option.bind_eq_some_iff] at found
    obtain ⟨_, hit, tail, more, _⟩ := found
    intro k mem
    rcases List.mem_cons.mp mem with rfl | h
    · simp [hit]
    · exact ih tail more k h

def references : List Action → Live → Nat → Prop
  | [], _, _ => True
  | .erase ds :: rest, l, t =>
    ds ≠ [] ∧ ds.eraseDups.length = ds.length ∧
    (∀ k ∈ ds, (lookup l k).isSome = true) ∧
    references rest (l.filter fun pair => !ds.contains pair.1) t
  | .add i c hs :: rest, l, t =>
    i = t + 1 ∧ hs ≠ [] ∧ (∀ k ∈ hs, (lookup l k).isSome = true) ∧
    references rest ((i,c) :: l) i

theorem live_history (steps : List Action) (live : Live) (top : Nat)
    (h : checkTrace steps live top = true) : references steps live top := by
  induction steps generalizing live top with
  | nil => trivial
  | cons hd rest ih =>
    cases hd with
    | erase ds =>
      simp only [checkTrace] at h
      split at h
      next ok =>
        simp at ok
        exact ⟨ok.1.1, ok.1.2, ok.2, ih _ _ h⟩
      next => contradiction
    | add i c hs =>
      simp only [checkTrace] at h
      split at h
      next valid =>
        cases found : resolve live hs with
        | none => simp [found] at h
        | some active =>
          refine ⟨valid.1, valid.2, all_live live hs active found, ?_⟩
          simp only [found] at h
          split at h
          next =>
            split at h
            next =>
              have done : rest = [] := by simpa using h
              rw [done]
              trivial
            next => exact ih _ _ h
          next => contradiction
      next => contradiction

theorem decoder_history (q p : ByteArray) (x : Packet)
    (parsed : read q p = some x) (checked : accept q p = true) :
    references x.steps (initialState x.rows) x.rows.length := by
  apply live_history
  simpa [accept, parsed, closed] using checked

#print axioms decoder_history
end Bridge
