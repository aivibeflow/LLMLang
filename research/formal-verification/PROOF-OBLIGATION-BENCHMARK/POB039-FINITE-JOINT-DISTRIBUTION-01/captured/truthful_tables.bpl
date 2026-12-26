function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_56376894e23da292e758a1d764486f0b91e4a92beab6668eca60fdf39fd2bffb(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 < 2) && (result_value == 0)) || ((arg_0 >= 2) && (result_value == 3))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 < 2)) {
    result_value := 0;
    return;
  } else {
  }
  result_value := 3;
  return;
  assert false;
}

procedure required_body_function_56376894e23da292e758a1d764486f0b91e4a92beab6668eca60fdf39fd2bffb(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 < 2) && (result_value == 0)) || ((arg_0 >= 2) && (result_value == 3))))));

procedure refinement_function_56376894e23da292e758a1d764486f0b91e4a92beab6668eca60fdf39fd2bffb(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 < 2) && (result_value == 0)) || ((arg_0 >= 2) && (result_value == 3))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 < 2) && (result_value == 0)) || ((arg_0 >= 2) && (result_value == 3))))));
}

procedure body_function_686f52d81ec4a1aecc0f0e2ed98bbdac7ead5ba446f4e7d3b80615b6a578c9f2(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 > 0) && (result_value == 1))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 0)) {
    result_value := 0;
    return;
  } else {
  }
  result_value := 1;
  return;
  assert false;
}

procedure required_body_function_686f52d81ec4a1aecc0f0e2ed98bbdac7ead5ba446f4e7d3b80615b6a578c9f2(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 > 0) && (result_value == 1))))));

procedure refinement_function_686f52d81ec4a1aecc0f0e2ed98bbdac7ead5ba446f4e7d3b80615b6a578c9f2(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 > 0) && (result_value == 1))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 > 0) && (result_value == 1))))));
}

procedure body_function_88b3712633c3001ef6c08fc0d4a7aa9bcc675b53078d49e249ec68b5e3f63bd2(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == arg_0))));
{
  result_value := 0;
  result_error := 0;
  result_value := arg_0;
  return;
  assert false;
}

procedure required_body_function_88b3712633c3001ef6c08fc0d4a7aa9bcc675b53078d49e249ec68b5e3f63bd2(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == arg_0))));

procedure refinement_function_88b3712633c3001ef6c08fc0d4a7aa9bcc675b53078d49e249ec68b5e3f63bd2(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == arg_0))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == arg_0))));
}

procedure body_function_afeee1fa1215aa33a4dcd3e5c2a7af5c8141dae2604693ad2a44f1a93bd44f8c(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 > 0) && (result_value == 1))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 >= 2)) {
    result_value := 1;
    return;
  } else {
  }
  if ((arg_0 == 1)) {
    result_value := 1;
    return;
  } else {
  }
  result_value := 0;
  return;
  assert false;
}

procedure required_body_function_afeee1fa1215aa33a4dcd3e5c2a7af5c8141dae2604693ad2a44f1a93bd44f8c(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 > 0) && (result_value == 1))))));

procedure refinement_function_afeee1fa1215aa33a4dcd3e5c2a7af5c8141dae2604693ad2a44f1a93bd44f8c(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 > 0) && (result_value == 1))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 > 0) && (result_value == 1))))));
}

procedure body_function_df8ca19df4fd05a864ea560eea188ad2a35571a926115238fdab9892c4c3e5d8(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 < 2) && (result_value == 0)) || ((arg_0 >= 2) && (result_value == 1))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 < 2)) {
    result_value := 0;
    return;
  } else {
  }
  result_value := 1;
  return;
  assert false;
}

procedure required_body_function_df8ca19df4fd05a864ea560eea188ad2a35571a926115238fdab9892c4c3e5d8(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 < 2) && (result_value == 0)) || ((arg_0 >= 2) && (result_value == 1))))));

procedure refinement_function_df8ca19df4fd05a864ea560eea188ad2a35571a926115238fdab9892c4c3e5d8(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 < 2) && (result_value == 0)) || ((arg_0 >= 2) && (result_value == 1))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 < 2) && (result_value == 0)) || ((arg_0 >= 2) && (result_value == 1))))));
}
