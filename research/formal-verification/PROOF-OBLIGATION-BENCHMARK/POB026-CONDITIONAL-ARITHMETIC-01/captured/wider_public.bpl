function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_31c122254aa99e1b7d7a26c10b5acf9a28ff0fb48f1610ee6501ca44979e9eb3(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := tmp_0;
  if ((tmp_1 > 3)) {
    tmp_2 := (tmp_1 - 4);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_2;
    return;
  } else {
  }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_31c122254aa99e1b7d7a26c10b5acf9a28ff0fb48f1610ee6501ca44979e9eb3(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));

procedure refinement_function_31c122254aa99e1b7d7a26c10b5acf9a28ff0fb48f1610ee6501ca44979e9eb3(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));
}

procedure body_function_90e64ef6e7948b40b6b97e62ddaf42e1c8131b54744dcdd1a9987149af86a2d9(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := tmp_0;
  if ((tmp_1 > 3)) {
    tmp_2 := (tmp_1 - 4);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_2;
    return;
  } else {
  }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_90e64ef6e7948b40b6b97e62ddaf42e1c8131b54744dcdd1a9987149af86a2d9(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));

procedure refinement_function_90e64ef6e7948b40b6b97e62ddaf42e1c8131b54744dcdd1a9987149af86a2d9(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));
}
