function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure required_body_interface_6724ffb68bca0c4d032dd42639a3137ef3a769e44eb5a058e9b59ab4968f7357() returns (result_value: int, result_error: int);
  requires true;
  requires true;
  ensures (-2147483648 <= result_value && result_value <= 2147483647);
  ensures ((result_error == 0 && ((result_value >= 0))));

procedure body_portable_caller() returns (result_value: int, result_error: int)
  requires true;
  requires true;
  ensures (-2147483648 <= result_value && result_value <= 2147483647);
  ensures ((result_error == 0 && ((result_value >= 0))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  assert {:msg "callee public precondition: interface_6724ffb68bca0c4d032dd42639a3137ef3a769e44eb5a058e9b59ab4968f7357"} true;
  call tmp_0, tmp_1 := required_body_interface_6724ffb68bca0c4d032dd42639a3137ef3a769e44eb5a058e9b59ab4968f7357();
  if (tmp_1 != 0) { result_error := tmp_1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_portable_caller() returns (result_value: int, result_error: int);
  requires true;
  requires true;
  ensures (-2147483648 <= result_value && result_value <= 2147483647);
  ensures ((result_error == 0 && ((result_value >= 0))));

procedure refinement_portable_caller()
  requires true;
  requires true;
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} true;
  havoc result_value, result_error;
  assume (-2147483648 <= result_value && result_value <= 2147483647);
  assume ((result_error == 0 && ((result_value >= 0))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value >= 0))));
}
