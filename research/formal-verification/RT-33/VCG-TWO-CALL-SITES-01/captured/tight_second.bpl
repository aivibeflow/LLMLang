function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_6e3894221db3ce582247e7b244a4dc56977cf8e60450cba22a81ce72d1b733e7(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_6e3894221db3ce582247e7b244a4dc56977cf8e60450cba22a81ce72d1b733e7(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));

procedure refinement_function_6e3894221db3ce582247e7b244a4dc56977cf8e60450cba22a81ce72d1b733e7(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 4)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 1)))));
}

procedure body_function_b16e16b640e553129c1240a13493f4ace2aee8c99f485b1c20f1744b82d31df7(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_b16e16b640e553129c1240a13493f4ace2aee8c99f485b1c20f1744b82d31df7(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));

procedure refinement_function_b16e16b640e553129c1240a13493f4ace2aee8c99f485b1c20f1744b82d31df7(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 4)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 1)))));
}

procedure domain_public_function_b16e16b640e553129c1240a13493f4ace2aee8c99f485b1c20f1744b82d31df7(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_d72678c487207f525e7c54b52219205ca265c43a1f05bc5e77fc3ec2f7337075(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 4)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_d72678c487207f525e7c54b52219205ca265c43a1f05bc5e77fc3ec2f7337075(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))));

procedure refinement_function_d72678c487207f525e7c54b52219205ca265c43a1f05bc5e77fc3ec2f7337075(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 4)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 1)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 1)))));
}

procedure body_function_e977548e261bde1c997b2ba2b088c935c475d7ce36f00ef6cc42e059df092896(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 2)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  result_value := 0;
  result_error := 0;
  assert {:msg "callee public precondition: function_d72678c487207f525e7c54b52219205ca265c43a1f05bc5e77fc3ec2f7337075"} (((0 <= arg_0) && (arg_0 <= 2)));
  call tmp_0, tmp_1 := required_body_function_d72678c487207f525e7c54b52219205ca265c43a1f05bc5e77fc3ec2f7337075(arg_0);
  if (tmp_1 != 0) { result_error := tmp_1; return; }
  tmp_2 := tmp_0;
  assert {:msg "callee public precondition: function_b16e16b640e553129c1240a13493f4ace2aee8c99f485b1c20f1744b82d31df7"} (((1 <= tmp_2) && (tmp_2 <= 2)));
  call tmp_3, tmp_4 := required_body_function_b16e16b640e553129c1240a13493f4ace2aee8c99f485b1c20f1744b82d31df7(tmp_2);
  if (tmp_4 != 0) { result_error := tmp_4; return; }
  result_value := tmp_3;
  return;
  assert false;
}

procedure required_body_function_e977548e261bde1c997b2ba2b088c935c475d7ce36f00ef6cc42e059df092896(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 2)))));

procedure refinement_function_e977548e261bde1c997b2ba2b088c935c475d7ce36f00ef6cc42e059df092896(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 2)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 2)))));
}
