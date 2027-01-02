function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_a9f52ec9bd4af3d1f0af54916afd0c11956b1a75ff7ea095727de0c5af6a7b70(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 2)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 5)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 6)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 1) || (result_value == 2)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 5)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 6)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 0) || (result_value == 8)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 1) || (result_value == 9)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 0) || (result_value == 8)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 1) || (result_value == 10)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 1) || (arg_5 != 1) || (result_value == 2)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  result_value := 0;
  result_error := 0;
  if ((arg_4 == 0)) {
    if ((arg_0 == 1)) {
      if ((arg_5 == 1)) {
        if ((arg_1 == 1)) {
          result_value := 2;
          return;
        } else {
        }
      } else {
      }
      tmp_0 := (0 + arg_5);
      if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_0;
      return;
    } else {
    }
    if ((arg_5 == 1)) {
      if ((arg_1 == 1)) {
        result_value := 2;
        return;
      } else {
      }
    } else {
    }
    tmp_1 := (0 + arg_5);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  if ((arg_4 == 1)) {
    if ((arg_0 == 2)) {
      if ((arg_5 == 1)) {
        if ((arg_2 == 1)) {
          result_value := 6;
          return;
        } else {
        }
      } else {
      }
      tmp_2 := (4 + arg_5);
      if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
      result_value := tmp_2;
      return;
    } else {
    }
    if ((arg_5 == 1)) {
      if ((arg_2 == 1)) {
        result_value := 6;
        return;
      } else {
      }
    } else {
    }
    tmp_3 := (4 + arg_5);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_3;
    return;
  } else {
  }
  if ((arg_5 == 1)) {
    if ((arg_3 == 1)) {
      result_value := 10;
      return;
    } else {
    }
  } else {
  }
  tmp_4 := (8 + arg_5);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure required_body_function_a9f52ec9bd4af3d1f0af54916afd0c11956b1a75ff7ea095727de0c5af6a7b70(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 2)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 5)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 6)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 1) || (result_value == 2)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 5)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 6)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 0) || (result_value == 8)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 1) || (result_value == 9)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 0) || (result_value == 8)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 1) || (result_value == 10)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 1) || (arg_5 != 1) || (result_value == 2)))));

procedure refinement_function_a9f52ec9bd4af3d1f0af54916afd0c11956b1a75ff7ea095727de0c5af6a7b70(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 2)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 5)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 6)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 1) || (result_value == 2)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 5)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 6)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 0) || (result_value == 8)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 1) || (result_value == 9)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 0) || (result_value == 8)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 1) || (result_value == 10)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 1) || (arg_5 != 1) || (result_value == 2)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 1) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 2)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 5)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 2) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 6)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 2) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 1) || (result_value == 2)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 0) || (arg_5 != 1) || (result_value == 5)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 0) || (result_value == 4)) && ((arg_0 != 3) || (arg_4 != 0) || (arg_1 != 1) || (arg_5 != 1) || (result_value == 6)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 0) || (result_value == 8)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 0) || (arg_5 != 1) || (result_value == 9)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 0) || (result_value == 8)) && ((arg_0 != 3) || (arg_4 != 1) || (arg_2 != 1) || (arg_5 != 1) || (result_value == 10)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 0) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 0) || (arg_5 != 1) || (result_value == 1)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 1) || (arg_5 != 0) || (result_value == 0)) && ((arg_0 != 3) || (arg_4 != 2) || (arg_3 != 1) || (arg_5 != 1) || (result_value == 2)))));
}

procedure domain_public_function_a9f52ec9bd4af3d1f0af54916afd0c11956b1a75ff7ea095727de0c5af6a7b70(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_a9f52ec9bd4af3d1f0af54916afd0c11956b1a75ff7ea095727de0c5af6a7b70(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int, arg_5: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807) && (-9223372036854775808 <= arg_5 && arg_5 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_3) && (arg_3 <= 1)) && ((0 <= arg_5) && (arg_5 <= 1)) && ((0 <= arg_4) && (arg_4 < arg_0)) && ((1 <= arg_0) && (arg_0 <= 3)));
{
  assert {:msg "input-domain witness requested"} false;
}
