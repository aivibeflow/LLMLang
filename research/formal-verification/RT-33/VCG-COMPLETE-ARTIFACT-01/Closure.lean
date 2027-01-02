import Symbolic
import Decoder

namespace VCGArtifactClosure

open NativeVCGPaths NativeVCGSymbolic

/-- Compose symbolic generation with the source decoder while preserving refusal. -/
theorem decoder_preserves_observations (signature text : String) (entry : State) :
    (NativeVIRDecoder.decode signature text).map
        (fun body => choose (symbolicPaths (NativeVIRDecoder.lowerBody body) .entryCell) entry) =
      (NativeVIRDecoder.decode signature text).map (fun body => [NativeVIRDecoder.meaning body entry]) := by
  cases NativeVIRDecoder.decode signature text with
  | none => rfl
  | some body =>
    simp only [Option.map_some, Option.some.injEq]
    rw [symbolic_exact]
    cases entry
    exact congrArg Option.toList (NativeVIRDecoder.lower_body_exact body _)

/-- An accepted canonical body preserves the full observation in the symbolic paths. -/
theorem decoded_symbolic_exact (signature text : String) (body : NativeVIRDecoder.Body)
    (decoded : NativeVIRDecoder.decode signature text = some body) (entry : State) :
    choose (symbolicPaths (NativeVIRDecoder.lowerBody body) .entryCell) entry =
      [NativeVIRDecoder.meaning body entry] := by
  simpa only [decoded, Option.map_some, Option.some.injEq] using
    decoder_preserves_observations signature text entry

/-- An exact decoded path artifact inherits the checked generator's postcondition and admission rule. -/
theorem artifact_sound (signature text : String) (body : NativeVIRDecoder.Body)
    (decoded : NativeVIRDecoder.decode signature text = some body)
    (paths : List SymbolicPath) (bound : paths = symbolicPaths (NativeVIRDecoder.lowerBody body) .entryCell)
    (entry : State) (post : Observation → Prop) :
    (∀ outcome ∈ choose paths entry, post outcome) ↔ post (NativeVIRDecoder.meaning body entry) := by
  rw [bound, decoded_symbolic_exact signature text body decoded entry]
  simp

#print axioms decoder_preserves_observations
#print axioms decoded_symbolic_exact
#print axioms artifact_sound

end VCGArtifactClosure
