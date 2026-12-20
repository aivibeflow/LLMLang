function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_2660eba2983f4924ea2b03a826dbc812cdf89cd393fa19e7cf7f5a759f88c14f(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 < 0)) {
    result_value := 0;
    return;
  } else {
  }
  result_value := 1;
  return;
  assert false;
}

procedure required_body_function_2660eba2983f4924ea2b03a826dbc812cdf89cd393fa19e7cf7f5a759f88c14f(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));

procedure refinement_function_2660eba2983f4924ea2b03a826dbc812cdf89cd393fa19e7cf7f5a759f88c14f(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-2) <= arg_0) && (arg_0 <= 4)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
}

procedure body_function_63826c8d92d5e7413fdb5ca89d78a9ebe904e834387afe37f5c0b7e006768712(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 < 0)) {
    result_value := 0;
    return;
  } else {
  }
  if ((arg_0 > 2)) {
    result_value := 0;
    return;
  } else {
  }
  result_value := 1;
  return;
  assert false;
}

procedure required_body_function_63826c8d92d5e7413fdb5ca89d78a9ebe904e834387afe37f5c0b7e006768712(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));

procedure refinement_function_63826c8d92d5e7413fdb5ca89d78a9ebe904e834387afe37f5c0b7e006768712(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-2) <= arg_0) && (arg_0 <= 4)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
}

procedure body_function_fa8997f428eae84b4aa66fc262cb6e17dfd24c2c2c16e5a53c5ec9fb9e56fd16(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 0)) {
    result_value := 1;
    return;
  } else {
  }
  if ((arg_0 == 1)) {
    result_value := 1;
    return;
  } else {
  }
  if ((arg_0 == 2)) {
    result_value := 1;
    return;
  } else {
  }
  result_value := 0;
  return;
  assert false;
}

procedure required_body_function_fa8997f428eae84b4aa66fc262cb6e17dfd24c2c2c16e5a53c5ec9fb9e56fd16(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));

procedure refinement_function_fa8997f428eae84b4aa66fc262cb6e17dfd24c2c2c16e5a53c5ec9fb9e56fd16(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 4)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-2) <= arg_0) && (arg_0 <= 4)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((((arg_0 == 0) || (arg_0 == 1) || (arg_0 == 2)) && (result_value == 1)) || (((arg_0 < 0) || (arg_0 > 2)) && (result_value == 0))))));
}
