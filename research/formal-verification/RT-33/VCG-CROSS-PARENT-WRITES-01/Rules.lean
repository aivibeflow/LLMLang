import Lean

structure Entry where
  left : Int
  right : Int
  spare : Int
  stamp : Int

def setLeft (s : Entry) (v : Int) : Entry := { s with left := v }
def setRight (s : Entry) : Entry := { s with right := 2 }
def setSpare (s : Entry) : Entry := { s with spare := 2 }

theorem referenceOrder (s : Entry) (h : s.left ≤ 1) :
    (setRight s).left ≤ (setRight s).right ∧
    (setLeft (setRight s) 1).left ≤ (setLeft (setRight s) 1).right := by
  constructor
  · change s.left ≤ 2
    exact Int.le_trans h (by decide)
  · change (1 : Int) ≤ 2
    decide

theorem referenceFrame (s : Entry) :
    (setRight s).stamp = s.stamp ∧ (setLeft (setRight s) 1).stamp = s.stamp ∧
    (setRight s).spare = s.spare ∧ (setLeft (setRight s) 1).spare = s.spare := by
  exact ⟨rfl, rfl, rfl, rfl⟩

theorem sameExit (s : Entry) : setRight (setLeft s 1) = setLeft (setRight s) 1 := by
  rfl

def start : Entry := ⟨0, 0, 0, 7⟩

theorem reorderedFirst : (setLeft start 1).right < (setLeft start 1).left := by decide

theorem redirectedSecond :
    (setLeft (setSpare start) 1).right < (setLeft (setSpare start) 1).left := by decide

theorem negativeParent :
    (setLeft (setRight start) (-1)).left < 0 := by decide

#print axioms referenceOrder
#print axioms referenceFrame
#print axioms sameExit
#print axioms reorderedFirst
#print axioms redirectedSecond
#print axioms negativeParent
