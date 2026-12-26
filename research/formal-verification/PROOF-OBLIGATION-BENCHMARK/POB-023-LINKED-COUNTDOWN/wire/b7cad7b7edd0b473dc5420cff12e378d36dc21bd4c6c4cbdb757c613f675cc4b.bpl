function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((1 <= arg_0) && (arg_0 <= 5)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (result_value == 1)) || ((arg_0 >= 2) && (result_value == (arg_0 - 1)))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    result_value := arg_0;
    return;
  } else {
  }
  tmp_0 := (arg_0 - 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((1 <= arg_0) && (arg_0 <= 5)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (result_value == 1)) || ((arg_0 >= 2) && (result_value == (arg_0 - 1)))))));

procedure refinement_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((1 <= arg_0) && (arg_0 <= 5)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((1 <= arg_0) && (arg_0 <= 5)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (result_value == 1)) || ((arg_0 >= 2) && (result_value == (arg_0 - 1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (result_value == 1)) || ((arg_0 >= 2) && (result_value == (arg_0 - 1)))))));
}

procedure domain_public_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((1 <= arg_0) && (arg_0 <= 5)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((1 <= arg_0) && (arg_0 <= 5)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_d88c67b200b8c3385d2cb505a3ef6be7a14ce29ade7815b97eedccea014a1a4b(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 5)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != 0) || (result_value == 1)) && ((arg_0 != 1) || (result_value == 4793500)) && ((arg_0 != 2) || (result_value == 8987804)) && ((arg_0 != 3) || (result_value == 13706396)) && ((arg_0 != 4) || (result_value == 18490524)) && ((arg_0 != 5) || (result_value == 23282844)))));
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
  var tmp_45: int;
  var tmp_46: int;
  var tmp_47: int;
  var tmp_48: int;
  var tmp_49: int;
  var tmp_50: int;
  var tmp_51: int;
  var tmp_52: int;
  var tmp_53: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := arg_0;
  tmp_1 := arg_0;
  if ((tmp_0 == 0)) {
    tmp_2 := (tmp_1 * 16);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_3 := (tmp_2 + 1);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_3;
    return;
  } else {
  }
  assert {:msg "callee public precondition: function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e"} (((1 <= tmp_0) && (tmp_0 <= 5)));
  call tmp_4, tmp_5 := required_body_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(tmp_0);
  if (tmp_5 != 0) { result_error := tmp_5; return; }
  tmp_6 := tmp_4;
  tmp_7 := (tmp_1 * 8);
  if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_8 := (tmp_7 + tmp_6);
  if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_9 := tmp_8;
  if ((tmp_6 == 0)) {
    tmp_10 := (tmp_9 * 16);
    if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_11 := (tmp_10 + 3);
    if (!(-9223372036854775808 <= tmp_11 && tmp_11 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_11;
    return;
  } else {
  }
  assert {:msg "callee public precondition: function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e"} (((1 <= tmp_6) && (tmp_6 <= 5)));
  call tmp_12, tmp_13 := required_body_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(tmp_6);
  if (tmp_13 != 0) { result_error := tmp_13; return; }
  tmp_14 := tmp_12;
  tmp_15 := (tmp_9 * 8);
  if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_16 := (tmp_15 + tmp_14);
  if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_17 := tmp_16;
  if ((tmp_14 == 0)) {
    tmp_18 := (tmp_17 * 16);
    if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_19 := (tmp_18 + 5);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_19;
    return;
  } else {
  }
  assert {:msg "callee public precondition: function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e"} (((1 <= tmp_14) && (tmp_14 <= 5)));
  call tmp_20, tmp_21 := required_body_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(tmp_14);
  if (tmp_21 != 0) { result_error := tmp_21; return; }
  tmp_22 := tmp_20;
  tmp_23 := (tmp_17 * 8);
  if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_24 := (tmp_23 + tmp_22);
  if (!(-9223372036854775808 <= tmp_24 && tmp_24 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_25 := tmp_24;
  if ((tmp_22 == 0)) {
    tmp_26 := (tmp_25 * 16);
    if (!(-9223372036854775808 <= tmp_26 && tmp_26 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_27 := (tmp_26 + 7);
    if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_27;
    return;
  } else {
  }
  assert {:msg "callee public precondition: function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e"} (((1 <= tmp_22) && (tmp_22 <= 5)));
  call tmp_28, tmp_29 := required_body_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(tmp_22);
  if (tmp_29 != 0) { result_error := tmp_29; return; }
  tmp_30 := tmp_28;
  tmp_31 := (tmp_25 * 8);
  if (!(-9223372036854775808 <= tmp_31 && tmp_31 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_32 := (tmp_31 + tmp_30);
  if (!(-9223372036854775808 <= tmp_32 && tmp_32 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_33 := tmp_32;
  if ((tmp_30 == 0)) {
    tmp_34 := (tmp_33 * 16);
    if (!(-9223372036854775808 <= tmp_34 && tmp_34 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_35 := (tmp_34 + 9);
    if (!(-9223372036854775808 <= tmp_35 && tmp_35 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_35;
    return;
  } else {
  }
  assert {:msg "callee public precondition: function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e"} (((1 <= tmp_30) && (tmp_30 <= 5)));
  call tmp_36, tmp_37 := required_body_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(tmp_30);
  if (tmp_37 != 0) { result_error := tmp_37; return; }
  tmp_38 := tmp_36;
  tmp_39 := (tmp_33 * 8);
  if (!(-9223372036854775808 <= tmp_39 && tmp_39 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_40 := (tmp_39 + tmp_38);
  if (!(-9223372036854775808 <= tmp_40 && tmp_40 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_41 := tmp_40;
  if ((tmp_38 == 0)) {
    tmp_42 := (tmp_41 * 16);
    if (!(-9223372036854775808 <= tmp_42 && tmp_42 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_43 := (tmp_42 + 11);
    if (!(-9223372036854775808 <= tmp_43 && tmp_43 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_43;
    return;
  } else {
  }
  assert {:msg "callee public precondition: function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e"} (((1 <= tmp_38) && (tmp_38 <= 5)));
  call tmp_44, tmp_45 := required_body_function_67dc51211a3364ff3c8ff3183039347dfa64e3323e213dfd2ced256439706a0e(tmp_38);
  if (tmp_45 != 0) { result_error := tmp_45; return; }
  tmp_46 := tmp_44;
  tmp_47 := (tmp_41 * 8);
  if (!(-9223372036854775808 <= tmp_47 && tmp_47 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_48 := (tmp_47 + tmp_46);
  if (!(-9223372036854775808 <= tmp_48 && tmp_48 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_49 := tmp_48;
  if ((tmp_46 == 0)) {
    tmp_50 := (tmp_49 * 16);
    if (!(-9223372036854775808 <= tmp_50 && tmp_50 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_51 := (tmp_50 + 13);
    if (!(-9223372036854775808 <= tmp_51 && tmp_51 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_51;
    return;
  } else {
  }
  tmp_52 := (tmp_49 * 16);
  if (!(-9223372036854775808 <= tmp_52 && tmp_52 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_53 := (tmp_52 + 12);
  if (!(-9223372036854775808 <= tmp_53 && tmp_53 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_53;
  return;
  assert false;
}

procedure required_body_function_d88c67b200b8c3385d2cb505a3ef6be7a14ce29ade7815b97eedccea014a1a4b(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 5)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != 0) || (result_value == 1)) && ((arg_0 != 1) || (result_value == 4793500)) && ((arg_0 != 2) || (result_value == 8987804)) && ((arg_0 != 3) || (result_value == 13706396)) && ((arg_0 != 4) || (result_value == 18490524)) && ((arg_0 != 5) || (result_value == 23282844)))));

procedure refinement_function_d88c67b200b8c3385d2cb505a3ef6be7a14ce29ade7815b97eedccea014a1a4b(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 5)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 5)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_0 != 0) || (result_value == 1)) && ((arg_0 != 1) || (result_value == 4793500)) && ((arg_0 != 2) || (result_value == 8987804)) && ((arg_0 != 3) || (result_value == 13706396)) && ((arg_0 != 4) || (result_value == 18490524)) && ((arg_0 != 5) || (result_value == 23282844)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_0 != 0) || (result_value == 1)) && ((arg_0 != 1) || (result_value == 4793500)) && ((arg_0 != 2) || (result_value == 8987804)) && ((arg_0 != 3) || (result_value == 13706396)) && ((arg_0 != 4) || (result_value == 18490524)) && ((arg_0 != 5) || (result_value == 23282844)))));
}
