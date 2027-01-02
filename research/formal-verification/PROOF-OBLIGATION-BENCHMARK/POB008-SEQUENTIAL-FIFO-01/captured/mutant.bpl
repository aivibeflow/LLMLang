function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_badba128190848ebab793f6edc71b57d8d043083cd14d376bcdcfb8bb6cfe92e(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires ((((arg_0 == 0) && (arg_1 == 0)) || ((arg_0 == 0) && (arg_1 == 1)) || ((arg_0 == 0) && (arg_1 == 2)) || ((arg_0 == 1) && (arg_1 == 0)) || ((arg_0 == 1) && (arg_1 == 1)) || ((arg_0 == 1) && (arg_1 == 2)) || ((arg_0 == 2) && (arg_1 == 0)) || ((arg_0 == 2) && (arg_1 == 1)) || ((arg_0 == 2) && (arg_1 == 2)) || ((arg_0 == 11) && (arg_1 == 0)) || ((arg_0 == 11) && (arg_1 == 1)) || ((arg_0 == 11) && (arg_1 == 2)) || ((arg_0 == 21) && (arg_1 == 0)) || ((arg_0 == 21) && (arg_1 == 1)) || ((arg_0 == 21) && (arg_1 == 2)) || ((arg_0 == 12) && (arg_1 == 0)) || ((arg_0 == 12) && (arg_1 == 1)) || ((arg_0 == 12) && (arg_1 == 2)) || ((arg_0 == 22) && (arg_1 == 0)) || ((arg_0 == 22) && (arg_1 == 1)) || ((arg_0 == 22) && (arg_1 == 2)) || ((arg_0 == 111) && (arg_1 == 0)) || ((arg_0 == 111) && (arg_1 == 1)) || ((arg_0 == 111) && (arg_1 == 2)) || ((arg_0 == 211) && (arg_1 == 0)) || ((arg_0 == 211) && (arg_1 == 1)) || ((arg_0 == 211) && (arg_1 == 2)) || ((arg_0 == 121) && (arg_1 == 0)) || ((arg_0 == 121) && (arg_1 == 1)) || ((arg_0 == 121) && (arg_1 == 2)) || ((arg_0 == 221) && (arg_1 == 0)) || ((arg_0 == 221) && (arg_1 == 1)) || ((arg_0 == 221) && (arg_1 == 2)) || ((arg_0 == 112) && (arg_1 == 0)) || ((arg_0 == 112) && (arg_1 == 1)) || ((arg_0 == 112) && (arg_1 == 2)) || ((arg_0 == 212) && (arg_1 == 0)) || ((arg_0 == 212) && (arg_1 == 1)) || ((arg_0 == 212) && (arg_1 == 2)) || ((arg_0 == 122) && (arg_1 == 0)) || ((arg_0 == 122) && (arg_1 == 1)) || ((arg_0 == 122) && (arg_1 == 2)) || ((arg_0 == 222) && (arg_1 == 0)) || ((arg_0 == 222) && (arg_1 == 1)) || ((arg_0 == 222) && (arg_1 == 2)) || ((arg_0 == 1111) && (arg_1 == 2)) || ((arg_0 == 2111) && (arg_1 == 2)) || ((arg_0 == 1211) && (arg_1 == 2)) || ((arg_0 == 2211) && (arg_1 == 2)) || ((arg_0 == 1121) && (arg_1 == 2)) || ((arg_0 == 2121) && (arg_1 == 2)) || ((arg_0 == 1221) && (arg_1 == 2)) || ((arg_0 == 2221) && (arg_1 == 2)) || ((arg_0 == 1112) && (arg_1 == 2)) || ((arg_0 == 2112) && (arg_1 == 2)) || ((arg_0 == 1212) && (arg_1 == 2)) || ((arg_0 == 2212) && (arg_1 == 2)) || ((arg_0 == 1122) && (arg_1 == 2)) || ((arg_0 == 2122) && (arg_1 == 2)) || ((arg_0 == 1222) && (arg_1 == 2)) || ((arg_0 == 2222) && (arg_1 == 2))));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 0) && (arg_1 == 1) && (result_value == 8)) || ((arg_0 == 0) && (arg_1 == 2) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 0) && (result_value == 44)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 84)) || ((arg_0 == 1) && (arg_1 == 2) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 48)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 88)) || ((arg_0 == 2) && (arg_1 == 2) && (result_value == 3)) || ((arg_0 == 11) && (arg_1 == 0) && (result_value == 444)) || ((arg_0 == 11) && (arg_1 == 1) && (result_value == 844)) || ((arg_0 == 11) && (arg_1 == 2) && (result_value == 6)) || ((arg_0 == 21) && (arg_1 == 0) && (result_value == 484)) || ((arg_0 == 21) && (arg_1 == 1) && (result_value == 884)) || ((arg_0 == 21) && (arg_1 == 2) && (result_value == 10)) || ((arg_0 == 12) && (arg_1 == 0) && (result_value == 448)) || ((arg_0 == 12) && (arg_1 == 1) && (result_value == 848)) || ((arg_0 == 12) && (arg_1 == 2) && (result_value == 7)) || ((arg_0 == 22) && (arg_1 == 0) && (result_value == 488)) || ((arg_0 == 22) && (arg_1 == 1) && (result_value == 888)) || ((arg_0 == 22) && (arg_1 == 2) && (result_value == 11)) || ((arg_0 == 111) && (arg_1 == 0) && (result_value == 4444)) || ((arg_0 == 111) && (arg_1 == 1) && (result_value == 8444)) || ((arg_0 == 111) && (arg_1 == 2) && (result_value == 46)) || ((arg_0 == 211) && (arg_1 == 0) && (result_value == 4844)) || ((arg_0 == 211) && (arg_1 == 1) && (result_value == 8844)) || ((arg_0 == 211) && (arg_1 == 2) && (result_value == 86)) || ((arg_0 == 121) && (arg_1 == 0) && (result_value == 4484)) || ((arg_0 == 121) && (arg_1 == 1) && (result_value == 8484)) || ((arg_0 == 121) && (arg_1 == 2) && (result_value == 50)) || ((arg_0 == 221) && (arg_1 == 0) && (result_value == 4884)) || ((arg_0 == 221) && (arg_1 == 1) && (result_value == 8884)) || ((arg_0 == 221) && (arg_1 == 2) && (result_value == 90)) || ((arg_0 == 112) && (arg_1 == 0) && (result_value == 4448)) || ((arg_0 == 112) && (arg_1 == 1) && (result_value == 8448)) || ((arg_0 == 112) && (arg_1 == 2) && (result_value == 47)) || ((arg_0 == 212) && (arg_1 == 0) && (result_value == 4848)) || ((arg_0 == 212) && (arg_1 == 1) && (result_value == 8848)) || ((arg_0 == 212) && (arg_1 == 2) && (result_value == 87)) || ((arg_0 == 122) && (arg_1 == 0) && (result_value == 4488)) || ((arg_0 == 122) && (arg_1 == 1) && (result_value == 8488)) || ((arg_0 == 122) && (arg_1 == 2) && (result_value == 51)) || ((arg_0 == 222) && (arg_1 == 0) && (result_value == 4888)) || ((arg_0 == 222) && (arg_1 == 1) && (result_value == 8888)) || ((arg_0 == 222) && (arg_1 == 2) && (result_value == 91)) || ((arg_0 == 1111) && (arg_1 == 2) && (result_value == 446)) || ((arg_0 == 2111) && (arg_1 == 2) && (result_value == 846)) || ((arg_0 == 1211) && (arg_1 == 2) && (result_value == 486)) || ((arg_0 == 2211) && (arg_1 == 2) && (result_value == 886)) || ((arg_0 == 1121) && (arg_1 == 2) && (result_value == 450)) || ((arg_0 == 2121) && (arg_1 == 2) && (result_value == 850)) || ((arg_0 == 1221) && (arg_1 == 2) && (result_value == 490)) || ((arg_0 == 2221) && (arg_1 == 2) && (result_value == 890)) || ((arg_0 == 1112) && (arg_1 == 2) && (result_value == 447)) || ((arg_0 == 2112) && (arg_1 == 2) && (result_value == 847)) || ((arg_0 == 1212) && (arg_1 == 2) && (result_value == 487)) || ((arg_0 == 2212) && (arg_1 == 2) && (result_value == 887)) || ((arg_0 == 1122) && (arg_1 == 2) && (result_value == 451)) || ((arg_0 == 2122) && (arg_1 == 2) && (result_value == 851)) || ((arg_0 == 1222) && (arg_1 == 2) && (result_value == 491)) || ((arg_0 == 2222) && (arg_1 == 2) && (result_value == 891))))));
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
  result_value := 0;
  result_error := 0;
  if ((arg_1 < 2)) {
    tmp_0 := (arg_1 + 1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := tmp_0;
    if ((arg_0 < 10)) {
      if ((arg_0 == 0)) {
        tmp_2 := (4 * tmp_1);
        if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
        result_value := tmp_2;
        return;
      } else {
        tmp_3 := (10 * tmp_1);
        if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
        tmp_4 := (arg_0 + tmp_3);
        if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
        tmp_5 := (4 * tmp_4);
        if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
        result_value := tmp_5;
        return;
      }
    } else {
    }
    if ((arg_0 < 100)) {
      tmp_6 := (100 * tmp_1);
      if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_7 := (arg_0 + tmp_6);
      if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_8 := (4 * tmp_7);
      if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_8;
      return;
    } else {
      tmp_9 := (1000 * tmp_1);
      if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_10 := (arg_0 + tmp_9);
      if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
      tmp_11 := (4 * tmp_10);
      if (!(-9223372036854775808 <= tmp_11 && tmp_11 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_11;
      return;
    }
  } else {
  }
  if ((arg_0 == 0)) {
    result_value := 1;
    return;
  } else {
  }
  if ((arg_0 < 10)) {
    tmp_12 := (arg_0 + 1);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_12;
    return;
  } else {
  }
  if ((arg_0 < 100)) {
    if (10 == 0) { result_error := 2; return; }
    tmp_13 := quotient(arg_0, 10);
    if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_14 := tmp_13;
    tmp_15 := (10 * tmp_14);
    if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_16 := (arg_0 - tmp_15);
    if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_17 := (4 * tmp_16);
    if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_18 := (tmp_17 + tmp_14);
    if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_19 := (tmp_18 + 1);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_19;
    return;
  } else {
  }
  if ((arg_0 < 1000)) {
    if (100 == 0) { result_error := 2; return; }
    tmp_20 := quotient(arg_0, 100);
    if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_21 := tmp_20;
    tmp_22 := (100 * tmp_21);
    if (!(-9223372036854775808 <= tmp_22 && tmp_22 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_23 := (arg_0 - tmp_22);
    if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_24 := (4 * tmp_23);
    if (!(-9223372036854775808 <= tmp_24 && tmp_24 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_25 := (tmp_24 + tmp_21);
    if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_26 := (tmp_25 + 1);
    if (!(-9223372036854775808 <= tmp_26 && tmp_26 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_26;
    return;
  } else {
    if (1000 == 0) { result_error := 2; return; }
    tmp_27 := quotient(arg_0, 1000);
    if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_28 := tmp_27;
    tmp_29 := (1000 * tmp_28);
    if (!(-9223372036854775808 <= tmp_29 && tmp_29 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_30 := (arg_0 - tmp_29);
    if (!(-9223372036854775808 <= tmp_30 && tmp_30 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_31 := (4 * tmp_30);
    if (!(-9223372036854775808 <= tmp_31 && tmp_31 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_32 := (tmp_31 + tmp_28);
    if (!(-9223372036854775808 <= tmp_32 && tmp_32 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_33 := (tmp_32 + 1);
    if (!(-9223372036854775808 <= tmp_33 && tmp_33 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_33;
    return;
  }
  assert false;
}

procedure required_body_function_badba128190848ebab793f6edc71b57d8d043083cd14d376bcdcfb8bb6cfe92e(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires ((((arg_0 == 0) && (arg_1 == 0)) || ((arg_0 == 0) && (arg_1 == 1)) || ((arg_0 == 0) && (arg_1 == 2)) || ((arg_0 == 1) && (arg_1 == 0)) || ((arg_0 == 1) && (arg_1 == 1)) || ((arg_0 == 1) && (arg_1 == 2)) || ((arg_0 == 2) && (arg_1 == 0)) || ((arg_0 == 2) && (arg_1 == 1)) || ((arg_0 == 2) && (arg_1 == 2)) || ((arg_0 == 11) && (arg_1 == 0)) || ((arg_0 == 11) && (arg_1 == 1)) || ((arg_0 == 11) && (arg_1 == 2)) || ((arg_0 == 21) && (arg_1 == 0)) || ((arg_0 == 21) && (arg_1 == 1)) || ((arg_0 == 21) && (arg_1 == 2)) || ((arg_0 == 12) && (arg_1 == 0)) || ((arg_0 == 12) && (arg_1 == 1)) || ((arg_0 == 12) && (arg_1 == 2)) || ((arg_0 == 22) && (arg_1 == 0)) || ((arg_0 == 22) && (arg_1 == 1)) || ((arg_0 == 22) && (arg_1 == 2)) || ((arg_0 == 111) && (arg_1 == 0)) || ((arg_0 == 111) && (arg_1 == 1)) || ((arg_0 == 111) && (arg_1 == 2)) || ((arg_0 == 211) && (arg_1 == 0)) || ((arg_0 == 211) && (arg_1 == 1)) || ((arg_0 == 211) && (arg_1 == 2)) || ((arg_0 == 121) && (arg_1 == 0)) || ((arg_0 == 121) && (arg_1 == 1)) || ((arg_0 == 121) && (arg_1 == 2)) || ((arg_0 == 221) && (arg_1 == 0)) || ((arg_0 == 221) && (arg_1 == 1)) || ((arg_0 == 221) && (arg_1 == 2)) || ((arg_0 == 112) && (arg_1 == 0)) || ((arg_0 == 112) && (arg_1 == 1)) || ((arg_0 == 112) && (arg_1 == 2)) || ((arg_0 == 212) && (arg_1 == 0)) || ((arg_0 == 212) && (arg_1 == 1)) || ((arg_0 == 212) && (arg_1 == 2)) || ((arg_0 == 122) && (arg_1 == 0)) || ((arg_0 == 122) && (arg_1 == 1)) || ((arg_0 == 122) && (arg_1 == 2)) || ((arg_0 == 222) && (arg_1 == 0)) || ((arg_0 == 222) && (arg_1 == 1)) || ((arg_0 == 222) && (arg_1 == 2)) || ((arg_0 == 1111) && (arg_1 == 2)) || ((arg_0 == 2111) && (arg_1 == 2)) || ((arg_0 == 1211) && (arg_1 == 2)) || ((arg_0 == 2211) && (arg_1 == 2)) || ((arg_0 == 1121) && (arg_1 == 2)) || ((arg_0 == 2121) && (arg_1 == 2)) || ((arg_0 == 1221) && (arg_1 == 2)) || ((arg_0 == 2221) && (arg_1 == 2)) || ((arg_0 == 1112) && (arg_1 == 2)) || ((arg_0 == 2112) && (arg_1 == 2)) || ((arg_0 == 1212) && (arg_1 == 2)) || ((arg_0 == 2212) && (arg_1 == 2)) || ((arg_0 == 1122) && (arg_1 == 2)) || ((arg_0 == 2122) && (arg_1 == 2)) || ((arg_0 == 1222) && (arg_1 == 2)) || ((arg_0 == 2222) && (arg_1 == 2))));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 0) && (arg_1 == 1) && (result_value == 8)) || ((arg_0 == 0) && (arg_1 == 2) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 0) && (result_value == 44)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 84)) || ((arg_0 == 1) && (arg_1 == 2) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 48)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 88)) || ((arg_0 == 2) && (arg_1 == 2) && (result_value == 3)) || ((arg_0 == 11) && (arg_1 == 0) && (result_value == 444)) || ((arg_0 == 11) && (arg_1 == 1) && (result_value == 844)) || ((arg_0 == 11) && (arg_1 == 2) && (result_value == 6)) || ((arg_0 == 21) && (arg_1 == 0) && (result_value == 484)) || ((arg_0 == 21) && (arg_1 == 1) && (result_value == 884)) || ((arg_0 == 21) && (arg_1 == 2) && (result_value == 10)) || ((arg_0 == 12) && (arg_1 == 0) && (result_value == 448)) || ((arg_0 == 12) && (arg_1 == 1) && (result_value == 848)) || ((arg_0 == 12) && (arg_1 == 2) && (result_value == 7)) || ((arg_0 == 22) && (arg_1 == 0) && (result_value == 488)) || ((arg_0 == 22) && (arg_1 == 1) && (result_value == 888)) || ((arg_0 == 22) && (arg_1 == 2) && (result_value == 11)) || ((arg_0 == 111) && (arg_1 == 0) && (result_value == 4444)) || ((arg_0 == 111) && (arg_1 == 1) && (result_value == 8444)) || ((arg_0 == 111) && (arg_1 == 2) && (result_value == 46)) || ((arg_0 == 211) && (arg_1 == 0) && (result_value == 4844)) || ((arg_0 == 211) && (arg_1 == 1) && (result_value == 8844)) || ((arg_0 == 211) && (arg_1 == 2) && (result_value == 86)) || ((arg_0 == 121) && (arg_1 == 0) && (result_value == 4484)) || ((arg_0 == 121) && (arg_1 == 1) && (result_value == 8484)) || ((arg_0 == 121) && (arg_1 == 2) && (result_value == 50)) || ((arg_0 == 221) && (arg_1 == 0) && (result_value == 4884)) || ((arg_0 == 221) && (arg_1 == 1) && (result_value == 8884)) || ((arg_0 == 221) && (arg_1 == 2) && (result_value == 90)) || ((arg_0 == 112) && (arg_1 == 0) && (result_value == 4448)) || ((arg_0 == 112) && (arg_1 == 1) && (result_value == 8448)) || ((arg_0 == 112) && (arg_1 == 2) && (result_value == 47)) || ((arg_0 == 212) && (arg_1 == 0) && (result_value == 4848)) || ((arg_0 == 212) && (arg_1 == 1) && (result_value == 8848)) || ((arg_0 == 212) && (arg_1 == 2) && (result_value == 87)) || ((arg_0 == 122) && (arg_1 == 0) && (result_value == 4488)) || ((arg_0 == 122) && (arg_1 == 1) && (result_value == 8488)) || ((arg_0 == 122) && (arg_1 == 2) && (result_value == 51)) || ((arg_0 == 222) && (arg_1 == 0) && (result_value == 4888)) || ((arg_0 == 222) && (arg_1 == 1) && (result_value == 8888)) || ((arg_0 == 222) && (arg_1 == 2) && (result_value == 91)) || ((arg_0 == 1111) && (arg_1 == 2) && (result_value == 446)) || ((arg_0 == 2111) && (arg_1 == 2) && (result_value == 846)) || ((arg_0 == 1211) && (arg_1 == 2) && (result_value == 486)) || ((arg_0 == 2211) && (arg_1 == 2) && (result_value == 886)) || ((arg_0 == 1121) && (arg_1 == 2) && (result_value == 450)) || ((arg_0 == 2121) && (arg_1 == 2) && (result_value == 850)) || ((arg_0 == 1221) && (arg_1 == 2) && (result_value == 490)) || ((arg_0 == 2221) && (arg_1 == 2) && (result_value == 890)) || ((arg_0 == 1112) && (arg_1 == 2) && (result_value == 447)) || ((arg_0 == 2112) && (arg_1 == 2) && (result_value == 847)) || ((arg_0 == 1212) && (arg_1 == 2) && (result_value == 487)) || ((arg_0 == 2212) && (arg_1 == 2) && (result_value == 887)) || ((arg_0 == 1122) && (arg_1 == 2) && (result_value == 451)) || ((arg_0 == 2122) && (arg_1 == 2) && (result_value == 851)) || ((arg_0 == 1222) && (arg_1 == 2) && (result_value == 491)) || ((arg_0 == 2222) && (arg_1 == 2) && (result_value == 891))))));

procedure refinement_function_badba128190848ebab793f6edc71b57d8d043083cd14d376bcdcfb8bb6cfe92e(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires ((((arg_0 == 0) && (arg_1 == 0)) || ((arg_0 == 0) && (arg_1 == 1)) || ((arg_0 == 0) && (arg_1 == 2)) || ((arg_0 == 1) && (arg_1 == 0)) || ((arg_0 == 1) && (arg_1 == 1)) || ((arg_0 == 1) && (arg_1 == 2)) || ((arg_0 == 2) && (arg_1 == 0)) || ((arg_0 == 2) && (arg_1 == 1)) || ((arg_0 == 2) && (arg_1 == 2)) || ((arg_0 == 11) && (arg_1 == 0)) || ((arg_0 == 11) && (arg_1 == 1)) || ((arg_0 == 11) && (arg_1 == 2)) || ((arg_0 == 21) && (arg_1 == 0)) || ((arg_0 == 21) && (arg_1 == 1)) || ((arg_0 == 21) && (arg_1 == 2)) || ((arg_0 == 12) && (arg_1 == 0)) || ((arg_0 == 12) && (arg_1 == 1)) || ((arg_0 == 12) && (arg_1 == 2)) || ((arg_0 == 22) && (arg_1 == 0)) || ((arg_0 == 22) && (arg_1 == 1)) || ((arg_0 == 22) && (arg_1 == 2)) || ((arg_0 == 111) && (arg_1 == 0)) || ((arg_0 == 111) && (arg_1 == 1)) || ((arg_0 == 111) && (arg_1 == 2)) || ((arg_0 == 211) && (arg_1 == 0)) || ((arg_0 == 211) && (arg_1 == 1)) || ((arg_0 == 211) && (arg_1 == 2)) || ((arg_0 == 121) && (arg_1 == 0)) || ((arg_0 == 121) && (arg_1 == 1)) || ((arg_0 == 121) && (arg_1 == 2)) || ((arg_0 == 221) && (arg_1 == 0)) || ((arg_0 == 221) && (arg_1 == 1)) || ((arg_0 == 221) && (arg_1 == 2)) || ((arg_0 == 112) && (arg_1 == 0)) || ((arg_0 == 112) && (arg_1 == 1)) || ((arg_0 == 112) && (arg_1 == 2)) || ((arg_0 == 212) && (arg_1 == 0)) || ((arg_0 == 212) && (arg_1 == 1)) || ((arg_0 == 212) && (arg_1 == 2)) || ((arg_0 == 122) && (arg_1 == 0)) || ((arg_0 == 122) && (arg_1 == 1)) || ((arg_0 == 122) && (arg_1 == 2)) || ((arg_0 == 222) && (arg_1 == 0)) || ((arg_0 == 222) && (arg_1 == 1)) || ((arg_0 == 222) && (arg_1 == 2)) || ((arg_0 == 1111) && (arg_1 == 2)) || ((arg_0 == 2111) && (arg_1 == 2)) || ((arg_0 == 1211) && (arg_1 == 2)) || ((arg_0 == 2211) && (arg_1 == 2)) || ((arg_0 == 1121) && (arg_1 == 2)) || ((arg_0 == 2121) && (arg_1 == 2)) || ((arg_0 == 1221) && (arg_1 == 2)) || ((arg_0 == 2221) && (arg_1 == 2)) || ((arg_0 == 1112) && (arg_1 == 2)) || ((arg_0 == 2112) && (arg_1 == 2)) || ((arg_0 == 1212) && (arg_1 == 2)) || ((arg_0 == 2212) && (arg_1 == 2)) || ((arg_0 == 1122) && (arg_1 == 2)) || ((arg_0 == 2122) && (arg_1 == 2)) || ((arg_0 == 1222) && (arg_1 == 2)) || ((arg_0 == 2222) && (arg_1 == 2))));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((arg_0 == 0) && (arg_1 == 0)) || ((arg_0 == 0) && (arg_1 == 1)) || ((arg_0 == 0) && (arg_1 == 2)) || ((arg_0 == 1) && (arg_1 == 0)) || ((arg_0 == 1) && (arg_1 == 1)) || ((arg_0 == 1) && (arg_1 == 2)) || ((arg_0 == 2) && (arg_1 == 0)) || ((arg_0 == 2) && (arg_1 == 1)) || ((arg_0 == 2) && (arg_1 == 2)) || ((arg_0 == 11) && (arg_1 == 0)) || ((arg_0 == 11) && (arg_1 == 1)) || ((arg_0 == 11) && (arg_1 == 2)) || ((arg_0 == 21) && (arg_1 == 0)) || ((arg_0 == 21) && (arg_1 == 1)) || ((arg_0 == 21) && (arg_1 == 2)) || ((arg_0 == 12) && (arg_1 == 0)) || ((arg_0 == 12) && (arg_1 == 1)) || ((arg_0 == 12) && (arg_1 == 2)) || ((arg_0 == 22) && (arg_1 == 0)) || ((arg_0 == 22) && (arg_1 == 1)) || ((arg_0 == 22) && (arg_1 == 2)) || ((arg_0 == 111) && (arg_1 == 0)) || ((arg_0 == 111) && (arg_1 == 1)) || ((arg_0 == 111) && (arg_1 == 2)) || ((arg_0 == 211) && (arg_1 == 0)) || ((arg_0 == 211) && (arg_1 == 1)) || ((arg_0 == 211) && (arg_1 == 2)) || ((arg_0 == 121) && (arg_1 == 0)) || ((arg_0 == 121) && (arg_1 == 1)) || ((arg_0 == 121) && (arg_1 == 2)) || ((arg_0 == 221) && (arg_1 == 0)) || ((arg_0 == 221) && (arg_1 == 1)) || ((arg_0 == 221) && (arg_1 == 2)) || ((arg_0 == 112) && (arg_1 == 0)) || ((arg_0 == 112) && (arg_1 == 1)) || ((arg_0 == 112) && (arg_1 == 2)) || ((arg_0 == 212) && (arg_1 == 0)) || ((arg_0 == 212) && (arg_1 == 1)) || ((arg_0 == 212) && (arg_1 == 2)) || ((arg_0 == 122) && (arg_1 == 0)) || ((arg_0 == 122) && (arg_1 == 1)) || ((arg_0 == 122) && (arg_1 == 2)) || ((arg_0 == 222) && (arg_1 == 0)) || ((arg_0 == 222) && (arg_1 == 1)) || ((arg_0 == 222) && (arg_1 == 2)) || ((arg_0 == 1111) && (arg_1 == 2)) || ((arg_0 == 2111) && (arg_1 == 2)) || ((arg_0 == 1211) && (arg_1 == 2)) || ((arg_0 == 2211) && (arg_1 == 2)) || ((arg_0 == 1121) && (arg_1 == 2)) || ((arg_0 == 2121) && (arg_1 == 2)) || ((arg_0 == 1221) && (arg_1 == 2)) || ((arg_0 == 2221) && (arg_1 == 2)) || ((arg_0 == 1112) && (arg_1 == 2)) || ((arg_0 == 2112) && (arg_1 == 2)) || ((arg_0 == 1212) && (arg_1 == 2)) || ((arg_0 == 2212) && (arg_1 == 2)) || ((arg_0 == 1122) && (arg_1 == 2)) || ((arg_0 == 2122) && (arg_1 == 2)) || ((arg_0 == 1222) && (arg_1 == 2)) || ((arg_0 == 2222) && (arg_1 == 2))));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 0) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 0) && (arg_1 == 1) && (result_value == 8)) || ((arg_0 == 0) && (arg_1 == 2) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 0) && (result_value == 44)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 84)) || ((arg_0 == 1) && (arg_1 == 2) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 48)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 88)) || ((arg_0 == 2) && (arg_1 == 2) && (result_value == 3)) || ((arg_0 == 11) && (arg_1 == 0) && (result_value == 444)) || ((arg_0 == 11) && (arg_1 == 1) && (result_value == 844)) || ((arg_0 == 11) && (arg_1 == 2) && (result_value == 6)) || ((arg_0 == 21) && (arg_1 == 0) && (result_value == 484)) || ((arg_0 == 21) && (arg_1 == 1) && (result_value == 884)) || ((arg_0 == 21) && (arg_1 == 2) && (result_value == 10)) || ((arg_0 == 12) && (arg_1 == 0) && (result_value == 448)) || ((arg_0 == 12) && (arg_1 == 1) && (result_value == 848)) || ((arg_0 == 12) && (arg_1 == 2) && (result_value == 7)) || ((arg_0 == 22) && (arg_1 == 0) && (result_value == 488)) || ((arg_0 == 22) && (arg_1 == 1) && (result_value == 888)) || ((arg_0 == 22) && (arg_1 == 2) && (result_value == 11)) || ((arg_0 == 111) && (arg_1 == 0) && (result_value == 4444)) || ((arg_0 == 111) && (arg_1 == 1) && (result_value == 8444)) || ((arg_0 == 111) && (arg_1 == 2) && (result_value == 46)) || ((arg_0 == 211) && (arg_1 == 0) && (result_value == 4844)) || ((arg_0 == 211) && (arg_1 == 1) && (result_value == 8844)) || ((arg_0 == 211) && (arg_1 == 2) && (result_value == 86)) || ((arg_0 == 121) && (arg_1 == 0) && (result_value == 4484)) || ((arg_0 == 121) && (arg_1 == 1) && (result_value == 8484)) || ((arg_0 == 121) && (arg_1 == 2) && (result_value == 50)) || ((arg_0 == 221) && (arg_1 == 0) && (result_value == 4884)) || ((arg_0 == 221) && (arg_1 == 1) && (result_value == 8884)) || ((arg_0 == 221) && (arg_1 == 2) && (result_value == 90)) || ((arg_0 == 112) && (arg_1 == 0) && (result_value == 4448)) || ((arg_0 == 112) && (arg_1 == 1) && (result_value == 8448)) || ((arg_0 == 112) && (arg_1 == 2) && (result_value == 47)) || ((arg_0 == 212) && (arg_1 == 0) && (result_value == 4848)) || ((arg_0 == 212) && (arg_1 == 1) && (result_value == 8848)) || ((arg_0 == 212) && (arg_1 == 2) && (result_value == 87)) || ((arg_0 == 122) && (arg_1 == 0) && (result_value == 4488)) || ((arg_0 == 122) && (arg_1 == 1) && (result_value == 8488)) || ((arg_0 == 122) && (arg_1 == 2) && (result_value == 51)) || ((arg_0 == 222) && (arg_1 == 0) && (result_value == 4888)) || ((arg_0 == 222) && (arg_1 == 1) && (result_value == 8888)) || ((arg_0 == 222) && (arg_1 == 2) && (result_value == 91)) || ((arg_0 == 1111) && (arg_1 == 2) && (result_value == 446)) || ((arg_0 == 2111) && (arg_1 == 2) && (result_value == 846)) || ((arg_0 == 1211) && (arg_1 == 2) && (result_value == 486)) || ((arg_0 == 2211) && (arg_1 == 2) && (result_value == 886)) || ((arg_0 == 1121) && (arg_1 == 2) && (result_value == 450)) || ((arg_0 == 2121) && (arg_1 == 2) && (result_value == 850)) || ((arg_0 == 1221) && (arg_1 == 2) && (result_value == 490)) || ((arg_0 == 2221) && (arg_1 == 2) && (result_value == 890)) || ((arg_0 == 1112) && (arg_1 == 2) && (result_value == 447)) || ((arg_0 == 2112) && (arg_1 == 2) && (result_value == 847)) || ((arg_0 == 1212) && (arg_1 == 2) && (result_value == 487)) || ((arg_0 == 2212) && (arg_1 == 2) && (result_value == 887)) || ((arg_0 == 1122) && (arg_1 == 2) && (result_value == 451)) || ((arg_0 == 2122) && (arg_1 == 2) && (result_value == 851)) || ((arg_0 == 1222) && (arg_1 == 2) && (result_value == 491)) || ((arg_0 == 2222) && (arg_1 == 2) && (result_value == 891))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 0) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 0) && (arg_1 == 1) && (result_value == 8)) || ((arg_0 == 0) && (arg_1 == 2) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 0) && (result_value == 44)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 84)) || ((arg_0 == 1) && (arg_1 == 2) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 48)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 88)) || ((arg_0 == 2) && (arg_1 == 2) && (result_value == 3)) || ((arg_0 == 11) && (arg_1 == 0) && (result_value == 444)) || ((arg_0 == 11) && (arg_1 == 1) && (result_value == 844)) || ((arg_0 == 11) && (arg_1 == 2) && (result_value == 6)) || ((arg_0 == 21) && (arg_1 == 0) && (result_value == 484)) || ((arg_0 == 21) && (arg_1 == 1) && (result_value == 884)) || ((arg_0 == 21) && (arg_1 == 2) && (result_value == 10)) || ((arg_0 == 12) && (arg_1 == 0) && (result_value == 448)) || ((arg_0 == 12) && (arg_1 == 1) && (result_value == 848)) || ((arg_0 == 12) && (arg_1 == 2) && (result_value == 7)) || ((arg_0 == 22) && (arg_1 == 0) && (result_value == 488)) || ((arg_0 == 22) && (arg_1 == 1) && (result_value == 888)) || ((arg_0 == 22) && (arg_1 == 2) && (result_value == 11)) || ((arg_0 == 111) && (arg_1 == 0) && (result_value == 4444)) || ((arg_0 == 111) && (arg_1 == 1) && (result_value == 8444)) || ((arg_0 == 111) && (arg_1 == 2) && (result_value == 46)) || ((arg_0 == 211) && (arg_1 == 0) && (result_value == 4844)) || ((arg_0 == 211) && (arg_1 == 1) && (result_value == 8844)) || ((arg_0 == 211) && (arg_1 == 2) && (result_value == 86)) || ((arg_0 == 121) && (arg_1 == 0) && (result_value == 4484)) || ((arg_0 == 121) && (arg_1 == 1) && (result_value == 8484)) || ((arg_0 == 121) && (arg_1 == 2) && (result_value == 50)) || ((arg_0 == 221) && (arg_1 == 0) && (result_value == 4884)) || ((arg_0 == 221) && (arg_1 == 1) && (result_value == 8884)) || ((arg_0 == 221) && (arg_1 == 2) && (result_value == 90)) || ((arg_0 == 112) && (arg_1 == 0) && (result_value == 4448)) || ((arg_0 == 112) && (arg_1 == 1) && (result_value == 8448)) || ((arg_0 == 112) && (arg_1 == 2) && (result_value == 47)) || ((arg_0 == 212) && (arg_1 == 0) && (result_value == 4848)) || ((arg_0 == 212) && (arg_1 == 1) && (result_value == 8848)) || ((arg_0 == 212) && (arg_1 == 2) && (result_value == 87)) || ((arg_0 == 122) && (arg_1 == 0) && (result_value == 4488)) || ((arg_0 == 122) && (arg_1 == 1) && (result_value == 8488)) || ((arg_0 == 122) && (arg_1 == 2) && (result_value == 51)) || ((arg_0 == 222) && (arg_1 == 0) && (result_value == 4888)) || ((arg_0 == 222) && (arg_1 == 1) && (result_value == 8888)) || ((arg_0 == 222) && (arg_1 == 2) && (result_value == 91)) || ((arg_0 == 1111) && (arg_1 == 2) && (result_value == 446)) || ((arg_0 == 2111) && (arg_1 == 2) && (result_value == 846)) || ((arg_0 == 1211) && (arg_1 == 2) && (result_value == 486)) || ((arg_0 == 2211) && (arg_1 == 2) && (result_value == 886)) || ((arg_0 == 1121) && (arg_1 == 2) && (result_value == 450)) || ((arg_0 == 2121) && (arg_1 == 2) && (result_value == 850)) || ((arg_0 == 1221) && (arg_1 == 2) && (result_value == 490)) || ((arg_0 == 2221) && (arg_1 == 2) && (result_value == 890)) || ((arg_0 == 1112) && (arg_1 == 2) && (result_value == 447)) || ((arg_0 == 2112) && (arg_1 == 2) && (result_value == 847)) || ((arg_0 == 1212) && (arg_1 == 2) && (result_value == 487)) || ((arg_0 == 2212) && (arg_1 == 2) && (result_value == 887)) || ((arg_0 == 1122) && (arg_1 == 2) && (result_value == 451)) || ((arg_0 == 2122) && (arg_1 == 2) && (result_value == 851)) || ((arg_0 == 1222) && (arg_1 == 2) && (result_value == 491)) || ((arg_0 == 2222) && (arg_1 == 2) && (result_value == 891))))));
}
