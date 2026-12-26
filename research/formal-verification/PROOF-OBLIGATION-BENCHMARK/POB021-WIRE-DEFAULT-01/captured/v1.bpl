function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 2)) {
    result_value := -1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_0 := (512 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));

procedure refinement_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
}

procedure domain_public_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_74eba36789d8f272443e1d24c77d86840d999ac6ac8d58ff1ba268f64062cec7(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 2)) {
    result_value := -1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_0 := (4 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_74eba36789d8f272443e1d24c77d86840d999ac6ac8d58ff1ba268f64062cec7(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 5)))));

procedure refinement_function_74eba36789d8f272443e1d24c77d86840d999ac6ac8d58ff1ba268f64062cec7(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 5)))));
}

procedure domain_public_function_74eba36789d8f272443e1d24c77d86840d999ac6ac8d58ff1ba268f64062cec7(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_74eba36789d8f272443e1d24c77d86840d999ac6ac8d58ff1ba268f64062cec7(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_a4f1aed7680ced7ced3e5933c282c69351820bb57a868f8b336c4f195dfa446b(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 2)) {
    result_value := -1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_0 := (512 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_a4f1aed7680ced7ced3e5933c282c69351820bb57a868f8b336c4f195dfa446b(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 1281)))));

procedure refinement_function_a4f1aed7680ced7ced3e5933c282c69351820bb57a868f8b336c4f195dfa446b(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 1281)))));
}

procedure domain_public_function_a4f1aed7680ced7ced3e5933c282c69351820bb57a868f8b336c4f195dfa446b(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_a4f1aed7680ced7ced3e5933c282c69351820bb57a868f8b336c4f195dfa446b(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 2)) {
    result_value := -1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_0 := (4 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));

procedure refinement_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
}

procedure domain_public_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}
