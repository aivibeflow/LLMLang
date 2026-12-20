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

procedure body_function_a9bdffd9e101d2b6e5b62ccd89edcba715e42e968ca02777aa6bc061e1d3ad21(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));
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
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 0)) {
    result_value := arg_0;
    return;
  } else {
  }
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := tmp_0;
  if (4 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, 4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (tmp_2 * 4);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_4 := (tmp_1 - tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_5 := tmp_4;
  if ((arg_1 == 1)) {
    result_value := tmp_5;
    return;
  } else {
  }
  tmp_6 := (tmp_5 + 1);
  if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_7 := tmp_6;
  if (4 == 0) { result_error := 2; return; }
  tmp_8 := quotient(tmp_7, 4);
  if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_9 := (tmp_8 * 4);
  if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_10 := (tmp_7 - tmp_9);
  if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_11 := tmp_10;
  if ((arg_1 == 2)) {
    result_value := tmp_11;
    return;
  } else {
  }
  tmp_12 := (tmp_11 + 1);
  if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_13 := tmp_12;
  if (4 == 0) { result_error := 2; return; }
  tmp_14 := quotient(tmp_13, 4);
  if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_15 := (tmp_14 * 4);
  if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_16 := (tmp_13 - tmp_15);
  if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_16;
  return;
  assert false;
}

procedure required_body_function_a9bdffd9e101d2b6e5b62ccd89edcba715e42e968ca02777aa6bc061e1d3ad21(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)) && ((0 <= arg_1) && (arg_1 <= 3)) && ((arg_0 + arg_1) <= 3));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((0 <= result_value) && (result_value <= 3)) && (result_value == (arg_0 + arg_1)))));

procedure refinement_function_a9bdffd9e101d2b6e5b62ccd89edcba715e42e968ca02777aa6bc061e1d3ad21(arg_0: int, arg_1: int)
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
