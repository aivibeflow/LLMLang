function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_6520fc00f2f2dc3d32bf8d5d3e1ba6fc579a1cc15bb976f08d23d7cacb73c856(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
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
  var tmp_19: int;
  var tmp_20: int;
  var tmp_21: int;
  var tmp_22: int;
  var tmp_23: int;
  var tmp_24: int;
  var tmp_25: int;
  var tmp_26: int;
  var tmp_27: int;
  var tmp_28: int;
  var tmp_29: int;
  var tmp_30: int;
  var tmp_31: int;
  var tmp_32: int;
  var tmp_33: int;
  var tmp_34: int;
  var tmp_35: int;
  var tmp_36: int;
  var tmp_37: int;
  var tmp_38: int;
  var tmp_39: int;
  var tmp_40: int;
  var tmp_41: int;
  var tmp_42: int;
  var tmp_43: int;
  var tmp_44: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := 0;
  tmp_1 := 0;
  tmp_2 := 0;
  if ((arg_0 <= 1)) {
    if ((arg_2 == 1)) {
      result_value := tmp_1;
      return;
    } else {
    }
    tmp_3 := (128 * tmp_0);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_4 := (tmp_3 + tmp_2);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_4;
    return;
  } else {
  }
  tmp_5 := (tmp_1 + 1);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := tmp_5;
  tmp_7 := (tmp_2 + arg_1);
  if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_8 := tmp_7;
  tmp_9 := (tmp_0 + 1);
  if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_10 := tmp_9;
  if ((arg_0 <= 2)) {
    if ((arg_2 == 1)) {
      result_value := tmp_6;
      return;
    } else {
    }
    tmp_11 := (128 * tmp_10);
    if (!(-9223372036854775808 <= tmp_11 && tmp_11 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_12 := (tmp_11 + tmp_8);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_12;
    return;
  } else {
  }
  tmp_13 := (tmp_6 + 1);
  if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_14 := tmp_13;
  tmp_15 := (tmp_8 + arg_1);
  if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_16 := tmp_15;
  tmp_17 := (tmp_10 + 1);
  if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_18 := tmp_17;
  if ((arg_0 <= 3)) {
    if ((arg_2 == 1)) {
      result_value := tmp_14;
      return;
    } else {
    }
    tmp_19 := (128 * tmp_18);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_20 := (tmp_19 + tmp_16);
    if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_20;
    return;
  } else {
  }
  tmp_21 := (tmp_14 + 1);
  if (!(-9223372036854775808 <= tmp_21 && tmp_21 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_22 := tmp_21;
  tmp_23 := (tmp_16 + arg_1);
  if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_24 := tmp_23;
  tmp_25 := (tmp_18 + 1);
  if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_26 := tmp_25;
  if ((arg_0 <= 4)) {
    if ((arg_2 == 1)) {
      result_value := tmp_22;
      return;
    } else {
    }
    tmp_27 := (128 * tmp_26);
    if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_28 := (tmp_27 + tmp_24);
    if (!(-9223372036854775808 <= tmp_28 && tmp_28 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_28;
    return;
  } else {
  }
  tmp_29 := (tmp_22 + 1);
  if (!(-9223372036854775808 <= tmp_29 && tmp_29 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_30 := tmp_29;
  tmp_31 := (tmp_24 + arg_1);
  if (!(-9223372036854775808 <= tmp_31 && tmp_31 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_32 := tmp_31;
  tmp_33 := (tmp_26 + 1);
  if (!(-9223372036854775808 <= tmp_33 && tmp_33 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_34 := tmp_33;
  if ((arg_0 <= 5)) {
    if ((arg_2 == 1)) {
      result_value := tmp_30;
      return;
    } else {
    }
    tmp_35 := (128 * tmp_34);
    if (!(-9223372036854775808 <= tmp_35 && tmp_35 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_36 := (tmp_35 + tmp_32);
    if (!(-9223372036854775808 <= tmp_36 && tmp_36 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_36;
    return;
  } else {
  }
  tmp_37 := (tmp_30 + 1);
  if (!(-9223372036854775808 <= tmp_37 && tmp_37 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_38 := tmp_37;
  tmp_39 := (tmp_32 + arg_1);
  if (!(-9223372036854775808 <= tmp_39 && tmp_39 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_40 := tmp_39;
  tmp_41 := (tmp_34 + 1);
  if (!(-9223372036854775808 <= tmp_41 && tmp_41 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_42 := tmp_41;
  if ((arg_2 == 1)) {
    result_value := tmp_38;
    return;
  } else {
  }
  tmp_43 := (128 * tmp_42);
  if (!(-9223372036854775808 <= tmp_43 && tmp_43 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_44 := (tmp_43 + tmp_40);
  if (!(-9223372036854775808 <= tmp_44 && tmp_44 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_44;
  return;
  assert false;
}

procedure required_body_function_6520fc00f2f2dc3d32bf8d5d3e1ba6fc579a1cc15bb976f08d23d7cacb73c856(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));

procedure refinement_function_6520fc00f2f2dc3d32bf8d5d3e1ba6fc579a1cc15bb976f08d23d7cacb73c856(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
}
