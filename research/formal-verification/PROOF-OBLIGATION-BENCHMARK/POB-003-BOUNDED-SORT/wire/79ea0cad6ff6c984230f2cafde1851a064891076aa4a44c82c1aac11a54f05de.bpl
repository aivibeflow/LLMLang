function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_625cc5cedafe92ae041c4d40e7cac2cfc20c6b3726e8f10e883f6235950d4845(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires ((((-1) <= arg_1) && (arg_1 <= 1)) && (((-1) <= arg_2) && (arg_2 <= 1)) && (((-1) <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_1 != (-1)) || (result_value == 80)) && ((arg_0 != 1) || (arg_1 != 0) || (result_value == 96)) && ((arg_0 != 1) || (arg_1 != 1) || (result_value == 112)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != (-1)) || (result_value == 148)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != 0) || (result_value == 152)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != 1) || (result_value == 156)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != (-1)) || (result_value == 152)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 0) || (result_value == 168)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 1) || (result_value == 172)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != (-1)) || (result_value == 156)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 0) || (result_value == 172)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 1) || (result_value == 188)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 213)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 234)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 255)))));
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
  var tmp_54: int;
  var tmp_55: int;
  var tmp_56: int;
  var tmp_57: int;
  var tmp_58: int;
  var tmp_59: int;
  var tmp_60: int;
  var tmp_61: int;
  var tmp_62: int;
  var tmp_63: int;
  var tmp_64: int;
  var tmp_65: int;
  var tmp_66: int;
  var tmp_67: int;
  var tmp_68: int;
  var tmp_69: int;
  var tmp_70: int;
  var tmp_71: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 <= 0)) {
    result_value := 0;
    return;
  } else {
  }
  tmp_0 := arg_1;
  if ((arg_0 == 1)) {
    tmp_1 := (tmp_0 + 2);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_2 := (tmp_1 * 16);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_3 := (64 + tmp_2);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_3;
    return;
  } else {
  }
  tmp_4 := arg_2;
  if ((arg_0 == 2)) {
    if ((tmp_0 >= tmp_4)) {
      tmp_5 := (tmp_0 + 2);
      if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_6 := (tmp_5 * 16);
      if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_7 := (128 + tmp_6);
      if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_8 := (tmp_4 + 2);
      if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_9 := (tmp_8 * 4);
      if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_10 := (tmp_7 + tmp_9);
      if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_10;
      return;
    } else {
    }
    tmp_11 := (tmp_4 + 2);
    if (!(-9223372036854775808 <= tmp_11 && tmp_11 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_12 := (tmp_11 * 16);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_13 := (128 + tmp_12);
    if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_14 := (tmp_0 + 2);
    if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_15 := (tmp_14 * 4);
    if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_16 := (tmp_13 + tmp_15);
    if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_16;
    return;
  } else {
  }
  tmp_17 := arg_3;
  if ((tmp_0 >= tmp_4)) {
    if ((tmp_4 >= tmp_17)) {
      tmp_18 := (tmp_0 + 2);
      if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_19 := (tmp_18 * 16);
      if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_20 := (192 + tmp_19);
      if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_21 := (tmp_4 + 2);
      if (!(-9223372036854775808 <= tmp_21 && tmp_21 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_22 := (tmp_21 * 4);
      if (!(-9223372036854775808 <= tmp_22 && tmp_22 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_23 := (tmp_20 + tmp_22);
      if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_24 := (tmp_17 + 2);
      if (!(-9223372036854775808 <= tmp_24 && tmp_24 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_25 := (tmp_24 * 1);
      if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_26 := (tmp_23 + tmp_25);
      if (!(-9223372036854775808 <= tmp_26 && tmp_26 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_26;
      return;
    } else {
    }
  } else {
  }
  if ((tmp_0 >= tmp_17)) {
    if ((tmp_17 >= tmp_4)) {
      tmp_27 := (tmp_0 + 2);
      if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_28 := (tmp_27 * 16);
      if (!(-9223372036854775808 <= tmp_28 && tmp_28 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_29 := (192 + tmp_28);
      if (!(-9223372036854775808 <= tmp_29 && tmp_29 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_30 := (tmp_17 + 2);
      if (!(-9223372036854775808 <= tmp_30 && tmp_30 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_31 := (tmp_30 * 4);
      if (!(-9223372036854775808 <= tmp_31 && tmp_31 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_32 := (tmp_29 + tmp_31);
      if (!(-9223372036854775808 <= tmp_32 && tmp_32 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_33 := (tmp_4 + 2);
      if (!(-9223372036854775808 <= tmp_33 && tmp_33 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_34 := (tmp_33 * 1);
      if (!(-9223372036854775808 <= tmp_34 && tmp_34 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_35 := (tmp_32 + tmp_34);
      if (!(-9223372036854775808 <= tmp_35 && tmp_35 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_35;
      return;
    } else {
    }
  } else {
  }
  if ((tmp_4 >= tmp_0)) {
    if ((tmp_0 >= tmp_17)) {
      tmp_36 := (tmp_4 + 2);
      if (!(-9223372036854775808 <= tmp_36 && tmp_36 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_37 := (tmp_36 * 16);
      if (!(-9223372036854775808 <= tmp_37 && tmp_37 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_38 := (192 + tmp_37);
      if (!(-9223372036854775808 <= tmp_38 && tmp_38 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_39 := (tmp_0 + 2);
      if (!(-9223372036854775808 <= tmp_39 && tmp_39 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_40 := (tmp_39 * 4);
      if (!(-9223372036854775808 <= tmp_40 && tmp_40 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_41 := (tmp_38 + tmp_40);
      if (!(-9223372036854775808 <= tmp_41 && tmp_41 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_42 := (tmp_17 + 2);
      if (!(-9223372036854775808 <= tmp_42 && tmp_42 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_43 := (tmp_42 * 1);
      if (!(-9223372036854775808 <= tmp_43 && tmp_43 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_44 := (tmp_41 + tmp_43);
      if (!(-9223372036854775808 <= tmp_44 && tmp_44 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_44;
      return;
    } else {
    }
  } else {
  }
  if ((tmp_4 >= tmp_17)) {
    if ((tmp_17 >= tmp_0)) {
      tmp_45 := (tmp_4 + 2);
      if (!(-9223372036854775808 <= tmp_45 && tmp_45 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_46 := (tmp_45 * 16);
      if (!(-9223372036854775808 <= tmp_46 && tmp_46 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_47 := (192 + tmp_46);
      if (!(-9223372036854775808 <= tmp_47 && tmp_47 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_48 := (tmp_17 + 2);
      if (!(-9223372036854775808 <= tmp_48 && tmp_48 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_49 := (tmp_48 * 4);
      if (!(-9223372036854775808 <= tmp_49 && tmp_49 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_50 := (tmp_47 + tmp_49);
      if (!(-9223372036854775808 <= tmp_50 && tmp_50 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_51 := (tmp_0 + 2);
      if (!(-9223372036854775808 <= tmp_51 && tmp_51 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_52 := (tmp_51 * 1);
      if (!(-9223372036854775808 <= tmp_52 && tmp_52 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_53 := (tmp_50 + tmp_52);
      if (!(-9223372036854775808 <= tmp_53 && tmp_53 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_53;
      return;
    } else {
    }
  } else {
  }
  if ((tmp_17 >= tmp_0)) {
    if ((tmp_0 >= tmp_4)) {
      tmp_54 := (tmp_17 + 2);
      if (!(-9223372036854775808 <= tmp_54 && tmp_54 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_55 := (tmp_54 * 16);
      if (!(-9223372036854775808 <= tmp_55 && tmp_55 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_56 := (192 + tmp_55);
      if (!(-9223372036854775808 <= tmp_56 && tmp_56 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_57 := (tmp_0 + 2);
      if (!(-9223372036854775808 <= tmp_57 && tmp_57 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_58 := (tmp_57 * 4);
      if (!(-9223372036854775808 <= tmp_58 && tmp_58 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_59 := (tmp_56 + tmp_58);
      if (!(-9223372036854775808 <= tmp_59 && tmp_59 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_60 := (tmp_4 + 2);
      if (!(-9223372036854775808 <= tmp_60 && tmp_60 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_61 := (tmp_60 * 1);
      if (!(-9223372036854775808 <= tmp_61 && tmp_61 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_62 := (tmp_59 + tmp_61);
      if (!(-9223372036854775808 <= tmp_62 && tmp_62 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_62;
      return;
    } else {
    }
  } else {
  }
  tmp_63 := (tmp_17 + 2);
  if (!(-9223372036854775808 <= tmp_63 && tmp_63 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_64 := (tmp_63 * 16);
  if (!(-9223372036854775808 <= tmp_64 && tmp_64 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_65 := (192 + tmp_64);
  if (!(-9223372036854775808 <= tmp_65 && tmp_65 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_66 := (tmp_4 + 2);
  if (!(-9223372036854775808 <= tmp_66 && tmp_66 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_67 := (tmp_66 * 4);
  if (!(-9223372036854775808 <= tmp_67 && tmp_67 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_68 := (tmp_65 + tmp_67);
  if (!(-9223372036854775808 <= tmp_68 && tmp_68 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_69 := (tmp_0 + 2);
  if (!(-9223372036854775808 <= tmp_69 && tmp_69 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_70 := (tmp_69 * 1);
  if (!(-9223372036854775808 <= tmp_70 && tmp_70 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_71 := (tmp_68 + tmp_70);
  if (!(-9223372036854775808 <= tmp_71 && tmp_71 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_71;
  return;
  assert false;
}

procedure required_body_function_625cc5cedafe92ae041c4d40e7cac2cfc20c6b3726e8f10e883f6235950d4845(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires ((((-1) <= arg_1) && (arg_1 <= 1)) && (((-1) <= arg_2) && (arg_2 <= 1)) && (((-1) <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_1 != (-1)) || (result_value == 80)) && ((arg_0 != 1) || (arg_1 != 0) || (result_value == 96)) && ((arg_0 != 1) || (arg_1 != 1) || (result_value == 112)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != (-1)) || (result_value == 148)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != 0) || (result_value == 152)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != 1) || (result_value == 156)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != (-1)) || (result_value == 152)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 0) || (result_value == 168)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 1) || (result_value == 172)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != (-1)) || (result_value == 156)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 0) || (result_value == 172)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 1) || (result_value == 188)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 213)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 234)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 255)))));

procedure refinement_function_625cc5cedafe92ae041c4d40e7cac2cfc20c6b3726e8f10e883f6235950d4845(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires ((((-1) <= arg_1) && (arg_1 <= 1)) && (((-1) <= arg_2) && (arg_2 <= 1)) && (((-1) <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-1) <= arg_1) && (arg_1 <= 1)) && (((-1) <= arg_2) && (arg_2 <= 1)) && (((-1) <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_0 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_1 != (-1)) || (result_value == 80)) && ((arg_0 != 1) || (arg_1 != 0) || (result_value == 96)) && ((arg_0 != 1) || (arg_1 != 1) || (result_value == 112)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != (-1)) || (result_value == 148)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != 0) || (result_value == 152)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != 1) || (result_value == 156)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != (-1)) || (result_value == 152)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 0) || (result_value == 168)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 1) || (result_value == 172)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != (-1)) || (result_value == 156)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 0) || (result_value == 172)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 1) || (result_value == 188)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 213)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 234)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 255)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_0 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_1 != (-1)) || (result_value == 80)) && ((arg_0 != 1) || (arg_1 != 0) || (result_value == 96)) && ((arg_0 != 1) || (arg_1 != 1) || (result_value == 112)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != (-1)) || (result_value == 148)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != 0) || (result_value == 152)) && ((arg_0 != 2) || (arg_1 != (-1)) || (arg_2 != 1) || (result_value == 156)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != (-1)) || (result_value == 152)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 0) || (result_value == 168)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 1) || (result_value == 172)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != (-1)) || (result_value == 156)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 0) || (result_value == 172)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 1) || (result_value == 188)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 213)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != (-1)) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 214)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 218)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 234)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != (-1)) || (result_value == 215)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != 0) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != (-1)) || (arg_3 != 1) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != (-1)) || (result_value == 219)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 235)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != (-1)) || (result_value == 223)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 239)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 255)))));
}
