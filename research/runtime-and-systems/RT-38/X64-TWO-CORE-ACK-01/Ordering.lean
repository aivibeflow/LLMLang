import Lean

/-- A receiver reads after payload publication when the visible flag follows the payload. -/
theorem publishedPayloadBeforeRead (payload flag observed read : Nat)
    (fifo : payload < flag) (observesFlag : flag < observed)
    (receiverOrder : observed < read) : payload < read := by
  omega

/-- A matched completion must precede reuse for either last-arrival case. -/
theorem remoteCompletionBeforeReuse (complete remoteArrival localArrival sense reuse : Nat)
    (remoteOrder : complete < remoteArrival)
    (returnOrder :
      (remoteArrival < localArrival ∧ localArrival < reuse) ∨
      (localArrival < remoteArrival ∧ remoteArrival < sense ∧ sense < reuse)) :
    complete < reuse := by
  rcases returnOrder with left | right <;> omega

/-- Sender-last ordering permits a local return before the sense becomes globally visible. -/
theorem forwardedSenseExample :
    ∃ (complete remoteArrival localArrival reuse globalSense : Nat),
      complete < remoteArrival ∧ remoteArrival < localArrival ∧
      localArrival < reuse ∧ reuse < globalSense := by
  exact ⟨0, 1, 2, 3, 4, by decide⟩

#print axioms publishedPayloadBeforeRead
#print axioms remoteCompletionBeforeReuse
#print axioms forwardedSenseExample
