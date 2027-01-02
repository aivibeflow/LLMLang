function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_458e450a67f28be84a27f2d01c3a8ae39a11030ba5b6a199437e3b94e470c7d8(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3) && (0 <= arg_2) && (arg_2 <= 4) && (0 <= arg_3) && (arg_3 <= 1) && (0 <= arg_1) && (arg_1 <= 3) && (0 <= arg_4) && (arg_4 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 < arg_2) || (arg_3 != 0)) && (result_value == (((arg_0 * 16) + (arg_1 * 2)) + arg_4))) || ((arg_0 >= arg_2) && (arg_3 == 0) && (result_value == (((64 + ((arg_0 - arg_2) * 16)) + ((arg_1 + arg_2) * 2)) + arg_4)))))));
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
  result_value := 0;
  result_error := 0;
  assert {:msg "callee public precondition: function_a242e247e7d12a38ac2c570cdd78285dbf20634cb5947f8b1963b8af730f6dc9"} (((0 <= arg_0) && (arg_0 <= 3) && (0 <= arg_2) && (arg_2 <= 4) && (0 <= arg_3) && (arg_3 <= 1)));
  call tmp_0, tmp_1 := required_body_function_a242e247e7d12a38ac2c570cdd78285dbf20634cb5947f8b1963b8af730f6dc9(arg_0, arg_2, arg_3);
  if (tmp_1 != 0) { result_error := tmp_1; return; }
  tmp_2 := tmp_0;
  if ((tmp_2 == 0)) {
    if ((arg_2 <= arg_0)) {
      tmp_3 := (arg_0 - arg_2);
      if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_4 := (tmp_3 * 16);
      if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_5 := (arg_1 * 2);
      if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_6 := (tmp_4 + tmp_5);
      if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_7 := (tmp_6 + arg_4);
      if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_7;
      return;
    } else {
    }
    tmp_8 := (arg_0 * 16);
    if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_9 := (arg_1 * 2);
    if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_10 := (tmp_8 + tmp_9);
    if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_11 := (tmp_10 + arg_4);
    if (!(-9223372036854775808 <= tmp_11 && tmp_11 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_11;
    return;
  } else {
  }
  tmp_12 := (arg_0 - arg_2);
  if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_13 := (tmp_12 * 16);
  if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_14 := (64 + tmp_13);
  if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_15 := (arg_1 + arg_2);
  if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_16 := (tmp_15 * 2);
  if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_17 := (tmp_14 + tmp_16);
  if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_18 := (tmp_17 + arg_4);
  if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_18;
  return;
  assert false;
}

procedure required_body_function_458e450a67f28be84a27f2d01c3a8ae39a11030ba5b6a199437e3b94e470c7d8(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3) && (0 <= arg_2) && (arg_2 <= 4) && (0 <= arg_3) && (arg_3 <= 1) && (0 <= arg_1) && (arg_1 <= 3) && (0 <= arg_4) && (arg_4 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 < arg_2) || (arg_3 != 0)) && (result_value == (((arg_0 * 16) + (arg_1 * 2)) + arg_4))) || ((arg_0 >= arg_2) && (arg_3 == 0) && (result_value == (((64 + ((arg_0 - arg_2) * 16)) + ((arg_1 + arg_2) * 2)) + arg_4)))))));

procedure refinement_function_458e450a67f28be84a27f2d01c3a8ae39a11030ba5b6a199437e3b94e470c7d8(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3) && (0 <= arg_2) && (arg_2 <= 4) && (0 <= arg_3) && (arg_3 <= 1) && (0 <= arg_1) && (arg_1 <= 3) && (0 <= arg_4) && (arg_4 <= 1)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3) && (0 <= arg_2) && (arg_2 <= 4) && (0 <= arg_3) && (arg_3 <= 1) && (0 <= arg_1) && (arg_1 <= 3) && (0 <= arg_4) && (arg_4 <= 1)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((((arg_0 < arg_2) || (arg_3 != 0)) && (result_value == (((arg_0 * 16) + (arg_1 * 2)) + arg_4))) || ((arg_0 >= arg_2) && (arg_3 == 0) && (result_value == (((64 + ((arg_0 - arg_2) * 16)) + ((arg_1 + arg_2) * 2)) + arg_4)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((((arg_0 < arg_2) || (arg_3 != 0)) && (result_value == (((arg_0 * 16) + (arg_1 * 2)) + arg_4))) || ((arg_0 >= arg_2) && (arg_3 == 0) && (result_value == (((64 + ((arg_0 - arg_2) * 16)) + ((arg_1 + arg_2) * 2)) + arg_4)))))));
}

procedure body_function_a242e247e7d12a38ac2c570cdd78285dbf20634cb5947f8b1963b8af730f6dc9(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4) && (0 <= arg_1) && (arg_1 <= 4) && (0 <= arg_2) && (arg_2 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 < arg_1) || (arg_2 != 0)) && (result_value == 0)) || ((arg_0 >= arg_1) && (arg_2 == 0) && (result_value == 1))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 < arg_1)) {
    result_value := 0;
    return;
  } else {
  }
  if ((arg_2 != 0)) {
    result_value := 0;
    return;
  } else {
  }
  result_value := 1;
  return;
  assert false;
}

procedure required_body_function_a242e247e7d12a38ac2c570cdd78285dbf20634cb5947f8b1963b8af730f6dc9(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3) && (0 <= arg_1) && (arg_1 <= 4) && (0 <= arg_2) && (arg_2 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 < arg_1) || (arg_2 != 0)) && (result_value == 0)) || ((arg_0 >= arg_1) && (arg_2 == 0) && (result_value == 1))))));

procedure refinement_function_a242e247e7d12a38ac2c570cdd78285dbf20634cb5947f8b1963b8af730f6dc9(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3) && (0 <= arg_1) && (arg_1 <= 4) && (0 <= arg_2) && (arg_2 <= 1)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 4) && (0 <= arg_1) && (arg_1 <= 4) && (0 <= arg_2) && (arg_2 <= 1)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((((arg_0 < arg_1) || (arg_2 != 0)) && (result_value == 0)) || ((arg_0 >= arg_1) && (arg_2 == 0) && (result_value == 1))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((((arg_0 < arg_1) || (arg_2 != 0)) && (result_value == 0)) || ((arg_0 >= arg_1) && (arg_2 == 0) && (result_value == 1))))));
}

procedure body_function_a87b70a50c0447962deba34edfa5d0b740350c3970ab00d5749d4249125f7873(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4) && (0 <= arg_1) && (arg_1 <= 4) && (0 <= arg_2) && (arg_2 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 < arg_1) || (arg_2 != 0)) && (result_value == 0)) || ((arg_0 >= arg_1) && (arg_2 == 0) && (result_value == 1))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 < arg_1)) {
    result_value := 0;
    return;
  } else {
  }
  if ((arg_2 != 0)) {
    result_value := 0;
    return;
  } else {
  }
  result_value := 1;
  return;
  assert false;
}

procedure required_body_function_a87b70a50c0447962deba34edfa5d0b740350c3970ab00d5749d4249125f7873(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4) && (0 <= arg_1) && (arg_1 <= 4) && (0 <= arg_2) && (arg_2 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((((arg_0 < arg_1) || (arg_2 != 0)) && (result_value == 0)) || ((arg_0 >= arg_1) && (arg_2 == 0) && (result_value == 1))))));

procedure refinement_function_a87b70a50c0447962deba34edfa5d0b740350c3970ab00d5749d4249125f7873(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4) && (0 <= arg_1) && (arg_1 <= 4) && (0 <= arg_2) && (arg_2 <= 1)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 4) && (0 <= arg_1) && (arg_1 <= 4) && (0 <= arg_2) && (arg_2 <= 1)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((((arg_0 < arg_1) || (arg_2 != 0)) && (result_value == 0)) || ((arg_0 >= arg_1) && (arg_2 == 0) && (result_value == 1))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((((arg_0 < arg_1) || (arg_2 != 0)) && (result_value == 0)) || ((arg_0 >= arg_1) && (arg_2 == 0) && (result_value == 1))))));
}
