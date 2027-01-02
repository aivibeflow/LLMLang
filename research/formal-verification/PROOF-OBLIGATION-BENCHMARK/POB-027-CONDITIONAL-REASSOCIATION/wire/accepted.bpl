function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_2ceda3811adb351308c2f8bcd8aee0976e0bc4014cc68368f442fda4452219e7(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 0)) {
    tmp_0 := (arg_2 + arg_3);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (arg_1 + tmp_0);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_2 := (tmp_1 + 1);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_2;
    return;
  } else {
  }
  tmp_3 := (arg_2 - arg_3);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_4 := (arg_1 - tmp_3);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_5 := (tmp_4 + 1);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_5;
  return;
  assert false;
}

procedure required_body_function_2ceda3811adb351308c2f8bcd8aee0976e0bc4014cc68368f442fda4452219e7(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))))));

procedure refinement_function_2ceda3811adb351308c2f8bcd8aee0976e0bc4014cc68368f442fda4452219e7(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))))));
}

procedure body_function_b1fa1eca798590f47c96dbbafcada89afceab002641b9922deed99da1fb537b5(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))) && (((arg_0 == 0) && (result_value == ((arg_1 + arg_2) + arg_3))) || ((arg_0 == 1) && (result_value == ((arg_1 - arg_2) - arg_3)))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 0)) {
    tmp_0 := (arg_2 + arg_3);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (arg_1 + tmp_0);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  tmp_2 := (arg_2 - arg_3);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - tmp_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_3;
  return;
  assert false;
}

procedure required_body_function_b1fa1eca798590f47c96dbbafcada89afceab002641b9922deed99da1fb537b5(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))) && (((arg_0 == 0) && (result_value == ((arg_1 + arg_2) + arg_3))) || ((arg_0 == 1) && (result_value == ((arg_1 - arg_2) - arg_3)))))));

procedure refinement_function_b1fa1eca798590f47c96dbbafcada89afceab002641b9922deed99da1fb537b5(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))) && (((arg_0 == 0) && (result_value == ((arg_1 + arg_2) + arg_3))) || ((arg_0 == 1) && (result_value == ((arg_1 - arg_2) - arg_3)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))) && (((arg_0 == 0) && (result_value == ((arg_1 + arg_2) + arg_3))) || ((arg_0 == 1) && (result_value == ((arg_1 - arg_2) - arg_3)))))));
}

procedure body_function_bad2d7f60e9b5c44bb0aec03e8278c9af5d2b925956a61df9f39918856972678(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))) && (((arg_0 == 0) && (result_value == ((arg_1 + arg_2) + arg_3))) || ((arg_0 == 1) && (result_value == ((arg_1 - arg_2) - arg_3)))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 0)) {
    tmp_0 := (arg_1 + arg_2);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 + arg_3);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  tmp_2 := (arg_2 - arg_3);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (arg_1 - tmp_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_3;
  return;
  assert false;
}

procedure required_body_function_bad2d7f60e9b5c44bb0aec03e8278c9af5d2b925956a61df9f39918856972678(arg_0: int, arg_1: int, arg_2: int, arg_3: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))) && (((arg_0 == 0) && (result_value == ((arg_1 + arg_2) + arg_3))) || ((arg_0 == 1) && (result_value == ((arg_1 - arg_2) - arg_3)))))));

procedure refinement_function_bad2d7f60e9b5c44bb0aec03e8278c9af5d2b925956a61df9f39918856972678(arg_0: int, arg_1: int, arg_2: int, arg_3: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807));
  requires (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_2) && (arg_2 <= 2)) && ((0 <= arg_3) && (arg_3 <= 2)) && (arg_0 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))) && (((arg_0 == 0) && (result_value == ((arg_1 + arg_2) + arg_3))) || ((arg_0 == 1) && (result_value == ((arg_1 - arg_2) - arg_3)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 0) && (((arg_1 + arg_2) + arg_3) == (arg_1 + (arg_2 + arg_3)))) || ((arg_0 == 1) && (((arg_1 - arg_2) - arg_3) == (arg_1 - (arg_2 - arg_3))))) && (((arg_0 == 0) && (result_value == ((arg_1 + arg_2) + arg_3))) || ((arg_0 == 1) && (result_value == ((arg_1 - arg_2) - arg_3)))))));
}
