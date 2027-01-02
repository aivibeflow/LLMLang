function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_6ec5f9178608584f0a5df11323bd7ac626221e948b4e079587913dcb1a0b49db(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_2 + arg_4) <= arg_1) || (result_value == (-1))) && (((arg_2 + arg_4) > arg_1) || ((0 <= result_value) && ((arg_3 + result_value) <= arg_0))) && (((arg_2 + arg_4) > arg_1) || (((arg_1 * (arg_3 + result_value)) <= (arg_0 * (arg_2 + arg_4))) && ((arg_0 * (arg_2 + arg_4)) < (arg_1 * ((arg_3 + result_value) + 1))))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (arg_0 * tmp_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_3 := quotient(tmp_2, arg_1);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_4 := (tmp_3 - arg_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure required_body_function_6ec5f9178608584f0a5df11323bd7ac626221e948b4e079587913dcb1a0b49db(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_2 + arg_4) <= arg_1) || (result_value == (-1))) && (((arg_2 + arg_4) > arg_1) || ((0 <= result_value) && ((arg_3 + result_value) <= arg_0))) && (((arg_2 + arg_4) > arg_1) || (((arg_1 * (arg_3 + result_value)) <= (arg_0 * (arg_2 + arg_4))) && ((arg_0 * (arg_2 + arg_4)) < (arg_1 * ((arg_3 + result_value) + 1))))))));

procedure refinement_function_6ec5f9178608584f0a5df11323bd7ac626221e948b4e079587913dcb1a0b49db(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_2 + arg_4) <= arg_1) || (result_value == (-1))) && (((arg_2 + arg_4) > arg_1) || ((0 <= result_value) && ((arg_3 + result_value) <= arg_0))) && (((arg_2 + arg_4) > arg_1) || (((arg_1 * (arg_3 + result_value)) <= (arg_0 * (arg_2 + arg_4))) && ((arg_0 * (arg_2 + arg_4)) < (arg_1 * ((arg_3 + result_value) + 1))))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_2 + arg_4) <= arg_1) || (result_value == (-1))) && (((arg_2 + arg_4) > arg_1) || ((0 <= result_value) && ((arg_3 + result_value) <= arg_0))) && (((arg_2 + arg_4) > arg_1) || (((arg_1 * (arg_3 + result_value)) <= (arg_0 * (arg_2 + arg_4))) && ((arg_0 * (arg_2 + arg_4)) < (arg_1 * ((arg_3 + result_value) + 1))))))));
}

procedure domain_public_function_6ec5f9178608584f0a5df11323bd7ac626221e948b4e079587913dcb1a0b49db(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_6ec5f9178608584f0a5df11323bd7ac626221e948b4e079587913dcb1a0b49db(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
{
  assert {:msg "input-domain witness requested"} false;
}
