function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_164f390f965f2c135168a528696476d7089932bc1fcf4fb2605860a89f17c57e(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((0 <= arg_0) && (arg_0 <= 2));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 * arg_0);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_164f390f965f2c135168a528696476d7089932bc1fcf4fb2605860a89f17c57e(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));

procedure refinement_function_164f390f965f2c135168a528696476d7089932bc1fcf4fb2605860a89f17c57e(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((0 <= arg_0) && (arg_0 <= 2));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
}

procedure body_function_51cb257d5d18e23c02abd7635829669ae35ee6a0c7667f7c66dbf2907d3aced4(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((0 <= arg_0) && (arg_0 <= 2));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 * arg_0);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_51cb257d5d18e23c02abd7635829669ae35ee6a0c7667f7c66dbf2907d3aced4(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((0 <= arg_0) && (arg_0 <= 2));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));

procedure refinement_function_51cb257d5d18e23c02abd7635829669ae35ee6a0c7667f7c66dbf2907d3aced4(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((0 <= arg_0) && (arg_0 <= 2));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((0 <= arg_0) && (arg_0 <= 2));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
}

procedure body_function_ee81e26404e08dbb1d1df20e7dbb0653ffbd73289fe0a3b96e343955de29f279(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  assert {:msg "callee public precondition: function_164f390f965f2c135168a528696476d7089932bc1fcf4fb2605860a89f17c57e"} (((0 <= arg_0) && (arg_0 <= 2)));
  call tmp_0, tmp_1 := required_body_function_164f390f965f2c135168a528696476d7089932bc1fcf4fb2605860a89f17c57e(arg_0);
  if (tmp_1 != 0) { result_error := tmp_1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_ee81e26404e08dbb1d1df20e7dbb0653ffbd73289fe0a3b96e343955de29f279(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));

procedure refinement_function_ee81e26404e08dbb1d1df20e7dbb0653ffbd73289fe0a3b96e343955de29f279(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-2) <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-2) <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 * arg_0)))));
}
