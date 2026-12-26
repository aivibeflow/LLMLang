function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_96bf2286f69479a06dca17678195ebcf6ae0fae64fc513ba723ab5679bb6a31d(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires ((((arg_2 == 0) && (((arg_0 == 0) && (arg_4 == 0)) || ((arg_0 == 1) && (arg_4 > 0)))) || ((arg_2 == 1) && (((arg_1 == 0) && (arg_4 == 0)) || ((arg_1 == 1) && (arg_4 > 0))))) && ((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_4) && (arg_4 <= arg_3)) && (arg_3 == (arg_0 + arg_1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_4 == 0) && (result_value == (9 * (arg_3 + 1)))) || ((arg_4 != 0) && (result_value == ((8 * arg_3) + arg_4)))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  result_value := 0;
  result_error := 0;
  if ((arg_4 != 0)) {
    tmp_0 := (8 * arg_3);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 + arg_4);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  tmp_2 := (arg_3 + 1);
  if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_3 := (9 * tmp_2);
  if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_3;
  return;
  assert false;
}

procedure required_body_function_96bf2286f69479a06dca17678195ebcf6ae0fae64fc513ba723ab5679bb6a31d(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires ((((arg_2 == 0) && (((arg_0 == 0) && (arg_4 == 0)) || ((arg_0 == 1) && (arg_4 > 0)))) || ((arg_2 == 1) && (((arg_1 == 0) && (arg_4 == 0)) || ((arg_1 == 1) && (arg_4 > 0))))) && ((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_4) && (arg_4 <= arg_3)) && (arg_3 == (arg_0 + arg_1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_4 == 0) && (result_value == (9 * (arg_3 + 1)))) || ((arg_4 != 0) && (result_value == ((8 * arg_3) + arg_4)))))));

procedure refinement_function_96bf2286f69479a06dca17678195ebcf6ae0fae64fc513ba723ab5679bb6a31d(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires ((((arg_2 == 0) && (((arg_0 == 0) && (arg_4 == 0)) || ((arg_0 == 1) && (arg_4 > 0)))) || ((arg_2 == 1) && (((arg_1 == 0) && (arg_4 == 0)) || ((arg_1 == 1) && (arg_4 > 0))))) && ((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_4) && (arg_4 <= arg_3)) && (arg_3 == (arg_0 + arg_1)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((arg_2 == 0) && (((arg_0 == 0) && (arg_4 == 0)) || ((arg_0 == 1) && (arg_4 > 0)))) || ((arg_2 == 1) && (((arg_1 == 0) && (arg_4 == 0)) || ((arg_1 == 1) && (arg_4 > 0))))) && ((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_4) && (arg_4 <= arg_3)) && (arg_3 == (arg_0 + arg_1)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_4 == 0) && (result_value == (9 * (arg_3 + 1)))) || ((arg_4 != 0) && (result_value == ((8 * arg_3) + arg_4)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_4 == 0) && (result_value == (9 * (arg_3 + 1)))) || ((arg_4 != 0) && (result_value == ((8 * arg_3) + arg_4)))))));
}

procedure body_function_e283f784d305c61a726d88f35623ac3f6233d1b0764641fd7438cb3c7a591335(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires ((((arg_2 == 0) && (((arg_0 == 0) && (arg_4 == 0)) || ((arg_0 == 1) && (arg_4 > 0)))) || ((arg_2 == 1) && (((arg_1 == 0) && (arg_4 == 0)) || ((arg_1 == 1) && (arg_4 > 0))))) && ((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_4) && (arg_4 <= arg_3)) && (arg_3 == (arg_0 + arg_1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_4 == 0) && (result_value == (9 * (arg_3 + 1)))) || ((arg_4 != 0) && (result_value == ((8 * arg_3) + arg_4)))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (arg_0 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := tmp_0;
  if ((arg_4 != 0)) {
    tmp_2 := (8 * tmp_1);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_3 := (tmp_2 + arg_4);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_3;
    return;
  } else {
  }
  tmp_4 := (tmp_1 + 1);
  if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_5 := (9 * tmp_4);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_5;
  return;
  assert false;
}

procedure required_body_function_e283f784d305c61a726d88f35623ac3f6233d1b0764641fd7438cb3c7a591335(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires ((((arg_2 == 0) && (((arg_0 == 0) && (arg_4 == 0)) || ((arg_0 == 1) && (arg_4 > 0)))) || ((arg_2 == 1) && (((arg_1 == 0) && (arg_4 == 0)) || ((arg_1 == 1) && (arg_4 > 0))))) && ((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_4) && (arg_4 <= arg_3)) && (arg_3 == (arg_0 + arg_1)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_4 == 0) && (result_value == (9 * (arg_3 + 1)))) || ((arg_4 != 0) && (result_value == ((8 * arg_3) + arg_4)))))));

procedure refinement_function_e283f784d305c61a726d88f35623ac3f6233d1b0764641fd7438cb3c7a591335(arg_0: int, arg_1: int, arg_2: int, arg_3: int, arg_4: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807) && (-9223372036854775808 <= arg_3 && arg_3 <= 9223372036854775807) && (-9223372036854775808 <= arg_4 && arg_4 <= 9223372036854775807));
  requires ((((arg_2 == 0) && (((arg_0 == 0) && (arg_4 == 0)) || ((arg_0 == 1) && (arg_4 > 0)))) || ((arg_2 == 1) && (((arg_1 == 0) && (arg_4 == 0)) || ((arg_1 == 1) && (arg_4 > 0))))) && ((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_4) && (arg_4 <= arg_3)) && (arg_3 == (arg_0 + arg_1)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((arg_2 == 0) && (((arg_0 == 0) && (arg_4 == 0)) || ((arg_0 == 1) && (arg_4 > 0)))) || ((arg_2 == 1) && (((arg_1 == 0) && (arg_4 == 0)) || ((arg_1 == 1) && (arg_4 > 0))))) && ((0 <= arg_0) && (arg_0 <= 1)) && ((0 <= arg_1) && (arg_1 <= 1)) && ((0 <= arg_2) && (arg_2 <= 1)) && ((0 <= arg_4) && (arg_4 <= arg_3)) && (arg_3 == (arg_0 + arg_1)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_4 == 0) && (result_value == (9 * (arg_3 + 1)))) || ((arg_4 != 0) && (result_value == ((8 * arg_3) + arg_4)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_4 == 0) && (result_value == (9 * (arg_3 + 1)))) || ((arg_4 != 0) && (result_value == ((8 * arg_3) + arg_4)))))));
}
