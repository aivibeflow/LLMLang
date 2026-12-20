import Std

namespace ListReversal

structure Cell where
  payload : Int
  prev : Option Nat
  next : Option Nat
  deriving DecidableEq, Repr

structure Row where
  id : Nat
  prev : Option Nat
  next : Option Nat
  deriving DecidableEq, Repr

def Row.swap (r : Row) : Row := ⟨r.id, r.next, r.prev⟩

def rows (before after : Option Nat) : List Nat → List Row
  | [] => []
  | a :: rest => ⟨a, before, rest.head?.or after⟩ :: rows (some a) after rest

theorem rows_append (left right : Option Nat) (xs ys : List Nat) :
    rows left right (xs ++ ys) =
      rows left (ys.head?.or right) xs ++ rows (xs.getLast?.or left) right ys := by
  induction xs generalizing left with
  | nil => simp [rows]
  | cons a more ih =>
      simp only [List.cons_append, rows, List.head?_append, Option.or_assoc, List.cons.injEq, true_and]
      rw [ih]
      cases more with
      | nil => rfl
      | cons b rest => simp [List.getLast?_cons]

theorem rows_reversed (left right : Option Nat) (ids : List Nat) :
    rows right left ids.reverse = ((rows left right ids).map Row.swap).reverse := by
  induction ids generalizing left right with
  | nil => rfl
  | cons a more ih =>
      rw [List.reverse_cons, rows_append]
      simp only [List.head?_cons, Option.some_or, List.getLast?_reverse, rows, List.map_cons,
                 List.reverse_cons]
      rw [ih]
      rfl

abbrev Memory := Nat → Cell

def edit (mem : Memory) (id : Nat) : Memory :=
  fun query => if query = id then ⟨(mem id).payload, (mem id).next, (mem id).prev⟩ else mem query

def applyOrder : List Nat → Memory → Memory
  | [], mem => mem
  | id :: rest, mem => applyOrder rest (edit mem id)

theorem unaffected (ids : List Nat) (mem : Memory) (id : Nat) (outside : id ∉ ids) :
    applyOrder ids mem id = mem id := by
  induction ids generalizing mem with
  | nil => rfl
  | cons first rest ih =>
      simp only [List.mem_cons, not_or] at outside
      rw [applyOrder, ih _ outside.2]
      simp [edit, outside.1]

theorem payload_kept (ids : List Nat) (mem : Memory) (id : Nat) :
    (applyOrder ids mem id).payload = (mem id).payload := by
  induction ids generalizing mem with
  | nil => rfl
  | cons a rest ih =>
      rw [applyOrder, ih]
      by_cases same : id = a
      · subst id
        simp [edit]
      · simp [edit, same]

theorem swapped_once (ids : List Nat) (mem : Memory) (id : Nat) (unique : ids.Nodup) (inside : id ∈ ids) :
    applyOrder ids mem id = ⟨(mem id).payload, (mem id).next, (mem id).prev⟩ := by
  induction ids generalizing mem with
  | nil => simp at inside
  | cons first rest ih =>
      have ⟨new, tail⟩ := List.nodup_cons.mp unique
      rcases List.mem_cons.mp inside with rfl | later
      · rw [applyOrder, unaffected _ _ _ new]
        simp [edit]
      · have distinct : id ≠ first := by
          intro same
          subst id
          exact new later
        rw [applyOrder, ih _ tail later]
        simp [edit, distinct]

def describes (mem : Memory) (left right : Option Nat) (ids : List Nat) : Prop :=
  ∀ row ∈ rows left right ids, (mem row.id).prev = row.prev ∧ (mem row.id).next = row.next

theorem recorded_id (left right : Option Nat) (ids : List Nat) (row : Row)
    (recorded : row ∈ rows left right ids) : row.id ∈ ids := by
  induction ids generalizing left with
  | nil => simp [rows] at recorded
  | cons a rest ih =>
      simp only [rows, List.mem_cons] at recorded ⊢
      rcases recorded with rfl | later
      · exact Or.inl rfl
      · exact Or.inr (ih _ later)

theorem reverse_links (mem : Memory) (ids : List Nat) (unique : ids.Nodup)
    (entry : describes mem none none ids) :
    describes (applyOrder ids mem) none none ids.reverse := by
  intro target member
  rw [rows_reversed] at member
  obtain ⟨original, present, rfl⟩ := List.mem_map.mp (List.mem_reverse.mp member)
  have observed := entry original present
  have inside := recorded_id none none ids original present
  rw [Row.swap, swapped_once ids mem original.id unique inside]
  exact ⟨observed.2, observed.1⟩

def follows (mem : Memory) (cursor : Option Nat) : List Nat → Prop
  | [] => cursor = none
  | id :: rest => cursor = some id ∧ follows (edit mem id) (mem id).next rest

theorem saved_next_follows (mem : Memory) (prior : Option Nat) (ids : List Nat)
    (unique : ids.Nodup) (entry : describes mem prior none ids) : follows mem ids.head? ids := by
  induction ids generalizing mem prior with
  | nil => rfl
  | cons id rest ih =>
      have ⟨notSeen, remaining⟩ := List.nodup_cons.mp unique
      have next : (mem id).next = rest.head? := by
        simpa [Option.or_none] using (entry ⟨id, prior, rest.head?.or none⟩ (by simp [rows])).2
      refine ⟨rfl, ?_⟩
      rw [next]
      apply ih _ _ remaining
      intro row contained
      have nonalias : row.id ≠ id := by
        intro same
        exact notSeen (same ▸ recorded_id (some id) none rest row contained)
      simpa [edit, nonalias] using entry row (by simp [rows, contained])

theorem endpoints (ids : List Nat) :
    (ids.reverse.head?, ids.reverse.getLast?) = (ids.getLast?, ids.head?) := by
  simp only [List.head?_reverse, List.getLast?_reverse]

theorem offsets {id capacity base : Nat} (valid : 0 < id ∧ id ≤ capacity)
    (span : base + (16 * (capacity - 1) + 15) < 2 ^ 64) :
    2 * (id - 1) + 1 < 2 ^ 63 ∧
    base + 8 * (2 * (id - 1) + 1) < 2 ^ 64 := by
  omega

theorem empty_orders (mem : Memory) : applyOrder [] mem = mem ∧ follows mem none [] := by
  exact ⟨rfl, rfl⟩

def twoNode (id : Nat) : Cell :=
  if id = 8 then ⟨2, none, some 2⟩ else ⟨2, some 8, none⟩

def forwardOnly (mem : Memory) : Memory :=
  fun id => ⟨(mem id).payload, (mem id).prev, (mem id).prev⟩

theorem two_node_fault :
    describes twoNode none none [8, 2] ∧
    describes (applyOrder [8, 2] twoNode) none none [2, 8] ∧
    ¬describes (forwardOnly twoNode) none none [2, 8] := by
  have entry : describes twoNode none none [8, 2] := by
    intro row member
    simp [rows] at member
    rcases member with rfl | rfl <;> decide
  refine ⟨entry, reverse_links _ _ (by decide) entry, ?_⟩
  intro invalid
  have impossible := (invalid ⟨8, some 2, none⟩ (by simp [rows])).1
  simp [forwardOnly, twoNode] at impossible

#print axioms rows_reversed
#print axioms unaffected
#print axioms payload_kept
#print axioms swapped_once
#print axioms reverse_links
#print axioms saved_next_follows
#print axioms endpoints
#print axioms offsets
#print axioms empty_orders
#print axioms two_node_fault

end ListReversal
