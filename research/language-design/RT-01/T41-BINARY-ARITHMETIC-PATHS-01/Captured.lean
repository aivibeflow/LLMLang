import BinaryFlags

open T41Binary

def captured : List (Nat × Nat × Nat × Cond × Nat) := [
  (3, 116, 93, .e, 98),
  (35, 121, 14, .ns, 51),
  (49, 124, 46, .l, 97),
  (54, 112, 45, .o, 101),
  (59, 116, 37, .e, 98),
  (95, 117, 191, .ne, 32),
  (3, 116, 92, .e, 97),
  (35, 121, 14, .ns, 51),
  (49, 124, 46, .l, 97),
  (54, 112, 44, .o, 100),
  (59, 116, 38, .e, 99),
  (95, 117, 191, .ne, 32),
  (3, 116, 94, .e, 99),
  (35, 121, 14, .ns, 51),
  (49, 124, 47, .l, 98),
  (54, 112, 46, .o, 102),
  (59, 116, 38, .e, 99),
  (96, 117, 190, .ne, 32)
]

theorem captured_exact : captured.all (fun (pc, op, byte, kind, target) =>
  decodeBranch pc op byte == some (kind, target)) = true := by decide

def capturedSets : List (Nat × Nat × Nat × Nat × Nat) := [
  (65, 15, 159, 194, 10),
  (65, 15, 159, 195, 11),
  (65, 15, 159, 193, 9),
  (65, 15, 159, 194, 10),
  (65, 15, 159, 193, 9),
  (65, 15, 159, 194, 10)
]

theorem set_bytes_exact : capturedSets.all (fun (rex, escape, cond, mode, dest) =>
  decodeSetGreater rex escape cond mode == some dest) = true := by decide

theorem changed_set_not_admitted : decodeSetGreater 65 15 157 194 = none := by decide

#print axioms captured_exact
#print axioms set_bytes_exact
#print axioms changed_set_not_admitted
