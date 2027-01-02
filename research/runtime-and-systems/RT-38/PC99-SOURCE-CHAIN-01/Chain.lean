import Std
import Lean.Data.Json

-- A terminating, read-only I64 decision-tree subset. All literals and
-- admitted register values are nonnegative and at most 4096.
inductive Reg where
  | cmd | cursor | child | pte | waiting | priority | request
  deriving Repr

structure Row where
  cursor : Nat
  child : Nat
  pte : Nat
  waiting : Nat
  priority : Nat
  deriving DecidableEq, Repr

def readReg (s : Row) (c q : Nat) : Reg → Nat
  | .cmd => c
  | .cursor => s.cursor
  | .child => s.child
  | .pte => s.pte
  | .waiting => s.waiting
  | .priority => s.priority
  | .request => q

inductive Body where
  | ret (n : Nat)
  | copy (r : Reg)
  | eq (r : Reg) (n : Nat) (yes no : Body)
  | gt (r : Reg) (n : Nat) (yes no : Body)

def Body.run (ρ : Reg → Nat) : Body → Nat
  | .ret n => n
  | .copy r => ρ r
  | .eq r n y f => if ρ r = n then y.run ρ else f.run ρ
  | .gt r n y f => if ρ r > n then y.run ρ else f.run ρ

def regName : Reg → String
  | .cmd => "cmd"
  | .cursor => "cursor"
  | .child => "child"
  | .pte => "pte"
  | .waiting => "waiting"
  | .priority => "priority"
  | .request => "request"

def Body.render : Body → String
  | .ret n => s!"return {n}i64;"
  | .copy r => s!"return {regName r};"
  | .eq r n y f => "if " ++ regName r ++ " == " ++ toString n ++ "i64 { " ++
      y.render ++ " } " ++ f.render
  | .gt r n y f => "if " ++ regName r ++ " > " ++ toString n ++ "i64 { " ++
      y.render ++ " } " ++ f.render

-- Six pure simultaneous projections over the same immutable snapshot.
def advance : Body := .eq .cmd 1 (.ret 4096) (.copy .cursor)
def install : Body :=
  .eq .cmd 1 (.ret 1)
    (.eq .cmd 4 (.eq .pte 0 (.ret 0) (.copy .child)) (.copy .child))
def publishPage : Body :=
  .eq .cmd 2 (.copy .child) (.eq .cmd 3 (.ret 0) (.copy .pte))
def endpoint : Body :=
  .eq .cmd 5 (.ret 1) (.eq .cmd 6 (.ret 0) (.copy .waiting))
def reprioritize : Body :=
  .gt .cmd 7 (.gt .request 255 (.copy .priority) (.copy .request)) (.copy .priority)
def reply : Body :=
  .eq .cmd 0 (.copy .child)
  (.eq .cmd 1 (.copy .child)
  (.eq .cmd 2 (.eq .child 0 (.ret 1) (.copy .pte))
  (.eq .cmd 3 (.eq .child 0 (.ret 1) (.ret 0))
  (.eq .cmd 4 (.copy .pte)
  (.eq .cmd 5 (.copy .waiting)
  (.eq .cmd 6 (.eq .waiting 1 (.ret 7) (.ret 0))
  (.eq .cmd 7 (.eq .waiting 1 (.ret 2) (.gt .priority 252 (.ret 1) (.ret 2)))
    (.gt .request 255 (.ret 4) (.ret 0)))))))))

def exports : List (String × Body) :=
  [("advance", advance), ("install", install), ("publish_page", publishPage),
   ("endpoint", endpoint), ("reprioritize", reprioritize), ("reply", reply)]

#eval IO.println (Lean.Json.compress (Lean.toJson (exports.map fun (name, b) =>
  (name, "{ total_scalar({ " ++ b.render ++ " }) }"))))

inductive Memory where
  | fresh | page | mapped | spent
  deriving DecidableEq, Repr
inductive Op where
  | lookup | retype | mapPage | unmap | revoke | receive | send | choose | low | overflow | high
  deriving DecidableEq, Repr

structure State where
  mem : Memory
  blocked : Bool
  high : Bool
  deriving DecidableEq, Repr

def initial : State := ⟨.fresh, false, false⟩

def encode (s : State) : Row :=
  ⟨if s.mem = .fresh then 0 else 4096,
   if s.mem = .page ∨ s.mem = .mapped then 1 else 0,
   if s.mem = .mapped then 1 else 0,
   s.blocked.toNat, if s.high then 255 else 250⟩

def wire : Op → Nat × Nat
  | .lookup => (0,0) | .retype => (1,0) | .mapPage => (2,0)
  | .unmap => (3,0) | .revoke => (4,0) | .receive => (5,0)
  | .send => (6,0) | .choose => (7,0)
  | .low => (8,250) | .overflow => (9,256) | .high => (10,255)

def sourceStep (s : Row) (a : Op) : Row × Nat :=
  let ρ := readReg s (wire a).1 (wire a).2
  (⟨advance.run ρ, install.run ρ, publishPage.run ρ, endpoint.run ρ,
    reprioritize.run ρ⟩, reply.run ρ)

-- Independently specified finite projection of the cited l4v equations.
def chooseHead (s : State) : Nat :=
  let queues : List (Nat × List Nat) :=
    [(255, if s.high && !s.blocked then [1] else []),
     (252, [2]), (250, if !s.high && !s.blocked then [1] else [])]
  ((queues.flatMap Prod.snd).headD 0)

def spec (s : State) : Op → State × Nat
  | .lookup => (s, match s.mem with | .fresh | .spent => 0 | _ => 1)
  | .retype => match s.mem with
    | .fresh | .spent => ({s with mem := .page}, 0)
    | _ => (s, 1)
  | .mapPage => if s.mem = .page then ({s with mem := .mapped}, 0) else (s, 1)
  | .unmap => match s.mem with
    | .mapped | .page => ({s with mem := .page}, 0)
    | _ => (s, 1)
  | .revoke => match s.mem with
    | .page => ({s with mem := .spent}, 0)
    | .mapped => (s, 1)
    | _ => (s, 0)
  | .receive => if s.blocked then (s, 1) else ({s with blocked := true}, 0)
  | .send => if s.blocked then ({s with blocked := false}, 7) else (s, 0)
  | .choose => (s, chooseHead s)
  | .low => ({s with high := false}, 0)
  | .overflow => (s, 4)
  | .high => ({s with high := true}, 0)

set_option maxHeartbeats 3000000
theorem simulation (s : State) (a : Op) :
    sourceStep (encode s) a = (encode (spec s a).1, (spec s a).2) := by
  rcases s with ⟨m,b,h⟩
  cases m <;> cases b <;> cases h <;> cases a <;> rfl

def trace {α : Type} (step : α → Op → α × Nat) (s : α) : List Op → α × List Nat
  | [] => (s, [])
  | a :: xs =>
    let next := step s a
    let rest := trace step next.1 xs
    (rest.1, next.2 :: rest.2)

theorem traces (xs : List Op) (s : State) :
    trace sourceStep (encode s) xs =
    (encode (trace spec s xs).1, (trace spec s xs).2) := by
  induction xs generalizing s with
  | nil => rfl
  | cons a xs ih => simp only [trace, simulation, ih]

def path (s : State) : List Op :=
  (match s.mem with
   | .fresh => []
   | .page => [.retype]
   | .mapped => [.retype, .mapPage]
   | .spent => [.retype, .revoke]) ++
  (if s.high then [.high] else []) ++ (if s.blocked then [.receive] else [])

theorem reachable (s : State) : (trace sourceStep (encode initial) (path s)).1 = encode s := by
  rw [traces]
  rcases s with ⟨m,b,h⟩
  cases m <;> cases b <;> cases h <;> rfl

theorem lifecycle :
    trace sourceStep (encode initial)
      [.retype,.lookup,.mapPage,.revoke,.receive,.high,.choose,.send,.choose,
       .overflow,.unmap,.revoke,.lookup,.retype] =
    (encode ⟨.page,false,true⟩, [0,1,0,1,0,0,2,7,1,4,0,0,0,0]) := by
  rw [traces]
  rfl

#print axioms simulation
#print axioms traces
#print axioms reachable
#print axioms lifecycle

-- Explicit forward simulation interface. A provider must exhibit an actual
-- reference successor, including the observation, for every related pair.
-- For local refusals its relation must allow an explicit harness stutter.
section Bridge
variable {K : Type}
variable (R : State → K → Prop) (step : K → Op → Nat → K → Prop)

inductive Executes (step : K → Op → Nat → K → Prop) :
    K → List Op → List Nat → K → Prop where
  | done (k : K) : Executes step k [] [] k
  | next {k k' k'' : K} {a : Op} {o : Nat} {xs : List Op} {os : List Nat} :
      step k a o k' → Executes step k' xs os k'' → Executes step k (a :: xs) (o :: os) k''

def Provider : Prop :=
  ∀ s k, R s k → ∀ a, ∃ k', step k a (spec s a).2 k' ∧ R (spec s a).1 k'

theorem transfer (h : Provider R step) (xs : List Op) (s : State) (k : K) (rel : R s k) :
    ∃ k' s', Executes step k xs (trace sourceStep (encode s) xs).2 k' ∧
      R s' k' ∧ (trace sourceStep (encode s) xs).1 = encode s' := by
  rw [traces]
  induction xs generalizing s k with
  | nil => exact ⟨k, s, .done k, rel, rfl⟩
  | cons a xs ih =>
    obtain ⟨t, first, link⟩ := h s k rel a
    obtain ⟨u, v, rest, last, finish⟩ := ih _ t link
    exact ⟨u, v, .next first rest, last, finish⟩

-- A concrete finite provider. No assertion about HOL heap membership.
theorem finiteProvider : Provider (fun s r => encode s = r)
    (fun r a o r' => sourceStep r a = (r', o)) := by
  intro s r h a
  subst r
  exact ⟨_, simulation s a, rfl⟩

end Bridge

#print axioms transfer
#print axioms finiteProvider
