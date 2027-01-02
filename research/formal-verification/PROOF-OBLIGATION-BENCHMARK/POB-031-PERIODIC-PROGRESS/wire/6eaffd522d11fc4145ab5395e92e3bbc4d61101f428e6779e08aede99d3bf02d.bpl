function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_38a81e42866cce1d2918cf33ac6a0c9e9dc0d520716a6f94b6e4de55ec5ad650(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != 1) || (arg_1 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_1 != 1) || (result_value == 1)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 1) || (result_value == 2)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 0) || (result_value == 1)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 3)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 2)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 2)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 1)))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 1)) {
    result_value := 1;
    return;
  } else {
  }
  if ((arg_0 == 1)) {
    result_value := 0;
    return;
  } else {
  }
  if ((arg_2 == 1)) {
    result_value := 2;
    return;
  } else {
  }
  if ((arg_0 == 2)) {
    result_value := 0;
    return;
  } else {
  }
  if ((arg_3 == 1)) {
    result_value := 3;
    return;
  } else {
  }
  result_value := 0;
  return;
  assert false;
}

procedure required_body_function_38a81e42866cce1d2918cf33ac6a0c9e9dc0d520716a6f94b6e4de55ec5ad650(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != 1) || (arg_1 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_1 != 1) || (result_value == 1)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 1) || (result_value == 2)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 0) || (result_value == 1)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 3)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 2)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 2)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 1)))));

procedure refinement_function_38a81e42866cce1d2918cf33ac6a0c9e9dc0d520716a6f94b6e4de55ec5ad650(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_0 != 1) || (arg_1 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_1 != 1) || (result_value == 1)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 1) || (result_value == 2)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 0) || (result_value == 1)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 3)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 2)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 2)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_0 != 1) || (arg_1 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_1 != 1) || (result_value == 1)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_1 != 0) || (arg_2 != 1) || (result_value == 2)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 0) || (result_value == 1)) && ((arg_0 != 2) || (arg_1 != 1) || (arg_2 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 3)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 2)) && ((arg_0 != 3) || (arg_1 != 0) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 2)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 0) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 0) || (arg_3 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 0) || (result_value == 1)) && ((arg_0 != 3) || (arg_1 != 1) || (arg_2 != 1) || (arg_3 != 1) || (result_value == 1)))));
}

procedure domain_public_function_38a81e42866cce1d2918cf33ac6a0c9e9dc0d520716a6f94b6e4de55ec5ad650(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_38a81e42866cce1d2918cf33ac6a0c9e9dc0d520716a6f94b6e4de55ec5ad650(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
{
  assert {:msg "input-domain witness requested"} false;
}
