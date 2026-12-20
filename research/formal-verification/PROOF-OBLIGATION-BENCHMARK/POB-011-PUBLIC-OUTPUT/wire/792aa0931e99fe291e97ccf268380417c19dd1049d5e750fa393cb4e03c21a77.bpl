function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_67863e59d3ac5faaf7c7f61e39d2e9471dc93bedc2e708e4d7bcd715638092c3(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_2) && (arg_2 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (5 * arg_0)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  var tmp_6: int;
  var tmp_7: int;
  result_value := 0;
  result_error := 0;
  assert {:msg "callee public precondition: function_cc234eb55527f8b22043a584febf8be37a2437eee3883b825acbae0c25314eb1"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && (arg_3 == 0));
  call tmp_0, tmp_1 := required_body_function_cc234eb55527f8b22043a584febf8be37a2437eee3883b825acbae0c25314eb1(arg_0, arg_1, arg_3);
  if (tmp_1 != 0) { result_error := tmp_1; return; }
  tmp_2 := tmp_0;
  assert {:msg "callee public precondition: function_cc234eb55527f8b22043a584febf8be37a2437eee3883b825acbae0c25314eb1"} (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && (arg_3 == 0));
  call tmp_3, tmp_4 := required_body_function_cc234eb55527f8b22043a584febf8be37a2437eee3883b825acbae0c25314eb1(arg_0, arg_2, arg_3);
  if (tmp_4 != 0) { result_error := tmp_4; return; }
  tmp_5 := tmp_3;
  tmp_6 := (4 * tmp_2);
  if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_7 := (tmp_6 + tmp_5);
  if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_7;
  return;
  assert false;
}

procedure required_body_function_67863e59d3ac5faaf7c7f61e39d2e9471dc93bedc2e708e4d7bcd715638092c3(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_2) && (arg_2 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (5 * arg_0)))));

procedure refinement_function_67863e59d3ac5faaf7c7f61e39d2e9471dc93bedc2e708e4d7bcd715638092c3(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_2) && (arg_2 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_2) && (arg_2 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (5 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (5 * arg_0)))));
}

procedure body_function_cc234eb55527f8b22043a584febf8be37a2437eee3883b825acbae0c25314eb1(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == arg_0))));
{
  result_value := 0;
  result_error := 0;
  result_value := arg_0;
  return;
  assert false;
}

procedure required_body_function_cc234eb55527f8b22043a584febf8be37a2437eee3883b825acbae0c25314eb1(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == arg_0))));

procedure refinement_function_cc234eb55527f8b22043a584febf8be37a2437eee3883b825acbae0c25314eb1(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && (arg_2 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 2)) && (arg_2 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == arg_0))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == arg_0))));
}
