import Std

set_option maxRecDepth 30000
set_option maxHeartbeats 8000000

-- A separate S-expression reader. Rust's ASCII split excludes vertical tab.
def lex (cs : List Char) : List String :=
  let flush := fun (word : List Char) (acc : List String) =>
    if word.isEmpty then acc else String.ofList word.reverse :: acc
  let (word, acc) := cs.foldl (fun (w, a) c =>
    if c == '(' || c == ')' then ([], String.singleton c :: flush w a)
    else if [9,10,12,13,32].contains c.toNat then ([], flush w a)
    else (c :: w, a)) ([], [])
  (flush word acc).reverse

inductive Form where
  | atom (name : String)
  | group (args : List Form)

-- Each token changes the stack once. The bottom frame contains commands.
def readForms (tokens : List String) : Option (List Form) := do
  let stack ← tokens.foldlM (fun stack tok => do
    let top :: rest := stack | none
    match tok with
    | "(" => pure ([] :: stack)
    | ")" =>
      let parent :: more := rest | none
      pure ((Form.group top.reverse :: parent) :: more)
    | _ => pure ((Form.atom tok :: top) :: rest)) ([[]] : List (List Form))
  let [forms] := stack | none
  pure forms.reverse

abbrev ExprValue := Nat → Bool

def interpret (names : List String) : Nat → Form → Option ExprValue
  | 0, _ => none
  | _ + 1, .atom name => do
    if name == "true" then return fun _ => true
    if name == "false" then return fun _ => false
    guard (names.contains name)
    return fun v => v.testBit (names.idxOf name)
  | fuel + 1, .group (.atom op :: args) => do
    let fs ← args.mapM (interpret names fuel)
    match op, fs with
    | "not", [f] => pure fun v => !(f v)
    | "=", [f,g] => pure fun v => f v == g v
    | "=>", [f,g] => pure fun v => !(f v) || g v
    | "and", _ :: _ :: _ => pure fun v => fs.all (· v)
    | "or", _ :: _ :: _ => pure fun v => fs.any (· v)
    | _, _ => none
  | _, _ => none

abbrev Table := List (List Bool)
abbrev State := List String × List ExprValue

def command (s : State) (form : Form) : Option State := do
  let (names, fs) := s
  match form with
  | .group [.atom "declare-const", .atom name, .atom "Bool"] =>
    guard (fs.isEmpty && names.length < 8 && !names.contains name)
    guard (name != "true" && name != "false" && name.toList.head?.any Char.isAlpha &&
      name.toList.all (fun c => c.isAlphanum || c == '_'))
    pure (names ++ [name], fs)
  | .group [.atom "assert", term] =>
    guard (fs.length < 256)
    pure (names, fs ++ [← interpret names 65 term])
  | _ => none

def decode (wire : List Char) : Option Table := do
  guard (wire.length ≤ 8192 && wire.all (fun c => c.toNat < 128))
  let forms ← readForms (lex wire)
  let (names, fs) ← forms.foldlM command ([], [])
  guard (!fs.isEmpty)
  pure ((List.range (2 ^ names.length)).map fun v => fs.map (· v))

-- Natural indices overapproximate bytes. The proof does not need an upper
-- bound on the selected index, only a successful lookup.
def witnesses : Table → List Nat → Bool
  | [], [] => true
  | row :: rows, i :: tail => row[i]? == some false && witnesses rows tail
  | _, _ => false

def check (wire : List Char) (key payload : List Nat) : Bool :=
  payload.take key.length == key &&
    (decode wire).any (fun rows => witnesses rows (payload.drop key.length))

theorem coverage {rows : Table} {xs : List Nat} (h : witnesses rows xs = true) :
    xs.length = rows.length ∧
    ∀ (j : Nat) (row : List Bool), rows[j]? = some row → ∃ i : Nat, xs[j]? = some i ∧ row[i]? = some false := by
  induction rows generalizing xs with
  | nil =>
    cases xs <;> simp_all [witnesses]
  | cons r rs ih =>
    cases xs with
    | nil => contradiction
    | cons i xs =>
      simp only [witnesses, Bool.and_eq_true, beq_iff_eq] at h
      obtain ⟨len, valid⟩ := ih h.2
      refine ⟨by simp [len], ?_⟩
      intro j row hj
      cases j with
      | zero =>
        simp at hj
        subst row
        exact ⟨i, rfl, h.1⟩
      | succ j => exact valid j row (by simpa using hj)

theorem sound {wire : List Char} {key payload : List Nat}
    (h : check wire key payload = true) :
    ∃ rows xs, decode wire = some rows ∧ payload = key ++ xs ∧
      xs.length = rows.length ∧
      ∀ (j : Nat) (row : List Bool), rows[j]? = some row →
        (∃ i : Nat, xs[j]? = some i ∧ row[i]? = some false) ∧ row.all id = false := by
  unfold check at h
  cases he : decode wire with
  | none => simp [he] at h
  | some rows =>
    simp [he] at h
    obtain ⟨len, valid⟩ := coverage h.2
    refine ⟨rows, payload.drop key.length, rfl, ?_, len, ?_⟩
    · exact (List.take_append_drop key.length payload).symm.trans (by rw [h.1])
    intro j row hj
    obtain ⟨i, hi, bad⟩ := valid j row hj
    refine ⟨⟨i, hi, bad⟩, ?_⟩
    have mem : false ∈ row := List.mem_of_getElem? bad
    cases ht : row.all id with
    | false => rfl
    | true => exact Bool.noConfusion (List.all_eq_true.mp ht false mem)

theorem single (n : Nat) (xs : List Nat) :
    witnesses (List.replicate n [false]) xs = true ↔ xs = List.replicate n 0 := by
  induction n generalizing xs with
  | zero => cases xs <;> simp [witnesses]
  | succ n ih =>
    cases xs with
    | nil => simp [List.replicate_succ, witnesses]
    | cons i xs =>
      cases i <;> simp [List.replicate_succ, witnesses, ih]

theorem unique {wire : List Char} {n : Nat}
    (he : decode wire = some (List.replicate n [false])) (key payload : List Nat) :
    check wire key payload = true ↔ payload = key ++ List.replicate n 0 := by
  simp [check, he, single]
  constructor
  · intro h
    exact (List.take_append_drop key.length payload).symm.trans (by rw [h.1, h.2])
  · rintro rfl
    simp

#print axioms sound
#print axioms unique

-- One satisfying assignment rules out *every* proof, even after rekeying.
theorem countermodel {wire : List Char} {rows : Table} {row : List Bool}
    (he : decode wire = some rows) (v : Nat) (hv : rows[v]? = some row)
    (sat : row.all id = true) (key payload : List Nat) :
    check wire key payload = false := by
  cases h : check wire key payload with
  | false => rfl
  | true =>
    obtain ⟨rs, _, hr, _, _, denied⟩ := sound h
    rw [he] at hr
    cases hr
    exact Bool.noConfusion (sat.symm.trans (denied v row hv).2)

theorem malformed {wire : List Char} (he : decode wire = none) (k p : List Nat) :
    check wire k p = false := by simp [check, he]

#print axioms countermodel
#print axioms malformed

theorem outside (wire : List Char)
    (h : 8192 < wire.length ∨ ∃ c ∈ wire, 128 ≤ c.toNat) : decode wire = none := by
  have bad : (decide (wire.length ≤ 8192) && wire.all (fun c => c.toNat < 128)) = false := by
    cases h with
    | inl h => simp [Nat.not_le.mpr h]
    | inr h =>
      obtain ⟨c, mem, high⟩ := h
      have rejected : wire.all (fun c => c.toNat < 128) = false := by
        cases h' : wire.all (fun c => c.toNat < 128) with
        | false => rfl
        | true =>
          have low := List.all_eq_true.mp h' c mem
          simp [Nat.not_lt.mpr high] at low
      simp [rejected]
  unfold decode
  rw [bad]
  rfl

#print axioms outside
