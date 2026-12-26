-- Observable values are expressions over the same original n.
-- The three flags are n = MIN, n < 0, divisor = 0, in that order.
set_option maxRecDepth 4096
set_option maxHeartbeats 4000000
inductive Value where
  | previous | original | zero | overflow | division | invalid
  deriving DecidableEq, Repr
open Value

inductive Step where
  | sub | divide | negative (v : Value) | ratio
open Step

def source (m neg z : Bool) : List Step → Value
  | [] => invalid
  | sub :: rest => if m then overflow else source m neg z rest
  | divide :: rest => if z then division else source m neg z rest
  | negative v :: rest => if neg then v else source m neg z rest
  | ratio :: _ => zero

-- Exact grammar of the four admitted scalar bodies only.
def steps (s : String) : List Step :=
  if s == "{ let previous = n - 1; let ratio = 0 / divisor; if n < 0 { return previous; } return ratio; }"
    then [sub, divide, negative previous, ratio]
  else if s == "{ let ratio = 0 / divisor; let previous = n - 1; if n < 0 { return previous; } return ratio; }"
    then [divide, sub, negative previous, ratio]
  else if s == "{ let previous = n - 1; if n < 0 { return previous; } let ratio = 0 / divisor; return ratio; }"
    then [sub, negative previous, divide, ratio]
  else if s == "{ let previous = n - 1; let ratio = 0 / divisor; if n < 0 { return n; } return ratio; }"
    then [sub, divide, negative original, ratio]
  else []

-- Narrow sret machine. Consecutive producer/branch instructions are fused.
-- cl is the eventual tag, err and ok denote stores at offsets 1 and 8.
abbrev Bytes := List Nat
def run (code : Bytes) (m neg z : Bool) : Nat → Nat → Nat → Value → Value → Value → Value
  | 0, _, _, _, _, _ => invalid
  | fuel+1, pc, cl, err, ok, rcx =>
    match code.drop pc with
    | 0x48::0x89::0xf8::_ =>
      if pc == 0 then run code m neg z fuel 3 cl err ok rcx else invalid
    | 0x48::0x89::0xf1::0x48::op::modrm::j::d::_ =>
      -- mov rcx,rsi then dec or neg. Both set OF exactly at MIN.
      if ((op == 0xff && modrm == 0xc9) || (op == 0xf7 && modrm == 0xd9)) && (j == 0x70 || j == 0x71) then
        run code m neg z fuel (pc+8+(if m == (j == 0x70) then d else 0)) 2 err ok (if op == 0xff then previous else invalid)
      else invalid
    | 0x48::0x85::0xd2::0x74::d::_ =>
      run code m neg z fuel (pc+5+(if z then d else 0)) cl err ok rcx
    | 0x48::0x85::0xf6::0x78::d::_ =>
      run code m neg z fuel (pc+5+(if neg then d else 0)) cl err ok rcx
    | 0xeb::d::_ =>
      run code m neg z fuel (if d < 128 then pc+2+d else pc+2+d-256) cl err ok rcx
    | 0x48::0xc7::0x40::8::0::0::0::0::_ =>
      run code m neg z fuel (pc+8) cl err zero rcx
    | 0x48::0x89::0x48::8::_ => run code m neg z fuel (pc+4) cl err rcx rcx
    | 0x48::0x89::0x70::8::_ => run code m neg z fuel (pc+4) cl err original rcx
    | 0xc6::0x40::1::e::_ =>
      run code m neg z fuel (pc+4) cl (if e == 0 then overflow else if e == 1 then division else invalid) ok rcx
    | 0x31::0xc9::_ => run code m neg z fuel (pc+2) 0 err ok rcx
    | 0xb1::1::_ => run code m neg z fuel (pc+2) 1 err ok rcx
    | 0x88::8::0xc3::_ => if cl == 0 then ok else if cl == 1 then err else invalid
    | _ => invalid

def machine (b : Bytes) (m neg z : Bool) := run b m neg z 20 0 2 invalid invalid invalid

-- Exact two register sequences, packing the result in AX, upper field in AL.
def unpack (ax : Nat) := (ax % 256, (ax / 256) % 256)
def pairMachine (x : Nat) : Bytes → Nat × Nat
  | [0x89,0xf8,0x24,mask,0x40,0xc0,0xef,4,0x0f,0xb6,0xc8,0xc1,0xe1,8,
      0x40,0x0f,0xb6,0xc7,9,0xc8,0xc3] =>
    unpack ((x >>> 4) ||| ((x &&& mask) <<< 8))
  | [0x89,0xf8,0xc0,0xe8,4,0x0f,0xb6,0xc0,0xc1,0xe0,8,0x83,0xe7,15,9,0xf8,0xc3] =>
    unpack (((x >>> 4) <<< 8) ||| (x &&& 15))
  | _ => (256,256)

def pairSource (x : Nat) (s : String) : Nat × Nat :=
  let q := x / 16
  let r := x - q * 16
  let head := "{ Record_1742f4144dc31ef717dc0a2be01525cf54fc4d3273df609ccaed338400f9a2d9 { "
  if s == head ++ "upper : x / 16u8 , lower : x - (x / 16u8) * 16u8 } }" then (q,r)
  else if s == head ++ "lower : x - (x / 16u8) * 16u8 , upper : x / 16u8 } }" then (q,r)
  else if s == head ++ "upper : x - (x / 16u8) * 16u8 , lower : x / 16u8 } }" then (r,q)
  else (257,257)

-- Range obligations for folding the checked source and interpreting OF.
theorem signedRange (n : Int) (lo : -(2^63) ≤ n) (hi : n < 2^63) :
    ((n - 1 < -(2^63) ∨ 2^63 ≤ n - 1) ↔ n = -(2^63)) ∧
    ((-n < -(2^63) ∨ 2^63 ≤ -n) ↔ n = -(2^63)) := by omega
#print axioms signedRange

theorem ratioRange (d : Int) (_nz : d ≠ 0) : (0 : Int) / d = 0 := by simp
#print axioms ratioRange

theorem unsignedRange (x : Nat) (bound : x < 256) :
    x / 16 < 16 ∧ x / 16 * 16 ≤ x ∧ x - x / 16 * 16 < 16 := by omega
#print axioms unsignedRange
