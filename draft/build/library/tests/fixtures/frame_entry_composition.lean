import frame_dispatch_transition

set_option warningAsError true

/-!
Relate dense validator cells to independent visible values at every record
boundary. The local action is the outcome of the checked ordered grammar for
the next record and the current visible state.
-/

namespace FrameEntryComposition

open FrameDispatchTransition

structure Cell where
  kind : Nat
  writable : Bool
  deriving DecidableEq

structure Dense where
  kinds : Nat → Nat
  writable : Nat → Bool

def emptyDense : Dense := ⟨fun _ => 0, fun _ => false⟩

def invisible : Nat → Option Cell := fun _ => none

def project (dense : Dense) (index j : Nat) : Option Cell :=
  if j < index ∧ dense.kinds j ≠ 0 then some ⟨dense.kinds j, dense.writable j⟩ else none

def futureClean (dense : Dense) (index : Nat) : Prop :=
  ∀ j, index ≤ j → dense.kinds j = 0 ∧ dense.writable j = false

theorem initial_visibility : project emptyDense 0 = invisible := by
  funext j
  simp [project, emptyDense, invisible]

theorem initial_cells_clean : futureClean emptyDense 0 := by
  intro j _
  simp [emptyDense]

structure Block where
  start : Nat
  ending : Nat
  closer : Nat
  sawExit : Bool

structure Scope where
  opener : Nat
  closeAt : Nat
  closer : Nat
  sawExit : Bool
  deriving DecidableEq

def emptyBlock : Block := ⟨0, 0, 0, false⟩

def scopeOf (block : Block) : Option Scope :=
  if block.ending = 0 then none
  else some ⟨block.start - 1, block.ending - 1, block.closer, block.closer == 101 && block.sawExit⟩

theorem initial_scope : scopeOf emptyBlock = none := by rfl

theorem closing_same (block : Block) (index : Nat) :
    (scopeOf block).any (fun scope => scope.closeAt == index) = (block.ending == index + 1) := by
  unfold scopeOf
  split
  · rename_i zero
    simp [zero]
  · rename_i nonzero
    change (block.ending - 1 == index) = (block.ending == index + 1)
    apply Bool.eq_iff_iff.mpr
    simp only [beq_iff_eq]
    omega

theorem start_of_active_scope (block : Block) (scope : Scope)
    (active : scopeOf block = some scope) (positive : 0 < block.start) :
    scope.opener + 1 = block.start := by
  unfold scopeOf at active
  split at active
  · contradiction
  · cases active
    change block.start - 1 + 1 = block.start
    omega

inductive BlockAction
  | keep
  | openScope (target closer : Nat)
  | markExit

def denseScopeStep (block : Block) (index : Nat) (action : BlockAction) : Block :=
  if block.ending = index + 1 then ⟨index, 0, 0, block.sawExit⟩
  else match action with
    | .keep => block
    | .openScope target closer =>
        ⟨index + 1, target, closer, if closer == 101 then false else block.sawExit⟩
    | .markExit => { block with sawExit := true }

def referenceScopeStep (scope : Option Scope) (index : Nat) (action : BlockAction) : Option Scope :=
  if scope.any (fun block => block.closeAt == index) then none
  else match action with
    | .keep => scope
    | .openScope target closer => some ⟨index, target - 1, closer, false⟩
    | .markExit => scope.map (fun block => { block with sawExit := true })

-- The existing grammar checker supplies these guards for the only two
-- changes of active scope. The close test uses the pre-dispatch block.
def scopeActionAllowed (block : Block) (action : BlockAction) : Prop :=
  match action with
  | .keep => True
  | .openScope target closer => 0 < target ∧ (closer = 114 ∨ closer = 101)
  | .markExit => block.closer = 101

theorem scope_step (block : Block) (index : Nat) (action : BlockAction)
    (allowed : scopeActionAllowed block action) :
    scopeOf (denseScopeStep block index action) = referenceScopeStep (scopeOf block) index action := by
  simp only [denseScopeStep, referenceScopeStep, closing_same, beq_iff_eq]
  split
  · rfl
  · cases action with
    | keep => rfl
    | openScope target closer =>
      obtain ⟨positive, tag⟩ := allowed
      have nonzero : target ≠ 0 := by omega
      rcases tag with rfl | rfl <;> simp [scopeOf, nonzero]
    | markExit =>
      have tag : block.closer = 101 := allowed
      by_cases inactive : block.ending = 0
      · simp [scopeOf, inactive]
      · simp [scopeOf, inactive, tag]

structure Write where
  kind : Nat
  writable : Bool

def visibleWrite (write : Write) : Option Cell :=
  if write.kind = 0 then none else some ⟨write.kind, write.writable⟩

def denseWrite (dense : Dense) (closing : Bool) (start index : Nat) (write : Write) : Dense :=
  ⟨commitRecord dense.kinds closing start index write.kind,
   fun j => if j = index && write.writable then true else dense.writable j⟩

def referenceWrite (visible : Nat → Option Cell) (clears : Nat → Bool)
    (index : Nat) (write : Write) : Nat → Option Cell :=
  fun j => if j = index then visibleWrite write else if clears j then none else visible j

theorem writes_preserve_future (dense : Dense) (closing : Bool) (start index : Nat)
    (write : Write) (ordered : start ≤ index) (clean : futureClean dense index) :
    futureClean (denseWrite dense closing start index write) (index + 1) := by
  intro j next
  have old : index ≤ j := by omega
  have different : j ≠ index := by omega
  have outside : ¬j < index := by omega
  obtain ⟨kind, writable⟩ := clean j old
  simp [denseWrite, continuation_cells _ _ _ _ _ _ ordered, different, outside, kind, writable]

theorem writes_preserve_visibility (dense : Dense) (closing : Bool) (start index : Nat)
    (write : Write) (ordered : start ≤ index) (clean : futureClean dense index) :
    project (denseWrite dense closing start index write) (index + 1) =
      referenceWrite (project dense index) (fun j => closing && decide (start ≤ j ∧ j < index)) index write := by
  funext j
  have continued : j < index + 1 ↔ j ≤ index := by omega
  obtain ⟨_, oldWritable⟩ := clean index (Nat.le_refl _)
  by_cases same : j = index
  · subst j
    cases write.writable <;>
      simp [project, denseWrite, continuation_cells _ _ _ _ _ _ ordered,
        referenceWrite, visibleWrite, oldWritable]
  · have prev : j ≤ index ↔ j < index := by omega
    cases closing
    · simp [project, denseWrite, continuation_cells _ _ _ _ _ _ ordered,
        referenceWrite, continued, prev, same]
    · by_cases inside : start ≤ j ∧ j < index
      · simp [project, denseWrite, continuation_cells _ _ _ _ _ _ ordered,
          referenceWrite, continued, prev, same, inside]
      · simp [project, denseWrite, continuation_cells _ _ _ _ _ _ ordered,
          referenceWrite, continued, prev, same, inside]

-- Expand the verified ordered header conditions independently of the
-- reference's profile table. Bytes 76 and 83 encode the frame magic.
def sourceHeader (a b mode arity : Nat) : Bool :=
  let wide := mode == 87
  let storage := mode == 66 || wide
  let loops := mode == 76 || storage
  let reads := mode == 82
  let guards := mode == 88 || loops || reads
  !(a != 76 || b != 83 || (mode != 49 && !guards) || decide (arity > 2) ||
    (reads && arity != 2))

def referenceHeader (a b mode arity : Nat) : Bool :=
  a == 76 && b == 83 && decide (arity ≤ 2) &&
    match mode with
    | 49 | 88 | 76 | 66 | 87 => true
    | 82 => arity == 2
    | _ => false

theorem header_relation (a b mode arity : Nat) :
    sourceHeader a b mode arity = referenceHeader a b mode arity := by
  by_cases p : mode = 49
  · subst mode
    apply Bool.eq_iff_iff.mpr
    simp [sourceHeader, referenceHeader, Bool.and_assoc, bne, Nat.not_lt]
  by_cases p : mode = 88
  · subst mode
    apply Bool.eq_iff_iff.mpr
    simp [sourceHeader, referenceHeader, Bool.and_assoc, bne, Nat.not_lt]
  by_cases p : mode = 76
  · subst mode
    apply Bool.eq_iff_iff.mpr
    simp [sourceHeader, referenceHeader, Bool.and_assoc, bne, Nat.not_lt]
  by_cases p : mode = 66
  · subst mode
    apply Bool.eq_iff_iff.mpr
    simp [sourceHeader, referenceHeader, Bool.and_assoc, bne, Nat.not_lt]
  by_cases p : mode = 87
  · subst mode
    apply Bool.eq_iff_iff.mpr
    simp [sourceHeader, referenceHeader, Bool.and_assoc, bne, Nat.not_lt]
  by_cases p : mode = 82
  · subst mode
    apply Bool.eq_iff_iff.mpr
    simp [sourceHeader, referenceHeader, Bool.and_assoc, bne, Nat.not_lt]
  · unfold referenceHeader
    split <;> simp_all [sourceHeader]

-- A successful prefix always has a nonempty run with an integral
-- record count. The paired provider law supplies the exact layout equation.
theorem entry_count (length count : Nat)
    (layout : length = 4 + 5 * count) (countRange : 1 ≤ count ∧ count ≤ 256) :
    (length - 4) / 5 = count ∧ 9 ≤ length ∧ length ≤ 1284 := by omega

theorem final_boolean_relation (dense : Dense) (count : Nat) (nonempty : 0 < count)
    (visible : Nat → Option Cell) (related : project dense count = visible) :
    (dense.kinds (count - 1) = 105) ↔
      (visible (count - 1)).any (fun cell => cell.kind == 105) = true := by
  have last : count - 1 < count := by omega
  rw [← related]
  unfold project
  by_cases zero : dense.kinds (count - 1) = 0
  · simp [last, zero]
  · simp [last, zero]

structure Machine where
  dense : Dense
  block : Block

structure Reference where
  visible : Nat → Option Cell
  scope : Option Scope

structure Decision where
  write : Write
  action : BlockAction

-- A rejected guard or payload supplies no successful decision. The
-- per-arm checker establishes the chosen decision from the typed grammar.
abbrev Grammar (Record : Type) := Record → Nat → Nat → Reference → Option Decision

def view (machine : Machine) (index : Nat) : Reference :=
  ⟨project machine.dense index, scopeOf machine.block⟩

def related (count index : Nat) (machine : Machine) (ref : Reference) : Prop :=
  view machine index = ref ∧ futureClean machine.dense index ∧
    invariant count index machine.block.start machine.block.ending machine.block.closer ∧
    (machine.block.ending ≠ 0 → 0 < machine.block.start)

def emptyMachine : Machine := ⟨emptyDense, emptyBlock⟩
def emptyReference : Reference := ⟨invisible, none⟩

theorem initial_related (count : Nat) :
    related count 0 emptyMachine emptyReference := by
  refine ⟨?_, initial_cells_clean, initial count, ?_⟩
  · simp [view, emptyMachine, emptyReference, initial_visibility, initial_scope]
  · simp [emptyMachine, emptyBlock]

-- These are consequences checked in the source opener and exit guards.
-- The guard is expressed in terms of the observable scope.
def allowed (scope : Option Scope) (count index : Nat) : BlockAction → Prop
  | .keep => True
  | .openScope target closer =>
      scope = none ∧ index + 1 < target ∧ target < count ∧ (closer = 114 ∨ closer = 101)
  | .markExit => ∃ active, scope = some active ∧ active.closer = 101

def denseNext (index : Nat) (machine : Machine) (decision : Decision) : Machine :=
  ⟨denseWrite machine.dense (machine.block.ending == index + 1) machine.block.start index decision.write,
   denseScopeStep machine.block index decision.action⟩

def referenceNext (index : Nat) (ref : Reference) (decision : Decision) : Reference :=
  let clears := fun j => ref.scope.any (fun block =>
    block.closeAt == index && decide (block.opener < j ∧ j < index))
  ⟨referenceWrite ref.visible clears index decision.write,
   referenceScopeStep ref.scope index decision.action⟩

theorem allowed_scope_action (block : Block) (count index : Nat) (action : BlockAction)
    (checked : allowed (scopeOf block) count index action) :
    scopeActionAllowed block action := by
  cases action with
  | keep => trivial
  | openScope target closer =>
    have facts := checked
    change scopeOf block = none ∧ index + 1 < target ∧ target < count ∧
      (closer = 114 ∨ closer = 101) at facts
    exact ⟨by omega, facts.2.2.2⟩
  | markExit =>
    obtain ⟨scope, shape, tag⟩ := checked
    unfold scopeOf at shape
    split at shape
    · contradiction
    · cases shape
      exact tag

theorem block_step_preserves (block : Block) (count index : Nat) (action : BlockAction)
    (before : invariant count index block.start block.ending block.closer)
    (positive : block.ending ≠ 0 → 0 < block.start)
    (inside : index < count)
    (checked : allowed (scopeOf block) count index action) :
    let next := denseScopeStep block index action
    invariant count (index + 1) next.start next.ending next.closer ∧
      (next.ending ≠ 0 → 0 < next.start) := by
  unfold denseScopeStep
  split
  · exact ⟨close_preserves count index inside, by simp⟩
  · rename_i notClosing
    cases action with
    | keep => exact ⟨ordinary_preserves count index block.start block.ending block.closer before inside notClosing, positive⟩
    | markExit => exact ⟨ordinary_preserves count index block.start block.ending block.closer before inside notClosing, positive⟩
    | openScope target closer =>
      obtain ⟨_, lower, upper, tag⟩ := checked
      refine ⟨open_preserves count index target closer ⟨lower, upper⟩ tag, ?_⟩
      intro _
      change 0 < index + 1
      omega

theorem one_record (count index : Nat) (machine : Machine) (ref : Reference)
    (decision : Decision) (before : related count index machine ref) (inside : index < count)
    (checked : allowed ref.scope count index decision.action) :
    related count (index + 1) (denseNext index machine decision) (referenceNext index ref decision) := by
  obtain ⟨repr, clean, bounds, positive⟩ := before
  subst ref
  have ordered := bounds.1
  have checkedScope : allowed (scopeOf machine.block) count index decision.action := checked
  have scopeBounds := block_step_preserves machine.block count index decision.action bounds positive inside checkedScope
  have rangeEq : (fun j => (scopeOf machine.block).any (fun block =>
      block.closeAt == index && decide (block.opener < j ∧ j < index))) =
      (fun j => (machine.block.ending == index + 1) && decide (machine.block.start ≤ j ∧ j < index)) := by
    funext j
    by_cases inactive : machine.block.ending = 0
    · simp [scopeOf, inactive]
    · have pos := positive inactive
      have closeAt : (machine.block.ending - 1 == index) = (machine.block.ending == index + 1) := by
        apply Bool.eq_iff_iff.mpr
        simp only [beq_iff_eq]
        omega
      have left : machine.block.start - 1 < j ↔ machine.block.start ≤ j := by omega
      simp [scopeOf, inactive, left, closeAt]
  refine ⟨?_, writes_preserve_future _ _ _ _ _ ordered clean, ?_⟩
  · unfold view referenceNext denseNext
    simp only [rangeEq, writes_preserve_visibility _ _ _ _ _ ordered clean,
      scope_step _ _ _ (allowed_scope_action _ _ _ _ checkedScope)]
  · exact scopeBounds

def denseRun (grammar : Grammar Record) (count index : Nat) (machine : Machine) : List Record → Bool
  | [] => machine.dense.kinds (count - 1) == 105
  | record :: rest =>
      match grammar record index count (view machine index) with
      | none => false
      | some decision => denseRun grammar count (index + 1) (denseNext index machine decision) rest

def referenceRun (grammar : Grammar Record) (count index : Nat) (ref : Reference) : List Record → Bool
  | [] => ref.scope.isNone && (ref.visible (count - 1)).any (fun cell => cell.kind == 105)
  | record :: rest =>
      match grammar record index count ref with
      | none => false
      | some decision => referenceRun grammar count (index + 1) (referenceNext index ref decision) rest

-- Guard soundness is supplied by the checked opener and exit clauses, not
-- by an assumed successful run. Rejection can occur at any record.
def grammarGuards (grammar : Grammar Record) : Prop :=
  ∀ record index count ref decision, grammar record index count ref = some decision →
    allowed ref.scope count index decision.action

theorem terminal_scope_closed (count : Nat) (machine : Machine) (ref : Reference)
    (before : related count count machine ref) : ref.scope = none := by
  obtain ⟨projection, _, bounds, _⟩ := before
  obtain ⟨_, _, inactive | active⟩ := bounds
  · simpa [view, scopeOf, inactive.1] using congrArg Reference.scope projection.symm
  · exact (Nat.lt_irrefl count (Nat.lt_trans active.1 active.2.1)).elim

theorem acceptance_from_related (grammar : Grammar Record) (guarded : grammarGuards grammar)
    (count index : Nat) (machine : Machine) (ref : Reference) (records : List Record)
    (nonempty : 0 < count) (remaining : index + records.length = count)
    (before : related count index machine ref) :
    denseRun grammar count index machine records = referenceRun grammar count index ref records := by
  induction records generalizing index machine ref with
  | nil =>
    have finished : index = count := by simpa using remaining
    subst index
    have visible : project machine.dense count = ref.visible :=
      congrArg Reference.visible before.1
    apply Bool.eq_iff_iff.mpr
    simpa only [denseRun, referenceRun, beq_iff_eq, terminal_scope_closed count machine ref before,
      Option.isNone_none, Bool.true_and] using
      final_boolean_relation machine.dense count nonempty ref.visible visible
  | cons record rest ih =>
    have inside : index < count := by simp at remaining; omega
    have shorter : index + 1 + rest.length = count := by simp at remaining; omega
    simp only [denseRun, referenceRun, before.1]
    cases h : grammar record index count ref with
    | none => rfl
    | some decision =>
      exact ih (index + 1) (denseNext index machine decision) (referenceNext index ref decision)
        shorter (one_record count index machine ref decision before inside (guarded _ _ _ _ _ h))

theorem acceptance_from_entry (grammar : Grammar Record) (guarded : grammarGuards grammar)
    (records : List Record) (nonempty : 0 < records.length) :
    denseRun grammar records.length 0 emptyMachine records =
      referenceRun grammar records.length 0 emptyReference records :=
  acceptance_from_related grammar guarded _ _ _ _ _ nonempty (by simp) (initial_related _)

#print axioms initial_visibility
#print axioms scope_step
#print axioms writes_preserve_future
#print axioms writes_preserve_visibility
#print axioms header_relation
#print axioms entry_count
#print axioms final_boolean_relation
#print axioms acceptance_from_entry

end FrameEntryComposition
