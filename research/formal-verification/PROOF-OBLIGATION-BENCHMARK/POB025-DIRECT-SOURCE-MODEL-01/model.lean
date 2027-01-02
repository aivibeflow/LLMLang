import Std

abbrev Index := Int → Int → Int

def admitted (bytes : List UInt8) (request : Int) : Prop :=
  bytes.length ≤ 3 ∧ 0 ≤ request ∧ request < (bytes.length : Int)

def bounded (bytes : List UInt8) (index : Int) : Prop :=
  0 ≤ index ∧ index < (bytes.length : Int)

instance (bytes : List UInt8) (request : Int) : Decidable (admitted bytes request) :=
  inferInstanceAs (Decidable (_ ∧ _ ∧ _))

instance (bytes : List UInt8) (index : Int) : Decidable (bounded bytes index) :=
  inferInstanceAs (Decidable (_ ∧ _))

-- There is no modeled load at either sentinel return.
structure Observation (bytes : List UInt8) where
  actual : Option (Fin bytes.length)
  slot : Nat
  byte : UInt8

def observe (select : Index) (bytes : List UInt8) (request : Int) : Observation bytes :=
  if admitted bytes request then
    let candidate := select bytes.length request
    if checked : bounded bytes candidate then
      have within : candidate.toNat < bytes.length := by
        unfold bounded at checked
        omega
      ⟨some ⟨candidate.toNat, within⟩, candidate.toNat, bytes[candidate.toNat]⟩
    else ⟨none, 254, 0⟩
  else ⟨none, 255, 0⟩

theorem physical_safe (select : Index) (bytes : List UInt8) (request : Int)
    (slot : Fin bytes.length) (_ : (observe select bytes request).actual = some slot) :
    slot.val < bytes.length := slot.isLt

theorem reached_cast_exact (bytes : List UInt8) (request index : Int)
    (entered : admitted bytes request) (guarded : bounded bytes index) :
    (index.toNat : Int) = index ∧ index.toNat < 256 := by
  unfold admitted at entered
  unfold bounded at guarded
  omega

def requestedResult (bytes : List UInt8) (request : Int) (entered : admitted bytes request) :
    Observation bytes :=
  have inside : request.toNat < bytes.length := by
    unfold admitted at entered
    omega
  ⟨some ⟨request.toNat, inside⟩, request.toNat, bytes[request.toNat]⟩
