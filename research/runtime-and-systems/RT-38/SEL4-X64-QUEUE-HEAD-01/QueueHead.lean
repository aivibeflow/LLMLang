import Lean

inductive Phase where
  | running | restart | other
  deriving DecidableEq

structure Entry where
  id : Int
  phase : Phase

inductive Request where
  | idle | selected (id : Int) | refused
  deriving DecidableEq

/-- Map the upstream design scheduler's two eligible states to probe codes. -/
def code : Phase → Int
  | .running => 1
  | .restart => 2
  | .other => 0

/-- The abstract observation is taken before the architecture switch and dequeue. -/
def abstract (idle : Bool) (queue : List Entry) : Request :=
  if idle then .idle else
    match queue.head? with
    | none => .refused
    | some head =>
      match head.phase with
      | .running | .restart => .selected head.id
      | .other => .refused

/-- The positive ABI ID projects the abstract request, while zero is the idle tag. -/
def encode : Request → Int
  | .idle => 0
  | .selected id => id
  | .refused => -1

/-- Numeric projection of the stored scalar body over the input view. -/
def scalar (priority head _second state : Int) : Int :=
  if priority = -1 then 0 else
  if priority < 0 then -1 else
  if priority > 255 then -1 else
  if head ≤ 0 then -1 else
  if state = 1 then head else
  if state = 2 then head else -1

theorem idle_projection (head second state : Int) :
    scalar (-1) head second state = encode (abstract true []) := rfl

theorem choose_head (priority second : Int) (head : Entry) (rest : List Entry)
    (low : 0 ≤ priority) (high : priority ≤ 255) (positive : 0 < head.id) :
    scalar priority head.id second (code head.phase) =
      encode (abstract false (head :: rest)) := by
  have notIdle : priority ≠ -1 := by omega
  have nonnegative : ¬ priority < 0 := by omega
  have within : ¬ 255 < priority := by omega
  have present : ¬ head.id ≤ 0 := by omega
  cases representation : head.phase <;>
    simp [scalar, notIdle, nonnegative, within, present,
      code, abstract, representation, encode]

theorem no_swap_when_identities_differ (priority : Int) (first second : Entry)
    (low : 0 ≤ priority) (high : priority ≤ 255)
    (firstPositive : 0 < first.id) (secondPositive : 0 < second.id)
    (firstReady : first.phase = .running ∨ first.phase = .restart)
    (secondReady : second.phase = .running ∨ second.phase = .restart)
    (different : first.id ≠ second.id) :
    scalar priority first.id second.id (code first.phase) ≠
      scalar priority second.id first.id (code second.phase) := by
  rw [choose_head priority second.id first [second] low high firstPositive,
      choose_head priority first.id second [first] low high secondPositive]
  rcases firstReady with firstPhase | firstPhase <;> rcases secondReady with secondPhase | secondPhase <;>
    simpa [abstract, encode, firstPhase, secondPhase] using different

theorem absent_refused (priority second state : Int) (low : 0 ≤ priority)
    (high : priority ≤ 255) :
    scalar priority 0 second state = encode (abstract false []) := by
  have notIdle : priority ≠ -1 := by omega
  have nonnegative : ¬ priority < 0 := by omega
  have within : ¬ 255 < priority := by omega
  simp [scalar, notIdle, nonnegative, within, abstract, encode]

#print axioms idle_projection
#print axioms choose_head
#print axioms no_swap_when_identities_differ
#print axioms absent_refused
