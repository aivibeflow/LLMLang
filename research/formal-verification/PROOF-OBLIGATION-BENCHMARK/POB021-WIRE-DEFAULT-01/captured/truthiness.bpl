function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_0eeb9e956ac88d13a526ae9a98bc3b9533004b0bcb47c8310e358cc68c62bd14(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    if ((arg_1 >= 256)) {
      result_value := -1;
      return;
    } else {
    }
    tmp_0 := (512 + arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (1024 + arg_1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_0eeb9e956ac88d13a526ae9a98bc3b9533004b0bcb47c8310e358cc68c62bd14(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 1281)))));

procedure refinement_function_0eeb9e956ac88d13a526ae9a98bc3b9533004b0bcb47c8310e358cc68c62bd14(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 1281)))));
}

procedure domain_public_function_0eeb9e956ac88d13a526ae9a98bc3b9533004b0bcb47c8310e358cc68c62bd14(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_0eeb9e956ac88d13a526ae9a98bc3b9533004b0bcb47c8310e358cc68c62bd14(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_17936bace267e554fded14107a79e3f3dd9cf400c9fce4e1475191a1091bd6cb(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    if ((arg_1 >= 256)) {
      result_value := -1;
      return;
    } else {
    }
    tmp_0 := (512 + arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (1024 + arg_1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_17936bace267e554fded14107a79e3f3dd9cf400c9fce4e1475191a1091bd6cb(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));

procedure refinement_function_17936bace267e554fded14107a79e3f3dd9cf400c9fce4e1475191a1091bd6cb(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
}

procedure domain_public_function_17936bace267e554fded14107a79e3f3dd9cf400c9fce4e1475191a1091bd6cb(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_17936bace267e554fded14107a79e3f3dd9cf400c9fce4e1475191a1091bd6cb(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 2)) {
    result_value := -1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_0 := (512 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));

procedure refinement_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 512)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 513)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
}

procedure domain_public_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_1ef15a64b944fbccfdfe3e05923bb444423abc81b7aa7ec8efcaf67f97a608c9(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_5849cb7d5d2f51795e38d193c1706fcbaaaa38037abb2356c3f0825da67b5902(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1280)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 1281)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    if ((arg_1 >= 256)) {
      result_value := -1;
      return;
    } else {
    }
    tmp_0 := (1280 + arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (1024 + arg_1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_5849cb7d5d2f51795e38d193c1706fcbaaaa38037abb2356c3f0825da67b5902(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 1281)))));

procedure refinement_function_5849cb7d5d2f51795e38d193c1706fcbaaaa38037abb2356c3f0825da67b5902(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1280)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 1281)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 1281)))));
}

procedure domain_public_function_5849cb7d5d2f51795e38d193c1706fcbaaaa38037abb2356c3f0825da67b5902(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_5849cb7d5d2f51795e38d193c1706fcbaaaa38037abb2356c3f0825da67b5902(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_6d8cb9fd1862a89db60b3d0d9e78557cdcb0d46a77fb6be84016bc417ff7f326(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  var tmp_6: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    if ((arg_1 >= 256)) {
      result_value := -1;
      return;
    } else {
    }
    tmp_0 := (2 * arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 + 1);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    tmp_2 := (arg_1 - 256);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_3 := (2 * tmp_2);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_4 := (tmp_3 + 1);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_4;
    return;
  } else {
  }
  tmp_5 := (2 * arg_1);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := (tmp_5 + 1);
  if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_6;
  return;
  assert false;
}

procedure required_body_function_6d8cb9fd1862a89db60b3d0d9e78557cdcb0d46a77fb6be84016bc417ff7f326(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));

procedure refinement_function_6d8cb9fd1862a89db60b3d0d9e78557cdcb0d46a77fb6be84016bc417ff7f326(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));
}

procedure domain_public_function_6d8cb9fd1862a89db60b3d0d9e78557cdcb0d46a77fb6be84016bc417ff7f326(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_6d8cb9fd1862a89db60b3d0d9e78557cdcb0d46a77fb6be84016bc417ff7f326(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_82fa32c11cfc47250df672faee777db053ff000e26421141c57511f216cc4727(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1280)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 1281)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
{
  var tmp_0: int;
  var tmp_1: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    if ((arg_1 >= 256)) {
      result_value := -1;
      return;
    } else {
    }
    tmp_0 := (1280 + arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_0;
    return;
  } else {
  }
  tmp_1 := (1024 + arg_1);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_1;
  return;
  assert false;
}

procedure required_body_function_82fa32c11cfc47250df672faee777db053ff000e26421141c57511f216cc4727(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1280)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 1281)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));

procedure refinement_function_82fa32c11cfc47250df672faee777db053ff000e26421141c57511f216cc4727(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1280)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 1281)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1280)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 1281)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 1024)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 1025)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1280)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 1281))))));
}

procedure domain_public_function_82fa32c11cfc47250df672faee777db053ff000e26421141c57511f216cc4727(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_82fa32c11cfc47250df672faee777db053ff000e26421141c57511f216cc4727(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_9ce88a4e8eafe73d9054f668a0c59031637b914b4730f49e7f9b704ebb289675(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  var tmp_6: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    if ((arg_1 >= 256)) {
      result_value := -1;
      return;
    } else {
    }
    tmp_0 := (2 * arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 + 1);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    tmp_2 := (arg_1 - 256);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_3 := (2 * tmp_2);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_4 := (tmp_3 + 1);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_4;
    return;
  } else {
  }
  tmp_5 := (2 * arg_1);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := (tmp_5 + 1);
  if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_6;
  return;
  assert false;
}

procedure required_body_function_9ce88a4e8eafe73d9054f668a0c59031637b914b4730f49e7f9b704ebb289675(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 5)))));

procedure refinement_function_9ce88a4e8eafe73d9054f668a0c59031637b914b4730f49e7f9b704ebb289675(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((-1) <= result_value) && (result_value <= 5)))));
}

procedure domain_public_function_9ce88a4e8eafe73d9054f668a0c59031637b914b4730f49e7f9b704ebb289675(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_9ce88a4e8eafe73d9054f668a0c59031637b914b4730f49e7f9b704ebb289675(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
{
  var tmp_0: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 2)) {
    result_value := -1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    result_value := -1;
    return;
  } else {
  }
  tmp_0 := (4 + arg_1);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_0;
  return;
  assert false;
}

procedure required_body_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));

procedure refinement_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 4)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 5)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == (-1)))))));
}

procedure domain_public_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_c201dc7eed669edaddf028a5d7d36d7e47ad982ed363c38ae9e6e7989a50dfca(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure body_function_f9f07a706ec1aad307b4f0df982894a3b6b30470cf7472e4d594ed0e5b17c27e(arg_0: int, arg_1: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 1)) {
    if ((arg_1 >= 256)) {
      result_value := -1;
      return;
    } else {
    }
    tmp_0 := (2 * arg_1);
    if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_1 := (tmp_0 + 1);
    if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_1;
    return;
  } else {
  }
  if ((arg_1 >= 256)) {
    tmp_2 := (arg_1 - 256);
    if (!(-9223372036854775808 <= tmp_2 && tmp_2 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_3 := (2 * tmp_2);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_4 := (tmp_3 + 1);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_4;
    return;
  } else {
  }
  tmp_5 := (2 * arg_1);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_5;
  return;
  assert false;
}

procedure required_body_function_f9f07a706ec1aad307b4f0df982894a3b6b30470cf7472e4d594ed0e5b17c27e(arg_0: int, arg_1: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));

procedure refinement_function_f9f07a706ec1aad307b4f0df982894a3b6b30470cf7472e4d594ed0e5b17c27e(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((arg_0 == 1) && (arg_1 == 0) && (result_value == 1)) || ((arg_0 == 1) && (arg_1 == 1) && (result_value == 3)) || ((arg_0 == 1) && (arg_1 == 256) && (result_value == (-1))) || ((arg_0 == 1) && (arg_1 == 257) && (result_value == (-1))) || ((arg_0 == 2) && (arg_1 == 0) && (result_value == 0)) || ((arg_0 == 2) && (arg_1 == 1) && (result_value == 2)) || ((arg_0 == 2) && (arg_1 == 256) && (result_value == 1)) || ((arg_0 == 2) && (arg_1 == 257) && (result_value == 3))))));
}

procedure domain_public_function_f9f07a706ec1aad307b4f0df982894a3b6b30470cf7472e4d594ed0e5b17c27e(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}

procedure domain_provided_function_f9f07a706ec1aad307b4f0df982894a3b6b30470cf7472e4d594ed0e5b17c27e(arg_0: int, arg_1: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807));
  requires (((arg_1 == 0) || (arg_1 == 1) || (arg_1 == 256) || (arg_1 == 257)) && ((1 <= arg_0) && (arg_0 <= 2)));
{
  assert {:msg "input-domain witness requested"} false;
}
