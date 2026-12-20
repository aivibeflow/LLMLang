function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_9c4e12012a1a8601b3e765d51b07c1761663bd3d3651fce8cba3047d8ed1ee7c(arg_0: int) returns (result_value: int, result_error: int)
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
  if ((arg_0 < 0)) {
    tmp_5 := (tmp_1 - 1);
    if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_5;
    return;
  } else {
    tmp_6 := (tmp_1 + 1);
    if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_6;
    return;
  }
  assert false;
}

procedure required_body_function_9c4e12012a1a8601b3e765d51b07c1761663bd3d3651fce8cba3047d8ed1ee7c(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-7) <= arg_0) && (arg_0 <= 7)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 - 1) <= (result_value + result_value)) && ((result_value + result_value) <= (arg_0 + 1)) && (((result_value + result_value) == arg_0) || (result_value == (-4)) || (result_value == (-2)) || (result_value == 0) || (result_value == 2) || (result_value == 4))))));

procedure refinement_function_9c4e12012a1a8601b3e765d51b07c1761663bd3d3651fce8cba3047d8ed1ee7c(arg_0: int)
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
