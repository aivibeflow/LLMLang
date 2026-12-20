function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_acb20dd2989165e6932216257a14fbdb6cfb8204aee8e4be233d6262889f192b(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-7) <= arg_0) && (arg_0 <= 7)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 - 1) <= (result_value + result_value)) && ((result_value + result_value) <= (arg_0 + 1)) && (((result_value + result_value) == arg_0) || (result_value == (-4)) || (result_value == (-2)) || (result_value == 0) || (result_value == 2) || (result_value == 4))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  var tmp_6: int;
  var tmp_7: int;
  var tmp_8: int;
  var tmp_9: int;
  var tmp_10: int;
  result_value := 0;
  result_error := 0;
  if (2 == 0) { result_error := 2; return; }
  tmp_0 := quotient(arg_0, 2);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := tmp_0;
  tmp_2 := (tmp_1 + tmp_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_0 - tmp_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_4 := tmp_3;
  if ((tmp_4 == 0)) {
    result_value := tmp_1;
    return;
  } else {
  }
  if (2 == 0) { result_error := 2; return; }
  tmp_5 := quotient(tmp_1, 2);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := tmp_5;
  tmp_7 := (tmp_6 + tmp_6);
  if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_8 := (tmp_1 - tmp_7);
  if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_8 == 0)) {
    result_value := tmp_1;
    return;
  } else {
  }
  if ((arg_0 < 0)) {
    tmp_9 := (tmp_1 - 1);
    if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_9;
    return;
  } else {
    tmp_10 := (tmp_1 + 1);
    if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_10;
    return;
  }
  assert false;
}

procedure required_body_function_acb20dd2989165e6932216257a14fbdb6cfb8204aee8e4be233d6262889f192b(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-7) <= arg_0) && (arg_0 <= 7)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 - 1) <= (result_value + result_value)) && ((result_value + result_value) <= (arg_0 + 1)) && (((result_value + result_value) == arg_0) || (result_value == (-4)) || (result_value == (-2)) || (result_value == 0) || (result_value == 2) || (result_value == 4))))));

procedure refinement_function_acb20dd2989165e6932216257a14fbdb6cfb8204aee8e4be233d6262889f192b(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-7) <= arg_0) && (arg_0 <= 7)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-7) <= arg_0) && (arg_0 <= 7)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 - 1) <= (result_value + result_value)) && ((result_value + result_value) <= (arg_0 + 1)) && (((result_value + result_value) == arg_0) || (result_value == (-4)) || (result_value == (-2)) || (result_value == 0) || (result_value == 2) || (result_value == 4))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 - 1) <= (result_value + result_value)) && ((result_value + result_value) <= (arg_0 + 1)) && (((result_value + result_value) == arg_0) || (result_value == (-4)) || (result_value == (-2)) || (result_value == 0) || (result_value == 2) || (result_value == 4))))));
}
