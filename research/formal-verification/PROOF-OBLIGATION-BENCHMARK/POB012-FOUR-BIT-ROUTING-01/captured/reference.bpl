function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_ccd4b35dbbf96c2205575fe7a04806a1e528b5dda63cbbf8845febf2bd47d47e(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires ((((-8) <= arg_0) && (arg_0 <= 7)) && (((-8) <= arg_1) && (arg_1 <= 7)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((-8) <= (arg_0 + arg_1)) && ((arg_0 + arg_1) <= 7) && (result_value == (arg_0 + arg_1))) || ((((arg_0 + arg_1) < (-8)) || ((arg_0 + arg_1) > 7)) && (result_value == 8))))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := tmp_0;
  if ((tmp_1 < -8)) {
    result_value := 8;
    return;
  } else {
    if ((tmp_1 > 7)) {
      result_value := 8;
      return;
    } else {
      result_value := tmp_1;
      return;
    }
  }
  assert false;
}

procedure required_body_function_ccd4b35dbbf96c2205575fe7a04806a1e528b5dda63cbbf8845febf2bd47d47e(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires ((((-8) <= arg_0) && (arg_0 <= 7)) && (((-8) <= arg_1) && (arg_1 <= 7)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((-8) <= (arg_0 + arg_1)) && ((arg_0 + arg_1) <= 7) && (result_value == (arg_0 + arg_1))) || ((((arg_0 + arg_1) < (-8)) || ((arg_0 + arg_1) > 7)) && (result_value == 8))))));

procedure refinement_function_ccd4b35dbbf96c2205575fe7a04806a1e528b5dda63cbbf8845febf2bd47d47e(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires ((((-8) <= arg_0) && (arg_0 <= 7)) && (((-8) <= arg_1) && (arg_1 <= 7)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-8) <= arg_0) && (arg_0 <= 7)) && (((-8) <= arg_1) && (arg_1 <= 7)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((((-8) <= (arg_0 + arg_1)) && ((arg_0 + arg_1) <= 7) && (result_value == (arg_0 + arg_1))) || ((((arg_0 + arg_1) < (-8)) || ((arg_0 + arg_1) > 7)) && (result_value == 8))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((((-8) <= (arg_0 + arg_1)) && ((arg_0 + arg_1) <= 7) && (result_value == (arg_0 + arg_1))) || ((((arg_0 + arg_1) < (-8)) || ((arg_0 + arg_1) > 7)) && (result_value == 8))))));
}
