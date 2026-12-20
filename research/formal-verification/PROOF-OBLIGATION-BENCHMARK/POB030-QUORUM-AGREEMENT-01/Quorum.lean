/- Independent Boolean model of a three-voter quorum with fixed identities. -/
def countVotes (a b c : Bool) : Nat :=
  a.toNat + b.toNat + c.toNat

def majorityByPairs (a b c : Bool) : Bool :=
  (a && b) || (a && c) || (b && c)

def nonEquivocating (a b c u v w : Bool) : Bool :=
  !(a && u) && !(b && v) && !(c && w)

theorem pairs_agree_with_count (a b c : Bool) :
    majorityByPairs a b c = decide (2 ≤ countVotes a b c) := by
  cases a <;> cases b <;> cases c <;> decide

theorem disjoint_majorities_impossible (a b c u v w : Bool) :
    nonEquivocating a b c u v w = true →
      (majorityByPairs a b c && majorityByPairs u v w) = false := by
  cases a <;> cases b <;> cases c <;> cases u <;> cases v <;> cases w <;> decide

theorem one_vote_is_insufficient :
    nonEquivocating false true false false false true = true ∧
      countVotes false true false = 1 ∧ countVotes false false true = 1 := by
  decide

theorem shared_vote_permits_two_majorities :
    nonEquivocating true true false false true true = false ∧
      (majorityByPairs true true false && majorityByPairs false true true) = true := by
  decide

#print axioms pairs_agree_with_count
#print axioms disjoint_majorities_impossible
#print axioms one_vote_is_insufficient
#print axioms shared_vote_permits_two_majorities
