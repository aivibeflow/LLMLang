function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_3fd1df685cac0beff42cf9334e6a8378208140dc662d847d1f85b609735429fc(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 0)) && ((arg_0 != (-10)) || (result_value == (-1))) && ((arg_0 != (-2)) || (result_value == 0)) && ((arg_0 != (-3)) || (result_value == 0)) && ((arg_0 != (-4)) || (result_value == 0)) && ((arg_0 != (-5)) || (result_value == 0)) && ((arg_0 != (-6)) || (result_value == 0)) && ((arg_0 != (-7)) || (result_value == 0)) && ((arg_0 != (-8)) || (result_value == (-1))) && ((arg_0 != (-9)) || (result_value == (-1))) && ((arg_0 != 0) || (result_value == 0)) && ((arg_0 != 1) || (result_value == 0)) && ((arg_0 != 10) || (result_value == 2)) && ((arg_0 != 2) || (result_value == 1)) && ((arg_0 != 3) || (result_value == 1)) && ((arg_0 != 4) || (result_value == 1)) && ((arg_0 != 5) || (result_value == 1)) && ((arg_0 != 6) || (result_value == 1)) && ((arg_0 != 7) || (result_value == 2)) && ((arg_0 != 8) || (result_value == 2)) && ((arg_0 != 9) || (result_value == 2)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := tmp_0;
  if (5 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, 5);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure required_body_function_3fd1df685cac0beff42cf9334e6a8378208140dc662d847d1f85b609735429fc(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 0)) && ((arg_0 != (-10)) || (result_value == (-1))) && ((arg_0 != (-2)) || (result_value == 0)) && ((arg_0 != (-3)) || (result_value == 0)) && ((arg_0 != (-4)) || (result_value == 0)) && ((arg_0 != (-5)) || (result_value == 0)) && ((arg_0 != (-6)) || (result_value == 0)) && ((arg_0 != (-7)) || (result_value == 0)) && ((arg_0 != (-8)) || (result_value == (-1))) && ((arg_0 != (-9)) || (result_value == (-1))) && ((arg_0 != 0) || (result_value == 0)) && ((arg_0 != 1) || (result_value == 0)) && ((arg_0 != 10) || (result_value == 2)) && ((arg_0 != 2) || (result_value == 1)) && ((arg_0 != 3) || (result_value == 1)) && ((arg_0 != 4) || (result_value == 1)) && ((arg_0 != 5) || (result_value == 1)) && ((arg_0 != 6) || (result_value == 1)) && ((arg_0 != 7) || (result_value == 2)) && ((arg_0 != 8) || (result_value == 2)) && ((arg_0 != 9) || (result_value == 2)))));

procedure refinement_function_3fd1df685cac0beff42cf9334e6a8378208140dc662d847d1f85b609735429fc(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-10) <= arg_0) && (arg_0 <= 10)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 0)) && ((arg_0 != (-10)) || (result_value == (-1))) && ((arg_0 != (-2)) || (result_value == 0)) && ((arg_0 != (-3)) || (result_value == 0)) && ((arg_0 != (-4)) || (result_value == 0)) && ((arg_0 != (-5)) || (result_value == 0)) && ((arg_0 != (-6)) || (result_value == 0)) && ((arg_0 != (-7)) || (result_value == 0)) && ((arg_0 != (-8)) || (result_value == (-1))) && ((arg_0 != (-9)) || (result_value == (-1))) && ((arg_0 != 0) || (result_value == 0)) && ((arg_0 != 1) || (result_value == 0)) && ((arg_0 != 10) || (result_value == 2)) && ((arg_0 != 2) || (result_value == 1)) && ((arg_0 != 3) || (result_value == 1)) && ((arg_0 != 4) || (result_value == 1)) && ((arg_0 != 5) || (result_value == 1)) && ((arg_0 != 6) || (result_value == 1)) && ((arg_0 != 7) || (result_value == 2)) && ((arg_0 != 8) || (result_value == 2)) && ((arg_0 != 9) || (result_value == 2)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 0)) && ((arg_0 != (-10)) || (result_value == (-1))) && ((arg_0 != (-2)) || (result_value == 0)) && ((arg_0 != (-3)) || (result_value == 0)) && ((arg_0 != (-4)) || (result_value == 0)) && ((arg_0 != (-5)) || (result_value == 0)) && ((arg_0 != (-6)) || (result_value == 0)) && ((arg_0 != (-7)) || (result_value == 0)) && ((arg_0 != (-8)) || (result_value == (-1))) && ((arg_0 != (-9)) || (result_value == (-1))) && ((arg_0 != 0) || (result_value == 0)) && ((arg_0 != 1) || (result_value == 0)) && ((arg_0 != 10) || (result_value == 2)) && ((arg_0 != 2) || (result_value == 1)) && ((arg_0 != 3) || (result_value == 1)) && ((arg_0 != 4) || (result_value == 1)) && ((arg_0 != 5) || (result_value == 1)) && ((arg_0 != 6) || (result_value == 1)) && ((arg_0 != 7) || (result_value == 2)) && ((arg_0 != 8) || (result_value == 2)) && ((arg_0 != 9) || (result_value == 2)))));
}
