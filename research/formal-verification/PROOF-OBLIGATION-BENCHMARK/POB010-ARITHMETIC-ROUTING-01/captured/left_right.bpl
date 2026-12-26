function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_4904ceba056b41ed6ba86e28ba6854873287c9aa4efdd7db4387b07994054e2d(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)) && (((-2) <= arg_1) && (arg_1 <= 2)) && (((-2) <= arg_2) && (arg_2 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2)))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_1 + arg_2);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := (arg_0 + tmp_0);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_4904ceba056b41ed6ba86e28ba6854873287c9aa4efdd7db4387b07994054e2d(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)) && (((-2) <= arg_1) && (arg_1 <= 2)) && (((-2) <= arg_2) && (arg_2 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2)))));

procedure refinement_function_4904ceba056b41ed6ba86e28ba6854873287c9aa4efdd7db4387b07994054e2d(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)) && (((-2) <= arg_1) && (arg_1 <= 2)) && (((-2) <= arg_2) && (arg_2 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-2) <= arg_0) && (arg_0 <= 2)) && (((-2) <= arg_1) && (arg_1 <= 2)) && (((-2) <= arg_2) && (arg_2 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2)))));
}

procedure body_function_8ca88aa8f39615ce3a67b8c37f8e2fc8d119c9b2a4b66fa1f5dfb0f9a52d28be(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)) && (((-2) <= arg_1) && (arg_1 <= 2)) && (((-2) <= arg_2) && (arg_2 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2)))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := (tmp_0 + arg_2);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_8ca88aa8f39615ce3a67b8c37f8e2fc8d119c9b2a4b66fa1f5dfb0f9a52d28be(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)) && (((-2) <= arg_1) && (arg_1 <= 2)) && (((-2) <= arg_2) && (arg_2 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2)))));

procedure refinement_function_8ca88aa8f39615ce3a67b8c37f8e2fc8d119c9b2a4b66fa1f5dfb0f9a52d28be(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)) && (((-2) <= arg_1) && (arg_1 <= 2)) && (((-2) <= arg_2) && (arg_2 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-2) <= arg_0) && (arg_0 <= 2)) && (((-2) <= arg_1) && (arg_1 <= 2)) && (((-2) <= arg_2) && (arg_2 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2)))));
}
