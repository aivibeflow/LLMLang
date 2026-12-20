function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_54790dcf1987269ad938ab399eed1e2e4b5520c4cb8276849248e5d6745a053e(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_4) && (arg_4 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((arg_0 + arg_3) <= 1) && ((arg_1 + arg_4) <= 1) && ((arg_2 + arg_5) <= 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((result_value == 0) || (result_value == 1) || (((arg_3 + arg_4) + arg_5) >= 2)) && ((result_value == 0) || (result_value == 2) || (((arg_0 + arg_1) + arg_2) >= 2)) && ((0 <= result_value) && (result_value <= 3)) && (result_value <= 2))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := (tmp_0 + arg_2);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_1 >= 1)) {
    tmp_2 := (arg_3 + arg_4);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_3 := (tmp_2 + arg_5);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    if ((tmp_3 >= 1)) {
      result_value := 3;
      return;
    } else {
    }
    result_value := 1;
    return;
  } else {
  }
  tmp_4 := (arg_3 + arg_4);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_5 := (tmp_4 + arg_5);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_5 >= 1)) {
    result_value := 2;
    return;
  } else {
  }
  result_value := 0;
  return;
  assert false;
}

procedure required_body_function_54790dcf1987269ad938ab399eed1e2e4b5520c4cb8276849248e5d6745a053e(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_4) && (arg_4 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((arg_0 + arg_3) <= 1) && ((arg_1 + arg_4) <= 1) && ((arg_2 + arg_5) <= 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((result_value == 0) || (result_value == 1) || (((arg_3 + arg_4) + arg_5) >= 2)) && ((result_value == 0) || (result_value == 2) || (((arg_0 + arg_1) + arg_2) >= 2)) && ((0 <= result_value) && (result_value <= 3)) && (result_value <= 2))));

procedure refinement_function_54790dcf1987269ad938ab399eed1e2e4b5520c4cb8276849248e5d6745a053e(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_4) && (arg_4 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((arg_0 + arg_3) <= 1) && ((arg_1 + arg_4) <= 1) && ((arg_2 + arg_5) <= 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_4) && (arg_4 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((arg_0 + arg_3) <= 1) && ((arg_1 + arg_4) <= 1) && ((arg_2 + arg_5) <= 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((result_value == 0) || (result_value == 1) || (((arg_3 + arg_4) + arg_5) >= 2)) && ((result_value == 0) || (result_value == 2) || (((arg_0 + arg_1) + arg_2) >= 2)) && ((0 <= result_value) && (result_value <= 3)) && (result_value <= 2))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((result_value == 0) || (result_value == 1) || (((arg_3 + arg_4) + arg_5) >= 2)) && ((result_value == 0) || (result_value == 2) || (((arg_0 + arg_1) + arg_2) >= 2)) && ((0 <= result_value) && (result_value <= 3)) && (result_value <= 2))));
}
