import Std

namespace SchedulerRefinement

inductive Phase where
  | ready | running | armed | parked | cleanup | cleaned | terminal
  deriving DecidableEq, Repr

inductive AbstractPhase where
  | ready | holding | suspended | cleanup | cleaned | terminal
  deriving DecidableEq, Repr

structure TaskState where
  phase : Phase
  worker : Nat
  epoch : Nat
  used : Nat
  registration : Nat
  pending : Bool
  cancelled : Bool
  decision : Nat
  deriving DecidableEq, Repr

structure TaskView where
  phase : AbstractPhase
  worker : Nat
  epoch : Nat
  used : Nat
  registration : Nat
  signal : Bool
  cancelled : Bool
  decision : Nat
  deriving DecidableEq, Repr

def view (job : TaskState) : TaskView :=
  let p := match job.phase with
           | .ready => .ready
           | .running | .armed => .holding
           | .parked => .suspended
           | .cleanup => .cleanup
           | .cleaned => .cleaned
           | .terminal => .terminal
  ⟨p, job.worker, job.epoch, job.used, job.registration, job.pending, job.cancelled, job.decision⟩

def right (job : TaskState) (worker epoch : Nat) : Bool :=
  decide (0 < worker) && decide (job.worker = worker) && decide (job.epoch = epoch)

def commit (job : TaskState) (worker epoch : Nat) : TaskState :=
  if job.phase = .armed ∧ right job worker epoch = true then
    if job.cancelled then
      { job with phase := .cleanup, worker := 0, registration := 0, pending := false, decision := 2 }
    else if job.pending then
      { job with phase := .ready, worker := 0, registration := 0, pending := false, used := job.used + 1 }
    else { job with phase := .parked, worker := 0 }
  else job

def abstractReleaseWait (current : TaskView) : TaskView :=
  if current.cancelled then
    { current with phase := .cleanup, worker := 0, registration := 0, signal := false, decision := 2 }
  else if current.signal then
    { current with phase := .ready, worker := 0, registration := 0, signal := false, used := current.used + 1 }
  else { current with phase := .suspended, worker := 0 }

theorem exact_epoch (job : TaskState) (worker staleEpoch : Nat) (stale : staleEpoch ≠ job.epoch) :
    right job worker staleEpoch = false ∧ commit job worker staleEpoch = job := by
  have wrong : job.epoch ≠ staleEpoch := Ne.symm stale
  simp [right, wrong, commit]

theorem commit_refines_release (job : TaskState) (worker epoch : Nat)
    (armed : job.phase = .armed) (owns : right job worker epoch = true) :
    view (commit job worker epoch) = abstractReleaseWait (view job) := by
  cases a : job.cancelled <;> cases b : job.pending <;> simp [commit, abstractReleaseWait, view, armed, owns, a, b]

theorem cancelled_disposition (job : TaskState) (worker epoch : Nat)
    (armed : job.phase = .armed) (owns : right job worker epoch = true) (cancel : job.cancelled = true) :
    (commit job worker epoch).phase = .cleanup ∧ (commit job worker epoch).worker = 0 ∧
    (commit job worker epoch).registration = 0 ∧ (commit job worker epoch).pending = false := by
  simp [commit, armed, owns, cancel]

def poll (job : TaskState) : Nat := if job.phase = .terminal then job.decision else 0
def publiclyObserved (job : TaskState) : Nat × Bool × Nat × Nat :=
  (poll job, decide (job.phase = .ready), job.worker, job.epoch)

theorem hidden_signal_matters (job : TaskState) (worker epoch : Nat)
    (armed : job.phase = .armed) (owns : right job worker epoch = true) (live : job.cancelled = false) :
    let quiet := { job with pending := false }
    let signaled := { job with pending := true }
    publiclyObserved quiet = publiclyObserved signaled ∧
      (commit quiet worker epoch).phase = .parked ∧ (commit signaled worker epoch).phase = .ready := by
  simp [publiclyObserved, poll, commit, right, armed, live] at *
  simp [owns]

theorem cleanup_still_pending (job : TaskState) (cleaned : job.phase = .cleaned) :
    poll job = 0 := by simp [poll, cleaned]

#print axioms exact_epoch
#print axioms commit_refines_release
#print axioms cancelled_disposition
#print axioms hidden_signal_matters
#print axioms cleanup_still_pending

end SchedulerRefinement
