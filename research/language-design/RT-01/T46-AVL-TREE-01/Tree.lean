import Std

namespace AVLStudy

inductive Tree where
  | empty
  | node (left : Tree) (key : Int) (right : Tree)
  deriving DecidableEq, Repr

def size : Tree → Nat
  | .empty => 0
  | .node l _ r => 1 + size l + size r

def height : Tree → Nat
  | .empty => 0
  | .node l _ r => 1 + max (height l) (height r)

def keys : Tree → List Int
  | .empty => []
  | .node l x r => keys l ++ [x] ++ keys r

def scan : Tree → List Int × Nat
  | .empty => ([], 0)
  | .node l x r =>
      let left := scan l
      let right := scan r
      (left.1 ++ [x] ++ right.1, 1 + left.2 + right.2)

theorem scan_exact (tree : Tree) : scan tree = (keys tree, size tree) := by
  induction tree with
  | empty => rfl
  | node l x r ihl ihr => simp [scan, keys, size, ihl, ihr]

theorem key_count (tree : Tree) : (keys tree).length = size tree := by
  induction tree with
  | empty => rfl
  | node l x r ihl ihr =>
      simp only [keys, size, List.length_append, List.length_cons, List.length_nil, ihl, ihr]
      omega

theorem child_ranks (l r : Tree) (x : Int) :
    size l < size (.node l x r) ∧ size r < size (.node l x r) := by
  simp only [size]
  omega

def leftRotate : Tree → Tree
  | .node a x (.node b y c) => .node (.node a x b) y c
  | tree => tree

def rightRotate : Tree → Tree
  | .node (.node a x b) y c => .node a x (.node b y c)
  | tree => tree

theorem left_keys (tree : Tree) : keys (leftRotate tree) = keys tree := by
  cases tree with
  | empty => rfl
  | node a x right =>
      cases right <;> simp [leftRotate, keys, List.append_assoc]

theorem right_keys (tree : Tree) : keys (rightRotate tree) = keys tree := by
  cases tree with
  | empty => rfl
  | node left y c =>
      cases left <;> simp [rightRotate, keys, List.append_assoc]

def rebalance (l : Tree) (key : Int) (r : Tree) : Tree :=
  if height l > height r + 1 then
    match l with
    | .empty => .node l key r
    | .node a _ b =>
        rightRotate (.node (if height b > height a then leftRotate l else l) key r)
  else if height r > height l + 1 then
    match r with
    | .empty => .node l key r
    | .node b _ c =>
        leftRotate (.node l key (if height b > height c then rightRotate r else r))
  else .node l key r

theorem rebalance_keys (l : Tree) (key : Int) (r : Tree) :
    keys (rebalance l key r) = keys (.node l key r) := by
  unfold rebalance
  split
  · cases l with
    | empty => rfl
    | node a x b =>
        rw [right_keys]
        split <;> simp [keys, left_keys]
  · split
    · cases r with
      | empty => rfl
      | node b y c =>
          rw [left_keys]
          split <;> simp [keys, right_keys]
    · rfl

def Balanced : Tree → Prop
  | .empty => True
  | .node l _ r => Balanced l ∧ Balanced r ∧ height l ≤ height r + 1 ∧ height r ≤ height l + 1

theorem rebalance_local (l r : Tree) (key : Int)
    (left : Balanced l) (right : Balanced r)
    (leftWidth : height l ≤ height r + 2) (rightWidth : height r ≤ height l + 2) :
    Balanced (rebalance l key r) ∧
    max (height l) (height r) ≤ height (rebalance l key r) ∧
    height (rebalance l key r) ≤ 1 + max (height l) (height r) := by
  let span (original : Nat) (result : Tree) :=
    Balanced result ∧ original ≤ height result ∧ height result ≤ 1 + original
  change span (max _ _) (rebalance l key r)
  unfold rebalance
  by_cases excessiveLeft : height l > height r + 1
  · rw [ite_eq_left excessiveLeft]
    cases l with
    | empty => simp [height] at excessiveLeft
    | node a x b =>
        obtain ⟨ba, bb, ab, ba'⟩ := left
        change span (max (height (.node a x b)) (height r))
          (rightRotate (.node (if height b > height a then leftRotate (.node a x b) else .node a x b) key r))
        by_cases inner : height b > height a
        · rw [ite_eq_left inner]
          cases b with
          | empty => simp [height] at inner
          | node c y d =>
              obtain ⟨bc, bd, cd, dc⟩ := bb
              simp only [height] at leftWidth excessiveLeft inner ab ba'
              simp [span, leftRotate, rightRotate, Balanced, ba, bc, bd, right, height]
              omega
        · rw [ite_eq_right inner]
          simp only [height] at leftWidth excessiveLeft
          simp [span, rightRotate, Balanced, ba, bb, right, height]
          omega
  · rw [ite_eq_right excessiveLeft]
    by_cases excessiveRight : height r > height l + 1
    · rw [ite_eq_left excessiveRight]
      cases r with
      | empty => simp [height] at excessiveRight
      | node b y c =>
          obtain ⟨bb, bc, bc', cb⟩ := right
          change span (max (height l) (height (.node b y c)))
            (leftRotate (.node l key (if height b > height c then rightRotate (.node b y c) else .node b y c)))
          by_cases inner : height b > height c
          · rw [ite_eq_left inner]
            cases b with
            | empty => simp [height] at inner
            | node a x d =>
                obtain ⟨ba, bd, ad, da⟩ := bb
                simp only [height] at rightWidth excessiveRight inner bc' cb
                simp [span, leftRotate, rightRotate, Balanced, left, ba, bd, bc, height]
                omega
          · rw [ite_eq_right inner]
            simp only [height] at rightWidth excessiveRight
            simp [span, leftRotate, Balanced, left, bb, bc, height]
            omega
    · rw [ite_eq_right excessiveRight]
      simp only [span, Balanced, left, right, true_and, height]
      omega

def insert (key : Int) : Tree → Tree × Bool
  | .empty => (.node .empty key .empty, true)
  | .node l x r =>
      if key < x then
        let added := insert key l
        if added.2 then (rebalance added.1 x r, true) else (.node l x r, false)
      else if x < key then
        let added := insert key r
        if added.2 then (rebalance l x added.1, true) else (.node l x r, false)
      else (.node l x r, false)

theorem restore_after_growth (l r : Tree) (oldLo oldHi : Nat) (key : Int)
    (left : Balanced l) (right : Balanced r) (oldGap : oldLo ≤ oldHi + 1 ∧ oldHi ≤ oldLo + 1)
    (loGrowth : oldLo ≤ height l ∧ height l ≤ oldLo + 1)
    (hiGrowth : oldHi ≤ height r ∧ height r ≤ oldHi + 1) :
    Balanced (rebalance l key r) ∧
      1 + max oldLo oldHi ≤ height (rebalance l key r) ∧
      height (rebalance l key r) ≤ 1 + max oldLo oldHi + 1 := by
  have ⟨balance, lower, upper⟩ := rebalance_local l r key left right (by omega) (by omega)
  refine ⟨balance, ?_, by omega⟩
  by_cases excessLow : height l > height r + 1
  · omega
  · by_cases excessHigh : height r > height l + 1
    · omega
    · simp only [rebalance, ite_eq_right excessLow, ite_eq_right excessHigh, height]
      omega

theorem insertion_avl (tree : Tree) (key : Int) (invariant : Balanced tree) :
    Balanced (insert key tree).1 ∧
      height tree ≤ height (insert key tree).1 ∧
      height (insert key tree).1 ≤ height tree + 1 := by
  induction tree with
  | empty => simp [insert, Balanced, height]
  | node l x r ihL ihR =>
    obtain ⟨balL, balR, gapL, gapR⟩ := invariant
    by_cases low : key < x
    · by_cases changed : (insert key l).2 = true
      · simp only [insert, ite_eq_left low, changed, ↓reduceIte, height]
        have ⟨balanced, growth⟩ := ihL balL
        exact restore_after_growth _ _ _ _ x balanced balR ⟨gapL, gapR⟩ growth (by omega)
      · simp [insert, low, changed, Balanced, balL, balR, gapL, gapR]
    · by_cases high : x < key
      · by_cases changed : (insert key r).2 = true
        · simp only [insert, ite_eq_right low, ite_eq_left high, changed, ↓reduceIte, height]
          have ⟨balanced, growth⟩ := ihR balR
          exact restore_after_growth _ _ _ _ x balL balanced ⟨gapL, gapR⟩ (by omega) growth
        · simp [insert, low, high, changed, Balanced, balL, balR, gapL, gapR]
      · simp [insert, low, high, Balanced, balL, balR, gapL, gapR]

theorem insertion_count (t : Tree) (key query : Int) :
    (keys (insert key t).1).count query =
      (keys t).count query + (if (insert key t).2 = true ∧ query = key then 1 else 0) := by
  induction t with
  | empty =>
      by_cases h : query = key
      · simp [insert, keys, h]
      · have opposite : key ≠ query := Ne.symm h
        simp [insert, keys, h, opposite]
  | node l x r left right =>
    by_cases low : key < x
    · by_cases changed : (insert key l).2 = true
      · simp only [insert, ite_eq_left low, changed, ↓reduceIte, rebalance_keys, keys, List.count_append]
        rw [left]
        simp only [changed, true_and]
        omega
      · simp [insert, low, changed]
    · by_cases high : x < key
      · by_cases changed : (insert key r).2 = true
        · simp only [insert, ite_eq_right low, ite_eq_left high, changed, ↓reduceIte, rebalance_keys, keys,
                     List.count_append]
          rw [right]
          simp only [changed, true_and]
          omega
        · simp [insert, low, high, changed]
      · simp [insert, low, high]

theorem new_member (tree : Tree) (key member : Int) (contains : member ∈ keys (insert key tree).1) :
    member = key ∨ member ∈ keys tree := by
  by_cases same : member = key
  · exact Or.inl same
  · have positive := List.count_pos_iff.mpr contains
    rw [insertion_count] at positive
    exact Or.inr (List.count_pos_iff.mp (by simpa [same] using positive))

theorem split_order (l r : Tree) (x : Int) :
    (keys (.node l x r)).Pairwise (· < ·) ↔
      (keys l).Pairwise (· < ·) ∧ (keys r).Pairwise (· < ·) ∧
      (∀ y ∈ keys l, y < x) ∧ (∀ y ∈ keys r, x < y) := by
  change (keys l ++ [x] ++ keys r).Pairwise (· < ·) ↔ _
  rw [List.append_assoc]
  change (keys l ++ x :: keys r).Pairwise (· < ·) ↔ _
  rw [List.pairwise_append, List.pairwise_cons]
  constructor
  · rintro ⟨ll, ⟨xr, rr⟩, split⟩
    exact ⟨ll, rr, fun y member => split y member x (by simp), xr⟩
  · rintro ⟨ll, rr, lx, xr⟩
    refine ⟨ll, ⟨xr, rr⟩, ?_⟩
    intro a lm b either
    rcases List.mem_cons.mp either with rfl | rm
    · exact lx a lm
    · exact Int.lt_trans (lx a lm) (xr b rm)

theorem insertion_order (tree : Tree) (key : Int) (ordered : (keys tree).Pairwise (· < ·)) :
    (keys (insert key tree).1).Pairwise (· < ·) := by
  induction tree with
  | empty => simp [insert, keys]
  | node l x r ihL ihR =>
    have ⟨left, right, before, after⟩ := (split_order l r x).mp ordered
    by_cases low : key < x
    · by_cases changed : (insert key l).2 = true
      · simp only [insert, ite_eq_left low, changed, ↓reduceIte, rebalance_keys]
        refine (split_order _ _ _).mpr ⟨ihL left, right, ?_, after⟩
        intro y present
        rcases new_member l key y present with rfl | old
        · exact low
        · exact before y old
      · simpa [insert, low, changed] using ordered
    · by_cases high : x < key
      · by_cases changed : (insert key r).2 = true
        · simp only [insert, ite_eq_right low, ite_eq_left high, changed, ↓reduceIte, rebalance_keys]
          refine (split_order _ _ _).mpr ⟨left, ihR right, before, ?_⟩
          intro y present
          rcases new_member r key y present with rfl | old
          · exact high
          · exact after y old
        · simpa [insert, low, high, changed] using ordered
      · simpa [insert, low, high] using ordered

theorem insertion_flag (tree : Tree) (key : Int) (ordered : (keys tree).Pairwise (· < ·)) :
    (insert key tree).2 = true ↔ key ∉ keys tree := by
  induction tree with
  | empty => simp [insert, keys]
  | node l x r ihL ihR =>
    have ⟨left, right, before, after⟩ := (split_order l r x).mp ordered
    by_cases low : key < x
    · have notRight : key ∉ keys r := fun present => (Int.lt_asymm low) (after key present)
      have different : key ≠ x := Int.ne_of_lt low
      by_cases changed : (insert key l).2 = true <;>
        simpa [insert, low, changed, keys, different, notRight] using ihL left
    · by_cases high : x < key
      · have notLeft : key ∉ keys l := fun present => (Int.lt_asymm high) (before key present)
        have different : key ≠ x := Ne.symm (Int.ne_of_lt high)
        by_cases changed : (insert key r).2 = true <;>
          simpa [insert, low, high, changed, keys, different, notLeft] using ihR right
      · have equal : key = x := by omega
        simp [insert, keys, equal]

theorem unchanged_when_refused (tree : Tree) (key : Int) (refused : (insert key tree).2 = false) :
    (insert key tree).1 = tree := by
  cases tree with
  | empty => simp [insert] at refused
  | node l x r =>
    by_cases low : key < x
    · by_cases changed : (insert key l).2 = true
      · simp [insert, low, changed] at refused
      · simp [insert, low, changed]
    · by_cases high : x < key
      · by_cases changed : (insert key r).2 = true
        · simp [insert, low, high, changed] at refused
        · simp [insert, low, high, changed]
      · simp [insert, low, high]

theorem completed_insert (tree : Tree) (key : Int) (balanced : Balanced tree)
    (ordered : (keys tree).Pairwise (· < ·)) :
    let result := insert key tree
    let scanned := scan result.1
    Balanced result.1 ∧ scanned.1.Pairwise (· < ·) ∧ scanned.2 = scanned.1.length ∧
      (result.2 = true ↔ key ∉ keys tree) ∧
      ∀ query, scanned.1.count query =
        (keys tree).count query + (if result.2 = true ∧ query = key then 1 else 0) := by
  dsimp only
  rw [scan_exact]
  exact ⟨(insertion_avl tree key balanced).1, insertion_order tree key ordered, (key_count _).symm,
    insertion_flag tree key ordered, insertion_count tree key⟩

theorem arena_arithmetic (nodes index : Nat) (bounds : index < nodes)
    (validExtent : 40 * nodes ≤ 2 ^ 64) :
    5 * index + 4 < 2 ^ 63 ∧ nodes < 2 ^ 63 ∧ nodes + 1 < 2 ^ 64 := by
  omega

def wrongScan : Tree → List Int × Nat
  | .empty => ([], 0)
  | .node l x _ =>
      let only := wrongScan l
      (only.1 ++ [x] ++ only.1, 1 + only.2 + only.2)

theorem omitted_child : let tree := Tree.node .empty (-1) (.node .empty 2 .empty)
    scan tree = ([-1, 2], 2) ∧ wrongScan tree = ([-1], 1) := by decide

theorem examples :
    scan .empty = ([], 0) ∧
    insert 2 (.node (.node .empty 1 .empty) 3 .empty) =
      (.node (.node .empty 1 .empty) 2 (.node .empty 3 .empty), true) ∧
    insert 1 (.node .empty 1 .empty) = (.node .empty 1 .empty, false) := by decide

#print axioms scan_exact
#print axioms key_count
#print axioms child_ranks
#print axioms left_keys
#print axioms right_keys
#print axioms rebalance_keys
#print axioms rebalance_local
#print axioms insertion_avl
#print axioms insertion_count
#print axioms insertion_order
#print axioms insertion_flag
#print axioms unchanged_when_refused
#print axioms completed_insert
#print axioms arena_arithmetic
#print axioms omitted_child
#print axioms examples

end AVLStudy
