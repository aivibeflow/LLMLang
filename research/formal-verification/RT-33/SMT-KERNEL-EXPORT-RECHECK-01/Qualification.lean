import LinearCertificate

open LinearCertificate

namespace Qualification

def subject : Query :=
  ⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩

def certificate : Certificate := ⟨subject, [1, 1, 1]⟩

/-- Reduce the bound certificate's verdict to true in the kernel. -/
theorem computed : check subject certificate = true := by decide

/-- Reuse the independently reviewed rule on the exact prior fixture. -/
theorem checked (u v denominator : Int) (positive : 0 < denominator) :
    ¬ (∀ r ∈ subject.rows, Holds u v denominator r) :=
  sound subject certificate computed u v denominator positive

/-- Re-derive the same contradiction without invoking the certificate checker. -/
theorem direct (u v denominator : Int) (positive : 0 < denominator) :
    ¬ (∀ r ∈ subject.rows, Holds u v denominator r) := by
  intro model
  have x := model ⟨1, 0, 1⟩ (by simp [subject])
  have y := model ⟨0, 1, 2⟩ (by simp [subject])
  have sum := model ⟨-1, -1, -4⟩ (by simp [subject])
  simp [Holds] at x y sum
  omega

/-- Negative provenance control for an otherwise identical conclusion. -/
axiom checkerReport : check subject certificate = true

theorem reported (u v denominator : Int) (positive : 0 < denominator) :
    ¬ (∀ r ∈ subject.rows, Holds u v denominator r) :=
  sound subject certificate checkerReport u v denominator positive

#print axioms computed
#print axioms checked
#print axioms direct
#print axioms reported

end Qualification
