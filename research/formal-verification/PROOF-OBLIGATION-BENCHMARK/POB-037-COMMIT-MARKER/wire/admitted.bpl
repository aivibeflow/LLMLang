function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_0de2dfec9d1b0c80512c62daf4178fb85f03cc6ab5ff4766b13ed6e837fdc97c(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  if ((arg_2 == 2)) {
    if ((arg_0 == 1)) {
      tmp_0 := (arg_1 + 5);
      if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_0;
      return;
    } else {
    }
  } else {
  }
  if ((arg_2 >= 1)) {
    tmp_1 := (arg_1 + 1);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  result_value := arg_1;
  return;
  assert false;
}

procedure required_body_function_0de2dfec9d1b0c80512c62daf4178fb85f03cc6ab5ff4766b13ed6e837fdc97c(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));

procedure refinement_function_0de2dfec9d1b0c80512c62daf4178fb85f03cc6ab5ff4766b13ed6e837fdc97c(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
}

procedure domain_public_function_0de2dfec9d1b0c80512c62daf4178fb85f03cc6ab5ff4766b13ed6e837fdc97c(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_0de2dfec9d1b0c80512c62daf4178fb85f03cc6ab5ff4766b13ed6e837fdc97c(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_76b0d7dcd209c6a357c91a782af2ceb06407557c8b5730074fa424f7b76ad66c(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_2 == 2) && (result_value == (arg_1 + 5))) || ((arg_2 < 2) && (result_value == arg_1))) && (((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_2 == 2)) {
    if ((arg_0 == 1)) {
      tmp_0 := (arg_1 + 5);
      if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_0;
      return;
    } else {
    }
  } else {
  }
  result_value := arg_1;
  return;
  assert false;
}

procedure required_body_function_76b0d7dcd209c6a357c91a782af2ceb06407557c8b5730074fa424f7b76ad66c(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_2 == 2) && (result_value == (arg_1 + 5))) || ((arg_2 < 2) && (result_value == arg_1))) && (((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));

procedure refinement_function_76b0d7dcd209c6a357c91a782af2ceb06407557c8b5730074fa424f7b76ad66c(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_2 == 2) && (result_value == (arg_1 + 5))) || ((arg_2 < 2) && (result_value == arg_1))) && (((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_2 == 2) && (result_value == (arg_1 + 5))) || ((arg_2 < 2) && (result_value == arg_1))) && (((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
}

procedure domain_public_function_76b0d7dcd209c6a357c91a782af2ceb06407557c8b5730074fa424f7b76ad66c(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_76b0d7dcd209c6a357c91a782af2ceb06407557c8b5730074fa424f7b76ad66c(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_9ea18c72f4c7a73351133aeb9fe2319046224d64dbbb4d22f3cc42ca4bf5affb(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_2 == 2) && (result_value == (arg_1 + 5))) || ((arg_2 < 2) && (result_value == arg_1))) && (((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 0)) {
    result_value := arg_1;
    return;
  } else {
  }
  if ((arg_2 < 2)) {
    result_value := arg_1;
    return;
  } else {
  }
  tmp_0 := (arg_1 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := tmp_0;
  tmp_2 := (4 + tmp_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure required_body_function_9ea18c72f4c7a73351133aeb9fe2319046224d64dbbb4d22f3cc42ca4bf5affb(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_2 == 2) && (result_value == (arg_1 + 5))) || ((arg_2 < 2) && (result_value == arg_1))) && (((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));

procedure refinement_function_9ea18c72f4c7a73351133aeb9fe2319046224d64dbbb4d22f3cc42ca4bf5affb(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_2 == 2) && (result_value == (arg_1 + 5))) || ((arg_2 < 2) && (result_value == arg_1))) && (((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_2 == 2) && (result_value == (arg_1 + 5))) || ((arg_2 < 2) && (result_value == arg_1))) && (((arg_2 == 2) && (result_value >= 4)) || ((arg_2 < 2) && (result_value < 4))))));
}

procedure domain_public_function_9ea18c72f4c7a73351133aeb9fe2319046224d64dbbb4d22f3cc42ca4bf5affb(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_9ea18c72f4c7a73351133aeb9fe2319046224d64dbbb4d22f3cc42ca4bf5affb(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}
