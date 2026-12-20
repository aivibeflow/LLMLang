import LinearCertificate

open LinearCertificate

def fixture : List (Query × Certificate) := [
  ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -2, -4⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [1, 1, 1]⟩⟩,
  ⟨⟨"base", .satisfiability, [⟨-1, -1, -4⟩, ⟨0, 1, 2⟩, ⟨1, 0, 1⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [1, 1, 1]⟩⟩,
  ⟨⟨"base", .other, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [1, 1, 1]⟩⟩,
  ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [1, 1, 1]⟩⟩,
  ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [1, 1, 1, 0]⟩⟩,
  ⟨⟨"fractional", .satisfiability, [⟨2, 0, 1⟩, ⟨-2, 0, -1⟩, ⟨0, 1, 0⟩, ⟨0, -1, 0⟩]⟩, ⟨⟨"fractional", .satisfiability, [⟨2, 0, 1⟩, ⟨-2, 0, -1⟩, ⟨0, 1, 0⟩, ⟨0, -1, 0⟩]⟩, [1, 1, 0, 0]⟩⟩,
  ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [0, 1, 1]⟩⟩,
  ⟨⟨"negative", .satisfiability, [⟨1, 0, 0⟩, ⟨1, 0, 1⟩]⟩, ⟨⟨"negative", .satisfiability, [⟨1, 0, 0⟩, ⟨1, 0, 1⟩]⟩, [1, -1]⟩⟩,
  ⟨⟨"boundary", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -3⟩]⟩, ⟨⟨"boundary", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -3⟩]⟩, [1, 1, 1]⟩⟩,
  ⟨⟨"base", .satisfiability, [⟨-1, -1, -4⟩, ⟨0, 1, 2⟩, ⟨1, 0, 1⟩]⟩, ⟨⟨"base", .satisfiability, [⟨-1, -1, -4⟩, ⟨0, 1, 2⟩, ⟨1, 0, 1⟩]⟩, [1, 1, 1]⟩⟩,
  ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [1, 1]⟩⟩,
  ⟨⟨"new-context", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [1, 1, 1]⟩⟩,
  ⟨⟨"base", .other, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, ⟨⟨"base", .other, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [1, 1, 1]⟩⟩,
  ⟨⟨"weighted", .satisfiability, [⟨2, 1, 1⟩, ⟨-1, 2, -1⟩, ⟨0, -5, -1⟩]⟩, ⟨⟨"weighted", .satisfiability, [⟨2, 1, 1⟩, ⟨-1, 2, -1⟩, ⟨0, -5, -1⟩]⟩, [1, 2, 1]⟩⟩,
  ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, ⟨⟨"base", .satisfiability, [⟨1, 0, 1⟩, ⟨0, 1, 2⟩, ⟨-1, -1, -4⟩]⟩, [0, 0, 0]⟩⟩
]

def observations : List Bool := fixture.map (fun entry => check entry.1 entry.2)

theorem fixture_agreement : observations = [false, false, false, true, false, false, false, false, false, true, false, false, false, true, false] := by decide

#print axioms fixture_agreement
#print axioms LinearCertificate.sound
#print axioms LinearCertificate.exact_binding

def main : IO Unit :=
  fixture.forM (fun entry => IO.println (check entry.1 entry.2))
