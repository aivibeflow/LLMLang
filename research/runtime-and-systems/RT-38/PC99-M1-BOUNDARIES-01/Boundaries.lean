-- Restricted PC99 projections. All Nat inputs are bounded by the fixture decoder.
structure Reg where
  ip : Nat
  sp : Nat
  cs : Nat
  ss : Nat
  flags : Nat
  cx : Nat
  r11 : Nat
  deriving DecidableEq

inductive Outcome where
  | next (r : Reg)
  | ud | gp | outside
  deriving DecidableEq

def canonical (a : Nat) : Bool :=
  a < 2^47 || (2^64 - 2^47 ≤ a && a < 2^64)

-- Bytes are written in fetch order. Assume 64-bit mode, no CET, RF clear.
def step (opcode star target mask efer bx : Nat) (s : Reg) : Outcome :=
  match opcode with
  | 0x6690 => .next {s with ip := s.ip + 2}
  | 0x4889dc => .next {s with ip := s.ip + 3, sp := bx}
  | 0x0f05 =>
    if !efer.testBit 0 then .ud else
    let k := (star >>> 32) &&& 0xfffc
    .next ⟨target, s.sp, k, k+8, s.flags &&& (0xffffffff ^^^ mask), s.ip+2, s.flags⟩
  | 0x480f07 =>
    if !efer.testBit 0 then .ud else
    if s.cs % 4 != 0 || !canonical s.cx then .gp else
    let u := star >>> 48
    .next {s with ip := s.cx, cs := (u+16) ||| 3, ss := (u+8) ||| 3,
                  flags := (s.r11 &&& 0x3c7fd7) ||| 2}
  | _ => .outside

theorem stackFromCaller (a b c d bx : Nat) (s : Reg) :
    step 0x4889dc a b c d bx s = .next {s with ip := s.ip+3, sp := bx} := rfl

theorem badReturn (star target mask bx : Nat) (s : Reg) (h : canonical s.cx = false) :
    step 0x480f07 star target mask 0x501 bx s = .gp := by
  simp [step, h]

-- List order is increasing address. Only vector 157, stock IST1 and user loop.
def deliver (gate top base size pc : Nat) (u : List Nat) : Option (List Nat × List Nat) :=
  match u with
  | [0x40000a, sp, 43, 51, 0x202] =>
    let start := (top / 16) * 16
    let handler := gate % 65536 + ((gate >>> 48) % 2^48) * 65536
    if (gate >>> 16) % 2^32 != 0x8e010008 || gate >>> 96 != 0 ||
       start < base + 48 || start > base + size || !(pc == 0x40000a || pc == 0x40000c)
    then none else some ([handler+2,start-48,8,0,2], [0,pc,43,0x202,sp,51])
  | _ => none

def iret (opcode cs : Nat) : List Nat → Option (List Nat)
  | [pc,43,0x202,sp,51] =>
    if opcode == 0x48cf && cs == 8 && canonical pc && canonical sp
    then some [pc,sp,43,51,0x202] else none
  | _ => none

-- First stop for a 4 KiB walk. NX without NXE is reserved on present entries.
inductive Access where
  | ok | absent | reserved | protection | outside
  deriving DecidableEq

def access (entries : List Nat) (cr0 cr4 efer flags : Nat)
    (user store fetch : Bool) : Access := Id.run do
  let mut us := true
  let mut rw := true
  let mut xd := false
  let mut level := 4
  for e in entries do
    if !e.testBit 0 then return .absent
    if e.testBit 63 && !efer.testBit 11 then return .reserved
    if level > 1 && e.testBit 7 then return .outside
    us := us && e.testBit 2
    rw := rw && e.testBit 1
    xd := xd || e.testBit 63
    level := level - 1
  if entries.length != 4 then return .outside
  if (user && !us) || (store && !rw && (user || cr0.testBit 16)) ||
     (fetch && xd) || (!user && us &&
       (if fetch then cr4.testBit 20 else cr4.testBit 21 && !flags.testBit 18))
  then return .protection
  return .ok

def slot (pat pte : Nat) : Nat :=
  let index := (pte >>> 3) % 4 + 4 * ((pte >>> 7) % 2)
  (pat >>> (index * 8)) % 8

-- Local cache abstraction, with PCID, global bit and physical frame.
abbrev Cache := List (Nat × Bool × Nat)
def retire (flush : Bool) (pc : Nat) (cache : Cache) : Nat × Cache :=
  (pc+6, if flush then [] else cache)

theorem indistinguishable (pc : Nat) (c : Cache) (h : c ≠ []) :
    (retire true pc c).1 = (retire false pc c).1 ∧
    (retire true pc c).2 ≠ (retire false pc c).2 := by
  exact ⟨rfl, Ne.symm h⟩

-- Each pair is a physical read address and its little-endian value.
def walk (cr3 va : Nat) (reads : List (Nat × Nat)) : Option Nat := Id.run do
  let mut frame := cr3 &&& 0xffffffffff000
  let mut shift := 39
  for (addr, word) in reads do
    if addr != frame + 8 * ((va >>> shift) % 512) then return none
    if !word.testBit 0 then return none
    frame := word &&& 0xffffffffff000
    shift := shift - 9
  if reads.length != 4 then return none
  return some (frame + va % 4096)

def inv (opcode cs kind descriptor pc : Nat) (supported : Bool) (c : Cache) :
    Option (Nat × Cache) :=
  if opcode == 0x660f38821424 && cs == 8 && kind == 2 && descriptor == 0 && supported
  then some (retire true pc c) else none

-- Byte-offset projection of the inert payload in the physical page trace.
-- No interrupts, exceptions, self-modification or instruction-fetch failure.
def idleStep (code : List Nat) (state : Nat × Nat) : Option (Nat × Nat) :=
  let (offset, marker) := state
  match code.drop offset with
  | 0x49 :: 0xbf :: a :: b :: c :: d :: e :: f :: g :: h :: _ =>
    let imm := [a,b,c,d,e,f,g,h].foldr (fun lane acc => lane + 256 * acc) 0
    some (offset + 10, imm)
  | 0xf3 :: 0x90 :: _ => some (offset + 2, marker)
  | 0xeb :: 0xfc :: _ => if offset ≥ 2 then some (offset - 2, marker) else none
  | _ => none

def loopAt (marker : Nat) (s : Nat × Nat) : Prop :=
  s = (10, marker) ∨ s = (12, marker)

def runLoop (code : List Nat) (s : Nat × Nat) : Nat → Option (Nat × Nat)
  | 0 => some s
  | n+1 => (runLoop code s n).bind (idleStep code)

theorem loopClosed (code : List Nat) (m : Nat)
    (pause : idleStep code (10,m) = some (12,m))
    (back : idleStep code (12,m) = some (10,m))
    (n : Nat) : ∃ s, runLoop code (10,m) n = some s ∧ loopAt m s := by
  induction n with
  | zero => exact ⟨_,rfl,Or.inl rfl⟩
  | succ n ih =>
    obtain ⟨s,hs,h⟩ := ih
    rcases h with rfl | rfl
    · exact ⟨_,by rw [runLoop,hs]; exact pause,Or.inr rfl⟩
    · exact ⟨_,by rw [runLoop,hs]; exact back,Or.inl rfl⟩
