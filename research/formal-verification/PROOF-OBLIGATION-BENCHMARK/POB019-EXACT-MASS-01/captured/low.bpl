function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 == 1) && (result_value == 1)) || ((arg_0 == 2) && (result_value == 0)) || ((arg_0 == 3) && (result_value == 1))))));
{
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    result_value := 1;
    return;
  } else {
    if ((arg_0 == 3)) {
      result_value := 1;
      return;
    } else {
      result_value := 0;
      return;
    }
  }
  assert false;
}

procedure required_body_function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 == 1) && (result_value == 1)) || ((arg_0 == 2) && (result_value == 0)) || ((arg_0 == 3) && (result_value == 1))))));

procedure refinement_function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 3)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 3)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 == 1) && (result_value == 1)) || ((arg_0 == 2) && (result_value == 0)) || ((arg_0 == 3) && (result_value == 1))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 0) && (result_value == 0)) || ((arg_0 == 1) && (result_value == 1)) || ((arg_0 == 2) && (result_value == 0)) || ((arg_0 == 3) && (result_value == 1))))));
}

procedure body_function_beb65143841fba0616c442da4cf9a2b9e9f8bbbb31b9b69cc347e0cb6c399292() returns (result_value: int, result_error: int)
  requires true;
  requires true;
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == 2))));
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
  result_value := 0;
  result_error := 0;
  assert {:msg "callee public precondition: function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c"} (((0 <= 0) && (0 <= 3)));
  call tmp_0, tmp_1 := required_body_function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c(0);
  if (tmp_1 != 0) { result_error := tmp_1; return; }
  tmp_2 := tmp_0;
  assert {:msg "callee public precondition: function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c"} (((0 <= 1) && (1 <= 3)));
  call tmp_3, tmp_4 := required_body_function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c(1);
  if (tmp_4 != 0) { result_error := tmp_4; return; }
  tmp_5 := tmp_3;
  assert {:msg "callee public precondition: function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c"} (((0 <= 2) && (2 <= 3)));
  call tmp_6, tmp_7 := required_body_function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c(2);
  if (tmp_7 != 0) { result_error := tmp_7; return; }
  tmp_8 := tmp_6;
  assert {:msg "callee public precondition: function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c"} (((0 <= 3) && (3 <= 3)));
  call tmp_9, tmp_10 := required_body_function_53089af5e7a2228febae8c6383f44ea1d5baccd6a1a6fce29797f0aea81b4a0c(3);
  if (tmp_10 != 0) { result_error := tmp_10; return; }
  tmp_11 := tmp_9;
  tmp_12 := (tmp_2 + tmp_5);
  if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_13 := (tmp_12 + tmp_8);
  if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_14 := (tmp_13 + tmp_11);
  if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_14;
  return;
  assert false;
}

procedure required_body_function_beb65143841fba0616c442da4cf9a2b9e9f8bbbb31b9b69cc347e0cb6c399292() returns (result_value: int, result_error: int);
  requires true;
  requires true;
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == 2))));

procedure refinement_function_beb65143841fba0616c442da4cf9a2b9e9f8bbbb31b9b69cc347e0cb6c399292()
  requires true;
  requires true;
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} true;
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == 2))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == 2))));
}
