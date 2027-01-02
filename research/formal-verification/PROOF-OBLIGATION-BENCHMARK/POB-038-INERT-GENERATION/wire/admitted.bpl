function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_09465d51d169a1b2d285234de58424331554be051e22d34e8ce4899be4309e4d(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value == arg_2)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value == (-1)))) && (((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 0)) {
    if ((arg_3 == 1)) {
      result_value := arg_2;
      return;
    } else {
    }
    result_value := -1;
    return;
  } else {
  }
  tmp_0 := (3 * arg_3);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := (tmp_0 + arg_1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := tmp_1;
  tmp_3 := (3 + arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_4 := tmp_3;
  if ((tmp_2 == tmp_4)) {
    result_value := arg_2;
    return;
  } else {
  }
  result_value := -1;
  return;
  assert false;
}

procedure required_body_function_09465d51d169a1b2d285234de58424331554be051e22d34e8ce4899be4309e4d(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value == arg_2)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value == (-1)))) && (((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));

procedure refinement_function_09465d51d169a1b2d285234de58424331554be051e22d34e8ce4899be4309e4d(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value == arg_2)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value == (-1)))) && (((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value == arg_2)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value == (-1)))) && (((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
}

procedure domain_public_function_09465d51d169a1b2d285234de58424331554be051e22d34e8ce4899be4309e4d(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_09465d51d169a1b2d285234de58424331554be051e22d34e8ce4899be4309e4d(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_3f45233c26d6883953b363816b72ced3e73f2bae675c5353cac3474ea72503bb(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value == arg_2)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value == (-1)))) && (((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_3 == 0)) {
    result_value := -1;
    return;
  } else {
  }
  if ((arg_0 == 0)) {
    result_value := arg_2;
    return;
  } else {
  }
  if ((arg_1 != arg_2)) {
    result_value := -1;
    return;
  } else {
  }
  result_value := arg_2;
  return;
  assert false;
}

procedure required_body_function_3f45233c26d6883953b363816b72ced3e73f2bae675c5353cac3474ea72503bb(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value == arg_2)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value == (-1)))) && (((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));

procedure refinement_function_3f45233c26d6883953b363816b72ced3e73f2bae675c5353cac3474ea72503bb(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value == arg_2)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value == (-1)))) && (((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value == arg_2)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value == (-1)))) && (((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
}

procedure domain_public_function_3f45233c26d6883953b363816b72ced3e73f2bae675c5353cac3474ea72503bb(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_3f45233c26d6883953b363816b72ced3e73f2bae675c5353cac3474ea72503bb(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_d09809933f4cad0c06ab75c513d4e9cf9992e087b6b903e71e908149a7c33b80(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (result_value == arg_2)) || ((arg_3 == 0) && (result_value == (-1)))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_3 == 1)) {
    result_value := arg_2;
    return;
  } else {
  }
  result_value := -1;
  return;
  assert false;
}

procedure required_body_function_d09809933f4cad0c06ab75c513d4e9cf9992e087b6b903e71e908149a7c33b80(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (result_value == arg_2)) || ((arg_3 == 0) && (result_value == (-1)))))));

procedure refinement_function_d09809933f4cad0c06ab75c513d4e9cf9992e087b6b903e71e908149a7c33b80(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_3 == 1) && (result_value == arg_2)) || ((arg_3 == 0) && (result_value == (-1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_3 == 1) && (result_value == arg_2)) || ((arg_3 == 0) && (result_value == (-1)))))));
}

procedure domain_public_function_d09809933f4cad0c06ab75c513d4e9cf9992e087b6b903e71e908149a7c33b80(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_d09809933f4cad0c06ab75c513d4e9cf9992e087b6b903e71e908149a7c33b80(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_d4efe0700cfff646c14094eb0f4e7f212dfabd585256bff91e788888fd8401ad(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_3 == 0)) {
    result_value := -1;
    return;
  } else {
  }
  if ((arg_0 == 0)) {
    result_value := arg_2;
    return;
  } else {
  }
  if ((arg_1 != arg_2)) {
    result_value := -1;
    return;
  } else {
  }
  result_value := 0;
  return;
  assert false;
}

procedure required_body_function_d4efe0700cfff646c14094eb0f4e7f212dfabd585256bff91e788888fd8401ad(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));

procedure refinement_function_d4efe0700cfff646c14094eb0f4e7f212dfabd585256bff91e788888fd8401ad(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_3 == 1) && (arg_1 == arg_2) && (result_value >= 0)) || (((arg_3 == 0) || (arg_1 != arg_2)) && (result_value < 0))))));
}

procedure domain_public_function_d4efe0700cfff646c14094eb0f4e7f212dfabd585256bff91e788888fd8401ad(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_d4efe0700cfff646c14094eb0f4e7f212dfabd585256bff91e788888fd8401ad(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_3) && (arg_3 <= 1)) && (arg_0 == 1));
{
  assert {:msg "input-domain witness requested"} false;
}
