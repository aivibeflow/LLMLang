function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_1ab04063fcb739df172165b0aab662d3cd34ce493a085f472010b97a6361bc91(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && ((arg_1 == 0))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_1 := quotient(tmp_0, arg_1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_1ab04063fcb739df172165b0aab662d3cd34ce493a085f472010b97a6361bc91(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && ((arg_1 == 0))));

procedure refinement_function_1ab04063fcb739df172165b0aab662d3cd34ce493a085f472010b97a6361bc91(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 1)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && ((arg_1 == 0))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && ((arg_1 == 0))));
}

procedure body_function_fe0b9cbbbea89a24625eb4039c853ec7e9de2af0670fcc5261a34a6cbcafc5d8(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && ((arg_1 == 0))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_1 := quotient(tmp_0, arg_1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_fe0b9cbbbea89a24625eb4039c853ec7e9de2af0670fcc5261a34a6cbcafc5d8(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && (((arg_1 == 0) && (arg_0 < 9223372036854775807)))));

procedure refinement_function_fe0b9cbbbea89a24625eb4039c853ec7e9de2af0670fcc5261a34a6cbcafc5d8(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 1)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 1)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && ((arg_1 == 0))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && (((arg_1 == 0) && (arg_0 < 9223372036854775807)))));
}
