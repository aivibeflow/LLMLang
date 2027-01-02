function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_1c9b67b91959d2f3bbd17c743b1530aa5bc4e3ae9baa197d9311c2a854eddb15(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))) && ((arg_3 != 0) || (arg_2 != 0) || (result_value == ((((256 * arg_1) + 128) + (20 * (arg_1 + 1))) + 1))) && ((arg_3 != 0) || (arg_2 != 1) || (result_value == ((((256 * arg_1) + 128) + (20 * arg_1)) + 1))) && ((arg_3 != 1) || (result_value == (16 * arg_1))) && ((arg_3 != 2) || (result_value == (((256 * arg_1) + 192) + (16 * arg_1)))) && ((arg_3 != 3) || (result_value == (((256 * arg_1) + 192) + (16 * (arg_1 + 1))))) && ((arg_3 != 4) || (result_value == (((256 * arg_1) + 128) + (16 * (arg_1 + 1))))) && ((arg_3 != 5) || (result_value == (((256 * arg_1) + 192) + (16 * arg_1)))) && ((arg_3 != 6) || (result_value == (((256 * arg_1) + 128) + (16 * arg_1)))))));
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
  result_value := 0;
  result_error := 0;
  if ((arg_0 != 1)) {
    tmp_0 := (20 * arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 + 1);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  if ((arg_3 == 1)) {
    tmp_2 := (16 * arg_1);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_2;
    return;
  } else {
  }
  tmp_3 := arg_1;
  tmp_4 := (256 * tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_5 := (tmp_4 + 128);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := tmp_5;
  if ((arg_3 == 2)) {
    tmp_7 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_8 := (16 * arg_1);
    if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_9 := (tmp_7 + tmp_8);
    if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_9;
    return;
  } else {
  }
  tmp_10 := (arg_1 + 1);
  if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_11 := tmp_10;
  if ((arg_3 == 3)) {
    tmp_12 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_13 := (16 * tmp_11);
    if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_14 := (tmp_12 + tmp_13);
    if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_14;
    return;
  } else {
  }
  if ((arg_3 == 4)) {
    tmp_15 := (16 * tmp_11);
    if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_16 := (tmp_6 + tmp_15);
    if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_16;
    return;
  } else {
  }
  if ((arg_3 == 5)) {
    tmp_17 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_18 := (16 * tmp_3);
    if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_19 := (tmp_17 + tmp_18);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_19;
    return;
  } else {
  }
  if ((arg_3 == 6)) {
    tmp_20 := (16 * tmp_3);
    if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_21 := (tmp_6 + tmp_20);
    if (!(-9223372036854775808 <= tmp_21 && tmp_21 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_21;
    return;
  } else {
  }
  if ((arg_2 == 0)) {
    tmp_22 := (20 * tmp_11);
    if (!(-9223372036854775808 <= tmp_22 && tmp_22 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_23 := (tmp_6 + tmp_22);
    if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_24 := (tmp_23 + 1);
    if (!(-9223372036854775808 <= tmp_24 && tmp_24 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_24;
    return;
  } else {
  }
  tmp_25 := (20 * tmp_3);
  if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_26 := (tmp_6 + tmp_25);
  if (!(-9223372036854775808 <= tmp_26 && tmp_26 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_27 := (tmp_26 + 1);
  if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_27;
  return;
  assert false;
}

procedure required_body_function_1c9b67b91959d2f3bbd17c743b1530aa5bc4e3ae9baa197d9311c2a854eddb15(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))) && ((arg_3 != 0) || (arg_2 != 0) || (result_value == ((((256 * arg_1) + 128) + (20 * (arg_1 + 1))) + 1))) && ((arg_3 != 0) || (arg_2 != 1) || (result_value == ((((256 * arg_1) + 128) + (20 * arg_1)) + 1))) && ((arg_3 != 1) || (result_value == (16 * arg_1))) && ((arg_3 != 2) || (result_value == (((256 * arg_1) + 192) + (16 * arg_1)))) && ((arg_3 != 3) || (result_value == (((256 * arg_1) + 192) + (16 * (arg_1 + 1))))) && ((arg_3 != 4) || (result_value == (((256 * arg_1) + 128) + (16 * (arg_1 + 1))))) && ((arg_3 != 5) || (result_value == (((256 * arg_1) + 192) + (16 * arg_1)))) && ((arg_3 != 6) || (result_value == (((256 * arg_1) + 128) + (16 * arg_1)))))));

procedure refinement_function_1c9b67b91959d2f3bbd17c743b1530aa5bc4e3ae9baa197d9311c2a854eddb15(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))) && ((arg_3 != 0) || (arg_2 != 0) || (result_value == ((((256 * arg_1) + 128) + (20 * (arg_1 + 1))) + 1))) && ((arg_3 != 0) || (arg_2 != 1) || (result_value == ((((256 * arg_1) + 128) + (20 * arg_1)) + 1))) && ((arg_3 != 1) || (result_value == (16 * arg_1))) && ((arg_3 != 2) || (result_value == (((256 * arg_1) + 192) + (16 * arg_1)))) && ((arg_3 != 3) || (result_value == (((256 * arg_1) + 192) + (16 * (arg_1 + 1))))) && ((arg_3 != 4) || (result_value == (((256 * arg_1) + 128) + (16 * (arg_1 + 1))))) && ((arg_3 != 5) || (result_value == (((256 * arg_1) + 192) + (16 * arg_1)))) && ((arg_3 != 6) || (result_value == (((256 * arg_1) + 128) + (16 * arg_1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))) && ((arg_3 != 0) || (arg_2 != 0) || (result_value == ((((256 * arg_1) + 128) + (20 * (arg_1 + 1))) + 1))) && ((arg_3 != 0) || (arg_2 != 1) || (result_value == ((((256 * arg_1) + 128) + (20 * arg_1)) + 1))) && ((arg_3 != 1) || (result_value == (16 * arg_1))) && ((arg_3 != 2) || (result_value == (((256 * arg_1) + 192) + (16 * arg_1)))) && ((arg_3 != 3) || (result_value == (((256 * arg_1) + 192) + (16 * (arg_1 + 1))))) && ((arg_3 != 4) || (result_value == (((256 * arg_1) + 128) + (16 * (arg_1 + 1))))) && ((arg_3 != 5) || (result_value == (((256 * arg_1) + 192) + (16 * arg_1)))) && ((arg_3 != 6) || (result_value == (((256 * arg_1) + 128) + (16 * arg_1)))))));
}

procedure domain_public_function_1c9b67b91959d2f3bbd17c743b1530aa5bc4e3ae9baa197d9311c2a854eddb15(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_1c9b67b91959d2f3bbd17c743b1530aa5bc4e3ae9baa197d9311c2a854eddb15(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_89743f9e58f7341ee9a3ad6f9657488ca1719f7e7fd7738ea0c01870638a025b(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))))));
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
  result_value := 0;
  result_error := 0;
  if ((arg_0 != 1)) {
    tmp_0 := (20 * arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 + 1);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  if ((arg_3 == 1)) {
    tmp_2 := (16 * arg_1);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_2;
    return;
  } else {
  }
  tmp_3 := arg_1;
  tmp_4 := (256 * tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_5 := (tmp_4 + 128);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := tmp_5;
  if ((arg_3 == 2)) {
    tmp_7 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_8 := (16 * arg_1);
    if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_9 := (tmp_7 + tmp_8);
    if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_9;
    return;
  } else {
  }
  tmp_10 := (arg_1 + 1);
  if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_11 := tmp_10;
  if ((arg_3 == 3)) {
    tmp_12 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_13 := (16 * tmp_11);
    if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_14 := (tmp_12 + tmp_13);
    if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_14;
    return;
  } else {
  }
  if ((arg_3 == 4)) {
    tmp_15 := (16 * tmp_11);
    if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_16 := (tmp_6 + tmp_15);
    if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_16;
    return;
  } else {
  }
  if ((arg_3 == 5)) {
    tmp_17 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_18 := (16 * tmp_3);
    if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_19 := (tmp_17 + tmp_18);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_19;
    return;
  } else {
  }
  if ((arg_3 == 6)) {
    tmp_20 := (16 * tmp_3);
    if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_21 := (tmp_6 + tmp_20);
    if (!(-9223372036854775808 <= tmp_21 && tmp_21 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_21;
    return;
  } else {
  }
  if ((arg_2 == 0)) {
    tmp_22 := (20 * tmp_11);
    if (!(-9223372036854775808 <= tmp_22 && tmp_22 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_23 := (tmp_6 + tmp_22);
    if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_24 := (tmp_23 + 1);
    if (!(-9223372036854775808 <= tmp_24 && tmp_24 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_24;
    return;
  } else {
  }
  tmp_25 := (tmp_6 + 64);
  if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_26 := (16 * tmp_11);
  if (!(-9223372036854775808 <= tmp_26 && tmp_26 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_27 := (tmp_25 + tmp_26);
  if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_28 := (4 * tmp_3);
  if (!(-9223372036854775808 <= tmp_28 && tmp_28 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_29 := (tmp_27 + tmp_28);
  if (!(-9223372036854775808 <= tmp_29 && tmp_29 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_30 := (tmp_29 + 1);
  if (!(-9223372036854775808 <= tmp_30 && tmp_30 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_30;
  return;
  assert false;
}

procedure required_body_function_89743f9e58f7341ee9a3ad6f9657488ca1719f7e7fd7738ea0c01870638a025b(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))))));

procedure refinement_function_89743f9e58f7341ee9a3ad6f9657488ca1719f7e7fd7738ea0c01870638a025b(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))))));
}

procedure domain_public_function_89743f9e58f7341ee9a3ad6f9657488ca1719f7e7fd7738ea0c01870638a025b(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_89743f9e58f7341ee9a3ad6f9657488ca1719f7e7fd7738ea0c01870638a025b(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_8a6f74c3e923279396b0674f5c50fc407dbc016789c8096af2dd3cbf3e99595a(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))))));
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
  result_value := 0;
  result_error := 0;
  if ((arg_0 != 1)) {
    tmp_0 := (20 * arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 + 1);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  if ((arg_3 == 1)) {
    tmp_2 := (16 * arg_1);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_2;
    return;
  } else {
  }
  tmp_3 := arg_1;
  tmp_4 := (256 * tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_5 := (tmp_4 + 128);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := tmp_5;
  if ((arg_3 == 2)) {
    tmp_7 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_8 := (16 * arg_1);
    if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_9 := (tmp_7 + tmp_8);
    if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_9;
    return;
  } else {
  }
  tmp_10 := (arg_1 + 1);
  if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_11 := tmp_10;
  if ((arg_3 == 3)) {
    tmp_12 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_13 := (16 * tmp_11);
    if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_14 := (tmp_12 + tmp_13);
    if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_14;
    return;
  } else {
  }
  if ((arg_3 == 4)) {
    tmp_15 := (16 * tmp_11);
    if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_16 := (tmp_6 + tmp_15);
    if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_16;
    return;
  } else {
  }
  if ((arg_3 == 5)) {
    tmp_17 := (tmp_6 + 64);
    if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_18 := (16 * tmp_3);
    if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_19 := (tmp_17 + tmp_18);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_19;
    return;
  } else {
  }
  if ((arg_3 == 6)) {
    tmp_20 := (16 * tmp_3);
    if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_21 := (tmp_6 + tmp_20);
    if (!(-9223372036854775808 <= tmp_21 && tmp_21 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_21;
    return;
  } else {
  }
  if ((arg_2 == 0)) {
    tmp_22 := (20 * tmp_11);
    if (!(-9223372036854775808 <= tmp_22 && tmp_22 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_23 := (tmp_6 + tmp_22);
    if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_24 := (tmp_23 + 1);
    if (!(-9223372036854775808 <= tmp_24 && tmp_24 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_24;
    return;
  } else {
  }
  tmp_25 := (20 * tmp_11);
  if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_26 := (tmp_6 + tmp_25);
  if (!(-9223372036854775808 <= tmp_26 && tmp_26 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_27 := (tmp_26 + 1);
  if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_27;
  return;
  assert false;
}

procedure required_body_function_8a6f74c3e923279396b0674f5c50fc407dbc016789c8096af2dd3cbf3e99595a(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))))));

procedure refinement_function_8a6f74c3e923279396b0674f5c50fc407dbc016789c8096af2dd3cbf3e99595a(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_3 == 1) && (0 <= result_value) && (result_value < 128)) || ((arg_3 != 1) && (((256 * arg_1) + 128) <= result_value) && (result_value < ((256 * arg_1) + 256)))))));
}

procedure domain_public_function_8a6f74c3e923279396b0674f5c50fc407dbc016789c8096af2dd3cbf3e99595a(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_8a6f74c3e923279396b0674f5c50fc407dbc016789c8096af2dd3cbf3e99595a(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((arg_3 != 4) || (arg_2 == 0)) && ((arg_3 != 5) || (arg_2 == 1)) && ((arg_3 != 6) || (arg_2 == 1)) && ((0 <= arg_3) && (arg_3 <= 6)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}
