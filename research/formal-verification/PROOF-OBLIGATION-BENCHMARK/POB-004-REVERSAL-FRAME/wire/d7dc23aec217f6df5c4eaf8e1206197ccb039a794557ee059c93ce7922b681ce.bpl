function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_85e82fdbed71399b99756cc3b684bece817a70cdadecc25fc49077f0060e1a19(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires ((((-1) <= arg_3) && (arg_3 <= 1)) && (((-1) <= arg_4) && (arg_4 <= 1)) && (((-1) <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= arg_2)) && (arg_2 <= arg_0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_1 != 0) || (arg_2 != 0) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 1) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 2) || (result_value == (((((arg_4 + 1) * 9) + ((arg_3 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 3) || (result_value == (((((arg_5 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_3) + 1))) && ((arg_1 != 1) || (arg_2 != 1) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 1) || (arg_2 != 2) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 1) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_5 + 1) * 3)) + arg_4) + 1))) && ((arg_1 != 2) || (arg_2 != 2) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 2) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 3) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))))));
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
  var tmp_11: int;
  var tmp_12: int;
  var tmp_13: int;
  var tmp_14: int;
  var tmp_15: int;
  var tmp_16: int;
  var tmp_17: int;
  var tmp_18: int;
  var tmp_19: int;
  var tmp_20: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 2)) {
    tmp_0 := (arg_4 + 1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 * 9);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_2 := (arg_3 + 1);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_3 := (tmp_2 * 3);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_4 := (tmp_1 + tmp_3);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_5 := (tmp_4 + arg_5);
    if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_6 := (tmp_5 + 1);
    if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_6;
    return;
  } else {
  }
  if ((arg_0 == 3)) {
    tmp_7 := (arg_5 + 1);
    if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_8 := (tmp_7 * 9);
    if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_9 := (arg_4 + 1);
    if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_10 := (tmp_9 * 3);
    if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_11 := (tmp_8 + tmp_10);
    if (!(-9223372036854775808 <= tmp_11 && tmp_11 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_12 := (tmp_11 + arg_3);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_13 := (tmp_12 + 1);
    if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_13;
    return;
  } else {
  }
  tmp_14 := (arg_3 + 1);
  if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_15 := (tmp_14 * 9);
  if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_16 := (arg_4 + 1);
  if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_17 := (tmp_16 * 3);
  if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_18 := (tmp_15 + tmp_17);
  if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_19 := (tmp_18 + arg_5);
  if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_20 := (tmp_19 + 1);
  if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_20;
  return;
  assert false;
}

procedure required_body_function_85e82fdbed71399b99756cc3b684bece817a70cdadecc25fc49077f0060e1a19(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires ((((-1) <= arg_3) && (arg_3 <= 1)) && (((-1) <= arg_4) && (arg_4 <= 1)) && (((-1) <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= arg_2)) && (arg_2 <= arg_0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_1 != 0) || (arg_2 != 0) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 1) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 2) || (result_value == (((((arg_4 + 1) * 9) + ((arg_3 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 3) || (result_value == (((((arg_5 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_3) + 1))) && ((arg_1 != 1) || (arg_2 != 1) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 1) || (arg_2 != 2) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 1) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_5 + 1) * 3)) + arg_4) + 1))) && ((arg_1 != 2) || (arg_2 != 2) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 2) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 3) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))))));

procedure refinement_function_85e82fdbed71399b99756cc3b684bece817a70cdadecc25fc49077f0060e1a19(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires ((((-1) <= arg_3) && (arg_3 <= 1)) && (((-1) <= arg_4) && (arg_4 <= 1)) && (((-1) <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= arg_2)) && (arg_2 <= arg_0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-1) <= arg_3) && (arg_3 <= 1)) && (((-1) <= arg_4) && (arg_4 <= 1)) && (((-1) <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= arg_2)) && (arg_2 <= arg_0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_1 != 0) || (arg_2 != 0) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 1) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 2) || (result_value == (((((arg_4 + 1) * 9) + ((arg_3 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 3) || (result_value == (((((arg_5 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_3) + 1))) && ((arg_1 != 1) || (arg_2 != 1) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 1) || (arg_2 != 2) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 1) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_5 + 1) * 3)) + arg_4) + 1))) && ((arg_1 != 2) || (arg_2 != 2) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 2) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 3) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_1 != 0) || (arg_2 != 0) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 1) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 2) || (result_value == (((((arg_4 + 1) * 9) + ((arg_3 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 0) || (arg_2 != 3) || (result_value == (((((arg_5 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_3) + 1))) && ((arg_1 != 1) || (arg_2 != 1) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 1) || (arg_2 != 2) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 1) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_5 + 1) * 3)) + arg_4) + 1))) && ((arg_1 != 2) || (arg_2 != 2) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 2) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))) && ((arg_1 != 3) || (arg_2 != 3) || (result_value == (((((arg_3 + 1) * 9) + ((arg_4 + 1) * 3)) + arg_5) + 1))))));
}
