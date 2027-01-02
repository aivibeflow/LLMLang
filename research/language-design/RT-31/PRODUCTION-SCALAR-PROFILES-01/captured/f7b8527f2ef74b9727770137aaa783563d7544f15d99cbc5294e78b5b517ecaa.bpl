function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_7f16b970c3cae3b3bc35e570174f952a325c9891d64e47dec175fdb261c02839(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 2)) && ((arg_0 != (-10)) || (result_value == 11)) && ((arg_0 != (-2)) || (result_value == 3)) && ((arg_0 != (-3)) || (result_value == 4)) && ((arg_0 != (-4)) || (result_value == 5)) && ((arg_0 != (-5)) || (result_value == 6)) && ((arg_0 != (-6)) || (result_value == 7)) && ((arg_0 != (-7)) || (result_value == 8)) && ((arg_0 != (-8)) || (result_value == 9)) && ((arg_0 != (-9)) || (result_value == 10)) && ((arg_0 != 0) || (result_value == 2)) && ((arg_0 != 1) || (result_value == 3)) && ((arg_0 != 10) || (result_value == 12)) && ((arg_0 != 2) || (result_value == 4)) && ((arg_0 != 3) || (result_value == 5)) && ((arg_0 != 4) || (result_value == 6)) && ((arg_0 != 5) || (result_value == 7)) && ((arg_0 != 6) || (result_value == 8)) && ((arg_0 != 7) || (result_value == 9)) && ((arg_0 != 8) || (result_value == 10)) && ((arg_0 != 9) || (result_value == 11)))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 <= 0)) {
    tmp_0 := (1 - arg_0);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (arg_0 + 2);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_7f16b970c3cae3b3bc35e570174f952a325c9891d64e47dec175fdb261c02839(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 2)) && ((arg_0 != (-10)) || (result_value == 11)) && ((arg_0 != (-2)) || (result_value == 3)) && ((arg_0 != (-3)) || (result_value == 4)) && ((arg_0 != (-4)) || (result_value == 5)) && ((arg_0 != (-5)) || (result_value == 6)) && ((arg_0 != (-6)) || (result_value == 7)) && ((arg_0 != (-7)) || (result_value == 8)) && ((arg_0 != (-8)) || (result_value == 9)) && ((arg_0 != (-9)) || (result_value == 10)) && ((arg_0 != 0) || (result_value == 2)) && ((arg_0 != 1) || (result_value == 3)) && ((arg_0 != 10) || (result_value == 12)) && ((arg_0 != 2) || (result_value == 4)) && ((arg_0 != 3) || (result_value == 5)) && ((arg_0 != 4) || (result_value == 6)) && ((arg_0 != 5) || (result_value == 7)) && ((arg_0 != 6) || (result_value == 8)) && ((arg_0 != 7) || (result_value == 9)) && ((arg_0 != 8) || (result_value == 10)) && ((arg_0 != 9) || (result_value == 11)))));

procedure refinement_function_7f16b970c3cae3b3bc35e570174f952a325c9891d64e47dec175fdb261c02839(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-10) <= arg_0) && (arg_0 <= 10)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 2)) && ((arg_0 != (-10)) || (result_value == 11)) && ((arg_0 != (-2)) || (result_value == 3)) && ((arg_0 != (-3)) || (result_value == 4)) && ((arg_0 != (-4)) || (result_value == 5)) && ((arg_0 != (-5)) || (result_value == 6)) && ((arg_0 != (-6)) || (result_value == 7)) && ((arg_0 != (-7)) || (result_value == 8)) && ((arg_0 != (-8)) || (result_value == 9)) && ((arg_0 != (-9)) || (result_value == 10)) && ((arg_0 != 0) || (result_value == 2)) && ((arg_0 != 1) || (result_value == 3)) && ((arg_0 != 10) || (result_value == 12)) && ((arg_0 != 2) || (result_value == 4)) && ((arg_0 != 3) || (result_value == 5)) && ((arg_0 != 4) || (result_value == 6)) && ((arg_0 != 5) || (result_value == 7)) && ((arg_0 != 6) || (result_value == 8)) && ((arg_0 != 7) || (result_value == 9)) && ((arg_0 != 8) || (result_value == 10)) && ((arg_0 != 9) || (result_value == 11)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 2)) && ((arg_0 != (-10)) || (result_value == 11)) && ((arg_0 != (-2)) || (result_value == 3)) && ((arg_0 != (-3)) || (result_value == 4)) && ((arg_0 != (-4)) || (result_value == 5)) && ((arg_0 != (-5)) || (result_value == 6)) && ((arg_0 != (-6)) || (result_value == 7)) && ((arg_0 != (-7)) || (result_value == 8)) && ((arg_0 != (-8)) || (result_value == 9)) && ((arg_0 != (-9)) || (result_value == 10)) && ((arg_0 != 0) || (result_value == 2)) && ((arg_0 != 1) || (result_value == 3)) && ((arg_0 != 10) || (result_value == 12)) && ((arg_0 != 2) || (result_value == 4)) && ((arg_0 != 3) || (result_value == 5)) && ((arg_0 != 4) || (result_value == 6)) && ((arg_0 != 5) || (result_value == 7)) && ((arg_0 != 6) || (result_value == 8)) && ((arg_0 != 7) || (result_value == 9)) && ((arg_0 != 8) || (result_value == 10)) && ((arg_0 != 9) || (result_value == 11)))));
}
