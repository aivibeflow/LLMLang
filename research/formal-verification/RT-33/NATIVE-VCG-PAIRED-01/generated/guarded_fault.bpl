function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_24399946523c61c0978246174b041f3656c7974aa8849b1cd37ce7fea6111b8c(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-9223372036854775808) <= arg_0) && (arg_0 <= 9223372036854775806)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 < 0) && (result_value == arg_0)) || ((arg_0 >= 0) && (result_value == (arg_0 + 1)))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 < 1)) {
    result_value := arg_0;
    return;
  } else {
  }
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_24399946523c61c0978246174b041f3656c7974aa8849b1cd37ce7fea6111b8c(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-9223372036854775808) <= arg_0) && (arg_0 <= 9223372036854775806)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 < 0) && (result_value == arg_0)) || ((arg_0 >= 0) && (result_value == (arg_0 + 1)))))));

procedure refinement_function_24399946523c61c0978246174b041f3656c7974aa8849b1cd37ce7fea6111b8c(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-9223372036854775808) <= arg_0) && (arg_0 <= 9223372036854775806)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-9223372036854775808) <= arg_0) && (arg_0 <= 9223372036854775806)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 < 0) && (result_value == arg_0)) || ((arg_0 >= 0) && (result_value == (arg_0 + 1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 < 0) && (result_value == arg_0)) || ((arg_0 >= 0) && (result_value == (arg_0 + 1)))))));
}
