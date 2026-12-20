import Lean

namespace PC99PageWalk

abbrev Memory := List (Nat × Nat)

inductive Outcome where
  | mapped (physical pcid : Nat) (user writable executable : Bool)
  | noncanonical
  | missing (address : Nat)
  | nonpresent (address : Nat)
  | unsupportedPageSize (address : Nat)
  | reservedNX (address : Nat)
  deriving DecidableEq, Repr

/-- Extract a 4-KiB-aligned physical frame from a paging word. -/
def frame (word : Nat) : Nat := (word / 4096 % 2^40) * 4096

/-- Keep the low PCID bits independent of the selected physical root. -/
theorem tag_preserves_frame (base tag : Nat) (inRange : tag < 4096) :
    frame (base * 4096 + tag) = (base % 2^40) * 4096 := by
  have division : (base * 4096 + tag) / 4096 = base := by omega
  simp [frame, division]

/-- A mapped address retains the exact low page offset. -/
theorem mapped_page_offset (base offset : Nat) (inRange : offset < 4096) :
    (frame base + offset) % 4096 = offset := by
  simp [frame, Nat.add_mod, Nat.mod_eq_of_lt inRange]

/-- Combine the effective rights observed along a path to a 4-KiB leaf. -/
def rights (entries : List Nat) : Bool × Bool × Bool :=
  (entries.all (fun word => word.testBit 2),
   entries.all (fun word => word.testBit 1),
   entries.all (fun word => !word.testBit 63))

/-- Read the exact four paging entries and discard unsupported large pages. -/
def follow (memory : Memory) (linear pcid table : Nat) (nxe : Bool) (seen : List Nat) : List Nat → Outcome
  | [] =>
    match seen with
    | [] => .missing table
    | leaf :: _ =>
      let (user, writable, executable) := rights seen
      .mapped (frame leaf + linear % 4096) pcid user writable executable
  | shift :: shifts =>
    let address := table + (linear / 2^shift % 512) * 8
    match memory.lookup address with
    | none => .missing address
    | some word =>
      if !word.testBit 0 then .nonpresent address
      else if word.testBit 63 && !nxe then .reservedNX address
      else if shift != 12 && word.testBit 7 then .unsupportedPageSize address
      else follow memory linear pcid (frame word) nxe (word :: seen) shifts

/-- Select the bounded four-level walk after checking 48-bit canonicality. -/
def walk (cr3 linear : Nat) (nxe : Bool) (memory : Memory) : Outcome :=
  if linear < 2^47 || (2^64 - 2^47 ≤ linear && linear < 2^64) then
    follow memory linear (cr3 % 4096) (frame cr3) nxe [] [39, 30, 21, 12]
  else .noncanonical

#print axioms tag_preserves_frame
#print axioms mapped_page_offset

end PC99PageWalk
