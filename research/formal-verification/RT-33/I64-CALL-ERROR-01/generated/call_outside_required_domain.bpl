function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_01a4890f64fc0e5ee7d26ef584fb082be67046368d1629a8344d1d2ebd82787c(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775804));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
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

procedure required_body_function_01a4890f64fc0e5ee7d26ef584fb082be67046368d1629a8344d1d2ebd82787c(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 < 9223372036854775807) && (arg_0 >= 9223372036854775805));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));

procedure refinement_function_01a4890f64fc0e5ee7d26ef584fb082be67046368d1629a8344d1d2ebd82787c(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 < 9223372036854775807) && (arg_0 >= 9223372036854775805));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((arg_0 >= 9223372036854775804));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
}

procedure domain_public_function_01a4890f64fc0e5ee7d26ef584fb082be67046368d1629a8344d1d2ebd82787c(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 < 9223372036854775807) && (arg_0 >= 9223372036854775805));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_01a4890f64fc0e5ee7d26ef584fb082be67046368d1629a8344d1d2ebd82787c(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775804));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_1d693d2e1c5427d2aaaef90cb5d9ed39c406613f974b1f8ea68432c85b5c677a(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775804));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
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

procedure required_body_function_1d693d2e1c5427d2aaaef90cb5d9ed39c406613f974b1f8ea68432c85b5c677a(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775804));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));

procedure refinement_function_1d693d2e1c5427d2aaaef90cb5d9ed39c406613f974b1f8ea68432c85b5c677a(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775804));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((arg_0 >= 9223372036854775804));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
}

procedure domain_public_function_1d693d2e1c5427d2aaaef90cb5d9ed39c406613f974b1f8ea68432c85b5c677a(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775804));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_1d693d2e1c5427d2aaaef90cb5d9ed39c406613f974b1f8ea68432c85b5c677a(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775804));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_994404da5c44cf895092a9b06af58e25c1a63868134f90871adbdaed39e3a5f9(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775805));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  assert {:msg "callee public precondition: function_01a4890f64fc0e5ee7d26ef584fb082be67046368d1629a8344d1d2ebd82787c"} ((arg_0 < 9223372036854775807) && (arg_0 >= 9223372036854775805));
  call tmp_0, tmp_1 := required_body_function_01a4890f64fc0e5ee7d26ef584fb082be67046368d1629a8344d1d2ebd82787c(arg_0);
  if (tmp_1 != 0) { result_error := tmp_1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_994404da5c44cf895092a9b06af58e25c1a63868134f90871adbdaed39e3a5f9(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775805));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));

procedure refinement_function_994404da5c44cf895092a9b06af58e25c1a63868134f90871adbdaed39e3a5f9(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775805));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((arg_0 >= 9223372036854775805));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value == (arg_0 + 1)))) || (result_error == 1 && ((arg_0 >= 9223372036854775807))));
}

procedure domain_public_function_994404da5c44cf895092a9b06af58e25c1a63868134f90871adbdaed39e3a5f9(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775805));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_994404da5c44cf895092a9b06af58e25c1a63868134f90871adbdaed39e3a5f9(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((arg_0 >= 9223372036854775805));
{
  assert {:msg "input-domain witness requested"} false;
}
