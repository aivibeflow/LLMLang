function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_738d9c64e19b1ee8d9c3d783f14c827a199c17ff56571ab2ff42e610a4cddd60(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (128 * arg_0);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := (arg_0 * arg_0);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (tmp_0 + tmp_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_3;
  return;
  assert false;
}

procedure required_body_function_738d9c64e19b1ee8d9c3d783f14c827a199c17ff56571ab2ff42e610a4cddd60(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));

procedure refinement_function_738d9c64e19b1ee8d9c3d783f14c827a199c17ff56571ab2ff42e610a4cddd60(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
}
