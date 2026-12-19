import Layout

namespace PC99Load
open X64Image

/-- Interpret bytes at a segment's physical destination using the prior material model. -/
def physMaterial (s : Segment) (address : Nat) : Option (Option Nat) :=
  material { s with virtualBase := s.physicalBase } address

/-- Describe the portion of RAM justified by one segment of the file. -/
def agrees (s : Segment) (image ram : Nat → UInt8) : Prop :=
  ∀ address, match physMaterial s address with
    | none => True
    | some none => ram address = 0
    | some (some offset) => ram address = image offset

/-- Return the expected origin of a byte in the ordered triple of PC99 segments. -/
def combined (a b c : Segment) (address : Nat) : Option (Option Nat) :=
  (physMaterial a address).orElse (fun _ =>
    (physMaterial b address).orElse (fun _ => physMaterial c address))

/-- An observed prefix read refers to a byte within the bounded ELF input. -/
theorem phys_file_bound (s : Segment) (address offset imageSize : Nat)
    (bounded : s.offset + s.fileSize ≤ imageSize)
    (materialAt : physMaterial s address = some (some offset)) : offset < imageSize := by
  simp only [physMaterial, material] at materialAt
  split at materialAt
  · split at materialAt <;> simp_all <;> omega
  · simp at materialAt

/-- Three local observations imply one pointwise statement on their combined domain. -/
theorem combined_agrees (a b c : Segment) (image ram : Nat → UInt8)
    (ha : agrees a image ram) (hb : agrees b image ram) (hc : agrees c image ram) :
    ∀ address, match combined a b c address with
      | none => True
      | some none => ram address = 0
      | some (some offset) => ram address = image offset := by
  intro address
  unfold combined
  have first := ha address
  have second := hb address
  have third := hc address
  cases h₁ : physMaterial a address with
  | some origin => simpa [h₁, Option.orElse] using first
  | none =>
    cases h₂ : physMaterial b address with
    | some origin => simpa [h₁, h₂, Option.orElse] using second
    | none => simpa [h₁, h₂, Option.orElse] using third

/-- A portable ordering predicate for a layout with three non-overlapping load ranges. -/
def ordered (a b c : Segment) : Prop :=
  a.physicalBase + a.memorySize ≤ b.physicalBase ∧
  b.physicalBase + b.memorySize ≤ c.physicalBase

/-- A byte in an earlier nonoverlapping physical interval is absent from the later one. -/
theorem absent_later (a b : Segment) (address : Nat)
    (separate : a.physicalBase + a.memorySize ≤ b.physicalBase)
    (present : physMaterial a address ≠ none) : physMaterial b address = none :=
  no_shared_virtual_byte {a with virtualBase := a.physicalBase}
    {b with virtualBase := b.physicalBase} address separate present

/-- Ordered ranges admit at most one origin at every physical byte address. -/
theorem unique_origin (a b c : Segment) (address : Nat) (order : ordered a b c) :
    (physMaterial a address ≠ none →
      physMaterial b address = none ∧ physMaterial c address = none) ∧
    (physMaterial b address ≠ none → physMaterial c address = none) := by
  rcases order with ⟨ab, bc⟩
  refine ⟨fun present => ⟨absent_later a b address ab present, ?_⟩,
    absent_later b c address bc⟩
  exact absent_later a c address (by omega) present

#print axioms phys_file_bound
#print axioms combined_agrees
#print axioms unique_origin
end PC99Load
