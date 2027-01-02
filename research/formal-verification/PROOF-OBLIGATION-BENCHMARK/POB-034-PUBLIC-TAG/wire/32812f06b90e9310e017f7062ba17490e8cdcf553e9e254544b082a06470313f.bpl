function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_72844a7fbd0fc05cf570f3507a8980475e3deb3a6736bd72d8ecfa8a36f058b5(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires ((((-1) <= arg_0) && (arg_0 <= 2)) && (((-1) <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && (arg_3 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 1)) || (result_value == 0)) && ((0 <= result_value) && (result_value <= 1)))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 != 1)) {
    if ((arg_3 == 0)) {
      result_value := 0;
      return;
    } else {
    }
    result_value := arg_2;
    return;
  } else {
  }
  if ((arg_1 != 1)) {
    if ((arg_3 == 0)) {
      result_value := 0;
      return;
    } else {
    }
    result_value := arg_2;
    return;
  } else {
  }
  if ((arg_3 == 0)) {
    result_value := 1;
    return;
  } else {
  }
  tmp_0 := (arg_2 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_72844a7fbd0fc05cf570f3507a8980475e3deb3a6736bd72d8ecfa8a36f058b5(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires ((((-1) <= arg_0) && (arg_0 <= 2)) && (((-1) <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && (arg_3 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 1)) || (result_value == 0)) && ((0 <= result_value) && (result_value <= 1)))));

procedure refinement_function_72844a7fbd0fc05cf570f3507a8980475e3deb3a6736bd72d8ecfa8a36f058b5(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires ((((-1) <= arg_0) && (arg_0 <= 2)) && (((-1) <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && (arg_3 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-1) <= arg_0) && (arg_0 <= 2)) && (((-1) <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && (arg_3 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 1)) || (result_value == 0)) && ((0 <= result_value) && (result_value <= 1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 1)) || (result_value == 0)) && ((0 <= result_value) && (result_value <= 1)))));
}
