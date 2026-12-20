import Selector
import QueueHead

/-- The exact two-slot caller observation after translating the mathematical priority result. -/
def dispatch (chosen firstPriority secondPriority : Int) (first second : Entry) : Int :=
  if chosen = -1 then scalar chosen 0 0 0 else
  if chosen < 0 then -1 else
  if chosen = firstPriority then
    if chosen = secondPriority then -1 else scalar chosen first.id 0 (code first.phase)
  else if chosen = secondPriority then scalar chosen second.id 0 (code second.phase)
  else -1

theorem priority_from_pair (physical : Nat → Nat) (first second : Nat)
    (fits : ∀ g < 4, physical g < 2^64) (firstValid : first < 256) (secondValid : second < 256)
    (coherent : ∀ p < 256, readyAt (wordsOf physical) p = decide (p = first ∨ p = second)) :
    select physical = some (max first second) := by
  have firstReady : readyAt (wordsOf physical) first = true := by simp [coherent first firstValid]
  have secondReady : readyAt (wordsOf physical) second = true := by simp [coherent second secondValid]
  have proved := select_projection physical fits
  cases selected : select physical with
  | none =>
    rw [selected] at proved
    have absent := proved first firstValid
    simp [firstReady] at absent
  | some p =>
    rw [selected] at proved
    obtain ⟨inRange, member, maximal⟩ := proved
    have hasEither : p = first ∨ p = second := by simpa [coherent p inRange] using member
    have firstLower := maximal first firstValid firstReady
    have secondLower := maximal second secondValid secondReady
    congr
    omega

/-- The ordinary scalar ABI returns -1 for the empty-domain priority projection. -/
def encodePriority : Option Nat → Int
  | none => -1
  | some priority => priority

/-- An independent abstract queue observation selects by priority, then by list head. -/
def abstractPair (firstPriority secondPriority : Nat) (first second : List Entry) : Request :=
  if firstPriority < secondPriority then abstract false second else abstract false first

theorem composed_pair (physical : Nat → Nat) (firstPriority secondPriority : Nat)
    (first second : Entry) (firstTail secondTail : List Entry)
    (fits : ∀ g < 4, physical g < 2^64)
    (firstValid : firstPriority < 256) (secondValid : secondPriority < 256)
    (different : firstPriority ≠ secondPriority)
    (firstPresent : 0 < first.id) (secondPresent : 0 < second.id)
    (coherent : ∀ p < 256, readyAt (wordsOf physical) p = decide (p = firstPriority ∨ p = secondPriority)) :
    dispatch (encodePriority (select physical)) firstPriority secondPriority first second =
      encode (abstractPair firstPriority secondPriority (first :: firstTail) (second :: secondTail)) := by
  rw [priority_from_pair physical firstPriority secondPriority fits firstValid secondValid coherent]
  by_cases order : firstPriority < secondPriority
  · have maximum : max firstPriority secondPriority = secondPriority := by omega
    have unequal : (secondPriority : Int) ≠ (firstPriority : Int) := by omega
    have usable : ¬ (secondPriority : Int) < 0 := by omega
    have notIdle : (secondPriority : Int) ≠ -1 := by omega
    have high : (secondPriority : Int) ≤ 255 := by omega
    have projected := choose_head ((secondPriority : Int)) 0 second secondTail (by omega) high secondPresent
    simpa [maximum, encodePriority, dispatch, abstractPair, order, unequal, usable, notIdle] using projected
  · have maximum : max firstPriority secondPriority = firstPriority := by omega
    have unequal : (firstPriority : Int) ≠ (secondPriority : Int) := by omega
    have usable : ¬ (firstPriority : Int) < 0 := by omega
    have notIdle : (firstPriority : Int) ≠ -1 := by omega
    have high : (firstPriority : Int) ≤ 255 := by omega
    have projected := choose_head ((firstPriority : Int)) 0 first firstTail (by omega) high firstPresent
    simpa [maximum, encodePriority, dispatch, abstractPair, order, unequal, usable, notIdle] using projected

theorem composed_idle (physical : Nat → Nat) (firstPriority secondPriority : Int) (first second : Entry)
    (allEmpty : ∀ g < 4, physical g = 0) :
    dispatch (encodePriority (select physical)) firstPriority secondPriority first second =
      encode (abstract true []) := by
  have empty : scan (fun g => decide (wordsOf physical g ≠ 0)) 4 = none := by
    apply scan_empty.mpr
    intro g _
    have zero : wordsOf physical g = 0 := allEmpty (3 - g) (by omega)
    simp [zero]
  have noPriority : select physical = none := by
    unfold select
    rw [empty]
  rw [noPriority]
  rfl

#print axioms priority_from_pair
#print axioms composed_pair
#print axioms composed_idle
