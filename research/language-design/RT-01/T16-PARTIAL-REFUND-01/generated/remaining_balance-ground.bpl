function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}



procedure replay_00(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 0 && arg_1 == 1 && arg_2 == 0 && arg_3 == 0 && arg_4 == 1;
  ensures result_error == 0 && result_value == 0;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_01(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 0 && arg_1 == 1 && arg_2 == 0 && arg_3 == 0 && arg_4 == 1;
  ensures result_error == 0 && result_value == 0;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_02(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 0 && arg_1 == 1 && arg_2 == 1 && arg_3 == 0 && arg_4 == 1;
  ensures result_error == 0 && result_value == -1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_03(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 0 && arg_1 == 1 && arg_2 == 1 && arg_3 == 0 && arg_4 == 1;
  ensures result_error == 0 && result_value == -1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_04(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1 && arg_1 == 2 && arg_2 == 1 && arg_3 == 0 && arg_4 == 1;
  ensures result_error == 0 && result_value == 1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_05(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1 && arg_1 == 2 && arg_2 == 1 && arg_3 == 0 && arg_4 == 1;
  ensures result_error == 0 && result_value == 1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_06(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 3 && arg_1 == 2 && arg_2 == 1 && arg_3 == 1 && arg_4 == 1;
  ensures result_error == 0 && result_value == 2;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_07(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 3 && arg_1 == 2 && arg_2 == 1 && arg_3 == 1 && arg_4 == 1;
  ensures result_error == 0 && result_value == 2;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_08(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 6 && arg_1 == 4 && arg_2 == 1 && arg_3 == 1 && arg_4 == 1;
  ensures result_error == 0 && result_value == 2;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_09(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 6 && arg_1 == 4 && arg_2 == 1 && arg_3 == 1 && arg_4 == 1;
  ensures result_error == 0 && result_value == 1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_10(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1100 && arg_1 == 3 && arg_2 == 0 && arg_3 == 0 && arg_4 == 1;
  ensures result_error == 0 && result_value == 366;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_11(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1100 && arg_1 == 3 && arg_2 == 0 && arg_3 == 0 && arg_4 == 1;
  ensures result_error == 0 && result_value == 366;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_12(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1100 && arg_1 == 3 && arg_2 == 1 && arg_3 == 366 && arg_4 == 1;
  ensures result_error == 0 && result_value == 367;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_13(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1100 && arg_1 == 3 && arg_2 == 1 && arg_3 == 366 && arg_4 == 1;
  ensures result_error == 0 && result_value == 367;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_14(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1100 && arg_1 == 3 && arg_2 == 2 && arg_3 == 733 && arg_4 == 1;
  ensures result_error == 0 && result_value == 367;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_15(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1100 && arg_1 == 3 && arg_2 == 2 && arg_3 == 733 && arg_4 == 1;
  ensures result_error == 0 && result_value == 367;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_16(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1100 && arg_1 == 3 && arg_2 == 2 && arg_3 == 733 && arg_4 == 2;
  ensures result_error == 0 && result_value == -1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_17(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 1100 && arg_1 == 3 && arg_2 == 2 && arg_3 == 733 && arg_4 == 2;
  ensures result_error == 0 && result_value == -1;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_18(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 40000 && arg_1 == 20 && arg_2 == 19 && arg_3 == 38000 && arg_4 == 1;
  ensures result_error == 0 && result_value == 2000;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}

procedure replay_19(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires arg_0 == 40000 && arg_1 == 20 && arg_2 == 19 && arg_3 == 38000 && arg_4 == 1;
  ensures result_error == 0 && result_value == 2000;
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  assert ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  assert (((0 <= arg_0) && (arg_0 <= 40000) && (1 <= arg_1) && (arg_1 <= 20) && (0 <= arg_2) && (arg_2 <= arg_1) && (1 <= arg_4) && (arg_4 <= 20) && (0 <= arg_3) && (arg_3 <= arg_0) && ((arg_1 * arg_3) <= (arg_0 * arg_2)) && ((arg_0 * arg_2) < (arg_1 * (arg_3 + 1)))));
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_2 + arg_4);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  if ((tmp_0 > arg_1)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_1 := (arg_0 - arg_3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := (tmp_1 * arg_4);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - arg_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  if (tmp_3 == 0) { result_error := 2; return; }
  tmp_4 := quotient(tmp_2, tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_4;
  return;
  assert false;
}
