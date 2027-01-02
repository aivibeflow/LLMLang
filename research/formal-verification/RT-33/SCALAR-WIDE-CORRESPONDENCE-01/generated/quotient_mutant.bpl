function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}



procedure check_source(arg_0: int) returns (result_value: int, result_error: int)
  requires -9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807;
  ensures (arg_0 == 9223372036854775807 && result_error == 1) || (arg_0 < 9223372036854775807 && (result_error == 0 && (((arg_0 + 1) < 0 && -3 < ((arg_0 + 1) - 3 * result_value) && ((arg_0 + 1) - 3 * result_value) <= 0) || (0 <= (arg_0 + 1) && 0 <= ((arg_0 + 1) - 3 * result_value) && ((arg_0 + 1) - 3 * result_value) < 3))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if (3 == 0) { result_error := 2; return; }
  tmp_1 := quotient(tmp_0, 3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure nonvacuity(arg_0: int) returns (result_value: int, result_error: int)
  requires arg_0 == 2;
  ensures false;
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if (3 == 0) { result_error := 2; return; }
  tmp_1 := quotient(tmp_0, 3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure reference_observation(arg_0: int) returns (result_value: int, result_error: int)
  requires arg_0 == 2;
  ensures result_error == 0 && ((arg_0 < 0 && -3 < (arg_0 - 3 * result_value) && (arg_0 - 3 * result_value) <= 0) || (0 <= arg_0 && 0 <= (arg_0 - 3 * result_value) && (arg_0 - 3 * result_value) < 3));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if (3 == 0) { result_error := 2; return; }
  tmp_1 := quotient(tmp_0, 3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}
