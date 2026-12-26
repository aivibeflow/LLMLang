function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_e87fd368f23c77c8d02069242601188e902c8f72653ff8404de009bbd5d57f7e(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((arg_0 == 1) || (arg_1 == 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (result_value == 10)) || ((arg_0 == 0) && (arg_1 == 1) && (result_value == 20))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    result_value := 10;
    return;
  } else {
    if ((arg_1 == 1)) {
      result_value := 20;
      return;
    } else {
      if ((arg_2 == 1)) {
        result_value := 38;
        return;
      } else {
        result_value := 1;
        return;
      }
    }
  }
  assert false;
}

procedure required_body_function_e87fd368f23c77c8d02069242601188e902c8f72653ff8404de009bbd5d57f7e(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((arg_0 == 1) || (arg_1 == 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (result_value == 10)) || ((arg_0 == 0) && (arg_1 == 1) && (result_value == 20))))));

procedure refinement_function_e87fd368f23c77c8d02069242601188e902c8f72653ff8404de009bbd5d57f7e(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((arg_0 == 1) || (arg_1 == 1)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((arg_0 == 1) || (arg_1 == 1)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (result_value == 10)) || ((arg_0 == 0) && (arg_1 == 1) && (result_value == 20))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (result_value == 10)) || ((arg_0 == 0) && (arg_1 == 1) && (result_value == 20))))));
}

procedure domain_public_function_e87fd368f23c77c8d02069242601188e902c8f72653ff8404de009bbd5d57f7e(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((arg_0 == 1) || (arg_1 == 1)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_e87fd368f23c77c8d02069242601188e902c8f72653ff8404de009bbd5d57f7e(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((arg_0 == 1) || (arg_1 == 1)));
{
  assert {:msg "input-domain witness requested"} false;
}
