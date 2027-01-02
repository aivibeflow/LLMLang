function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_a7268afdfd7117aef62477b429fea90765823eabb81bc1afce6d89292007726b(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-3) <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));
{
  result_value := 0;
  result_error := 0;
  result_value := arg_0;
  return;
  assert false;
}

procedure required_body_function_a7268afdfd7117aef62477b429fea90765823eabb81bc1afce6d89292007726b(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-3) <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));

procedure refinement_function_a7268afdfd7117aef62477b429fea90765823eabb81bc1afce6d89292007726b(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-3) <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-3) <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 1)))));
}

procedure body_function_f425eccc4c324e0098986250dd9753ccd041fd69236f5c21b903360ecabfb4d4(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-3) <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));
{
  result_value := 0;
  result_error := 0;
  result_value := arg_0;
  return;
  assert false;
}

procedure required_body_function_f425eccc4c324e0098986250dd9753ccd041fd69236f5c21b903360ecabfb4d4(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));

procedure refinement_function_f425eccc4c324e0098986250dd9753ccd041fd69236f5c21b903360ecabfb4d4(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-3) <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 1)))));
}
