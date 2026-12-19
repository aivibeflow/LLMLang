function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}



procedure full_observation(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires -9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807 && 0 <= arg_1 && arg_1 <= 1;
  ensures (result_error == 0 && arg_1 == 1 && result_value - arg_0 == 1) || (result_error == 1 && arg_0 == 9223372036854775807 && arg_1 == 1) || (result_error == 2 && arg_1 == 0);
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 0)) {
    if (arg_1 == 0) { result_error := 2; return; }
    tmp_0 := quotient(arg_0, arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, arg_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure success_control(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires arg_0 == -9223372036854775808 && arg_1 == 1;
  ensures result_error == 0 && result_value == -9223372036854775807;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 0)) {
    if (arg_1 == 0) { result_error := 2; return; }
    tmp_0 := quotient(arg_0, arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, arg_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure only_overflow_control(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires arg_0 == 9223372036854775807 && arg_1 == 1;
  ensures result_error == 1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 0)) {
    if (arg_1 == 0) { result_error := 2; return; }
    tmp_0 := quotient(arg_0, arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, arg_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure only_zero_control(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires arg_0 == 0 && arg_1 == 0;
  ensures result_error == 2;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 0)) {
    if (arg_1 == 0) { result_error := 2; return; }
    tmp_0 := quotient(arg_0, arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, arg_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure overlap_control(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires arg_0 == 9223372036854775807 && arg_1 == 0;
  ensures result_error == 2;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 0)) {
    if (arg_1 == 0) { result_error := 2; return; }
    tmp_0 := quotient(arg_0, arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, arg_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure overlap_nonvacuous(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires arg_0 == 9223372036854775807 && arg_1 == 0;
  ensures false;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 0)) {
    if (arg_1 == 0) { result_error := 2; return; }
    tmp_0 := quotient(arg_0, arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, arg_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure opposite_error_order(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires arg_0 == 9223372036854775807 && arg_1 == 0;
  ensures result_error == 1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  if ((arg_1 == 0)) {
    if (arg_1 == 0) { result_error := 2; return; }
    tmp_0 := quotient(arg_0, arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (arg_0 + 1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  if (arg_1 == 0) { result_error := 2; return; }
  tmp_2 := quotient(tmp_1, arg_1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_2;
  return;
  assert false;
}

procedure declared_relation(arg_0: int, arg_1: int, result_value: int, result_error: int)
  ensures ((((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807))) && ((((0 <= arg_1) && (arg_1 <= 1))))) == (-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807 && 0 <= arg_1 && arg_1 <= 1);
  ensures ((((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807))) && ((((0 <= arg_1) && (arg_1 <= 1))))) == (-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807 && 0 <= arg_1 && arg_1 <= 1);
  ensures (((-9223372036854775808 <= result_value && result_value <= 9223372036854775807)) && (((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && (((arg_1 == 0) && (arg_0 < 9223372036854775807))))))) == ((-9223372036854775808 <= result_value && result_value <= 9223372036854775807) && ((result_error == 0 && arg_1 == 1 && result_value - arg_0 == 1) || (result_error == 1 && arg_0 == 9223372036854775807) || (result_error == 2 && arg_1 == 0 && arg_0 < 9223372036854775807)));
  ensures (((-9223372036854775808 <= result_value && result_value <= 9223372036854775807)) && (((result_error == 0 && (((arg_1 == 1) && (result_value == (arg_0 + 1))))) || (result_error == 1 && ((arg_0 == 9223372036854775807))) || (result_error == 2 && (((arg_1 == 0) && (arg_0 < 9223372036854775807))))))) == ((-9223372036854775808 <= result_value && result_value <= 9223372036854775807) && ((result_error == 0 && arg_1 == 1 && result_value - arg_0 == 1) || (result_error == 1 && arg_0 == 9223372036854775807) || (result_error == 2 && arg_1 == 0 && arg_0 < 9223372036854775807)));
{
}
