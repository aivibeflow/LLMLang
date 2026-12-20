function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_816722f599b9ad49a512b758af3966612ccc6494846dc51da07ed37fb58a0706(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-9) <= arg_0) && (arg_0 <= 9)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 < 0) && ((3 * result_value) >= arg_0) && (((3 * result_value) - 3) < arg_0)) || ((arg_0 >= 0) && ((3 * result_value) <= arg_0) && (arg_0 < ((3 * result_value) + 3)))))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if (3 == 0) { result_error := 2; return; }
  tmp_1 := quotient(tmp_0, 3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_816722f599b9ad49a512b758af3966612ccc6494846dc51da07ed37fb58a0706(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-9) <= arg_0) && (arg_0 <= 9)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 < 0) && ((3 * result_value) >= arg_0) && (((3 * result_value) - 3) < arg_0)) || ((arg_0 >= 0) && ((3 * result_value) <= arg_0) && (arg_0 < ((3 * result_value) + 3)))))));

procedure refinement_function_816722f599b9ad49a512b758af3966612ccc6494846dc51da07ed37fb58a0706(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-9) <= arg_0) && (arg_0 <= 9)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-9) <= arg_0) && (arg_0 <= 9)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 < 0) && ((3 * result_value) >= arg_0) && (((3 * result_value) - 3) < arg_0)) || ((arg_0 >= 0) && ((3 * result_value) <= arg_0) && (arg_0 < ((3 * result_value) + 3)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 < 0) && ((3 * result_value) >= arg_0) && (((3 * result_value) - 3) < arg_0)) || ((arg_0 >= 0) && ((3 * result_value) <= arg_0) && (arg_0 < ((3 * result_value) + 3)))))));
}
