function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_b0bd16d963100431dea89befad30abdf143096d4e5041dfb48f9195a14b0cafd(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)))));
{
  result_value := 0;
  result_error := 0;
  result_value := arg_0;
  return;
  assert false;
}

procedure required_body_function_b0bd16d963100431dea89befad30abdf143096d4e5041dfb48f9195a14b0cafd(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)))));

procedure refinement_function_b0bd16d963100431dea89befad30abdf143096d4e5041dfb48f9195a14b0cafd(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)))));
}
