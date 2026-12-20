function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_740c66f2d57054ff2f37e0549d06e7f97053e63256d715b8345134f467c32f35(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == 1))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (1 - arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_740c66f2d57054ff2f37e0549d06e7f97053e63256d715b8345134f467c32f35(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == 1))));

procedure refinement_function_740c66f2d57054ff2f37e0549d06e7f97053e63256d715b8345134f467c32f35(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == 1))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == 1))));
}

procedure domain_public_function_740c66f2d57054ff2f37e0549d06e7f97053e63256d715b8345134f467c32f35(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_740c66f2d57054ff2f37e0549d06e7f97053e63256d715b8345134f467c32f35(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}
