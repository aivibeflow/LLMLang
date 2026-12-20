import Discharge

namespace AuthorityFixture

structure Binding where
  generation : Nat
  provider : Nat
  requiredContract : Nat
  imports : Nat
  offset : Nat
  expected : Nat
  deriving DecidableEq

def old : Binding := ⟨1, 101, 17, 301, 2, 12⟩
def current : Binding := ⟨2, 102, 17, 302, 3, 13⟩

def providerKey (binding : Binding) : Key where
  subject := binding.provider
  contract := binding.requiredContract
  version := binding.generation
  imports := binding.imports

def Leaf (binding : Binding) : Prop := binding.offset = binding.expected - 10
def Provider (binding : Binding) : Prop := binding.offset + 10 = binding.expected
def Caller (binding : Binding) : Prop := binding.offset + 10 + 1 = binding.expected + 1

theorem callerLocal : ∀ binding, Provider binding → Caller binding :=
  fun _ premise => congrArg (fun value : Nat => value + 1) premise

theorem leafOld : Leaf old := rfl
theorem leafCurrent : Leaf current := rfl

theorem providerOld (premise : Leaf old) : Provider old :=
  congrArg (fun value : Nat => value + 10) premise

theorem providerCurrent (premise : Leaf current) : Provider current :=
  congrArg (fun value : Nat => value + 10) premise

theorem closedOld : Caller old :=
  one_way_composition Provider Caller old callerLocal (providerOld leafOld)

theorem closedCurrent : Caller current :=
  one_way_composition Provider Caller current callerLocal (providerCurrent leafCurrent)

theorem staleProvider : ¬ Discharged (providerKey current) ⟨providerKey old, .checked⟩ :=
  changed_version_refuses_old_evidence (providerKey current)
    ⟨providerKey old, .checked⟩ (by decide)

theorem staleImport :
    ¬ Discharged (providerKey current) ⟨providerKey { current with imports := 301 }, .checked⟩ :=
  missing_import_correspondence_refuses (providerKey current)
    ⟨providerKey { current with imports := 301 }, .checked⟩ (by decide)

#print axioms callerLocal
#print axioms leafOld
#print axioms leafCurrent
#print axioms providerOld
#print axioms providerCurrent
#print axioms closedOld
#print axioms closedCurrent
#print axioms staleProvider
#print axioms staleImport

-- These lines expose the exact fixture keys to the executable policy comparator.
#eval (old.generation, old.provider, old.requiredContract, old.imports)
#eval (current.generation, current.provider, current.requiredContract, current.imports)

end AuthorityFixture
