function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_de5fb9d42825c30d92ab296594107e31165da5929712e508dba740ccf3c1776a(arg_0: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 4)) && ((arg_0 != (-10)) || (result_value == (-23))) && ((arg_0 != (-2)) || (result_value == 1)) && ((arg_0 != (-3)) || (result_value == (-2))) && ((arg_0 != (-4)) || (result_value == (-5))) && ((arg_0 != (-5)) || (result_value == (-8))) && ((arg_0 != (-6)) || (result_value == (-11))) && ((arg_0 != (-7)) || (result_value == (-14))) && ((arg_0 != (-8)) || (result_value == (-17))) && ((arg_0 != (-9)) || (result_value == (-20))) && ((arg_0 != 0) || (result_value == 7)) && ((arg_0 != 1) || (result_value == 10)) && ((arg_0 != 10) || (result_value == 37)) && ((arg_0 != 2) || (result_value == 13)) && ((arg_0 != 3) || (result_value == 16)) && ((arg_0 != 4) || (result_value == 19)) && ((arg_0 != 5) || (result_value == 22)) && ((arg_0 != 6) || (result_value == 25)) && ((arg_0 != 7) || (result_value == 28)) && ((arg_0 != 8) || (result_value == 31)) && ((arg_0 != 9) || (result_value == 34)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := (7 + arg_0);
  if (!(-9223372036854775808 <= tmp_0 && tmp_0 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_1 := (tmp_0 * 3);
  if (!(-9223372036854775808 <= tmp_1 && tmp_1 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_2 := tmp_1;
  result_value := tmp_2;
  return;
  assert false;
}

procedure required_body_function_de5fb9d42825c30d92ab296594107e31165da5929712e508dba740ccf3c1776a(arg_0: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 4)) && ((arg_0 != (-10)) || (result_value == (-23))) && ((arg_0 != (-2)) || (result_value == 1)) && ((arg_0 != (-3)) || (result_value == (-2))) && ((arg_0 != (-4)) || (result_value == (-5))) && ((arg_0 != (-5)) || (result_value == (-8))) && ((arg_0 != (-6)) || (result_value == (-11))) && ((arg_0 != (-7)) || (result_value == (-14))) && ((arg_0 != (-8)) || (result_value == (-17))) && ((arg_0 != (-9)) || (result_value == (-20))) && ((arg_0 != 0) || (result_value == 7)) && ((arg_0 != 1) || (result_value == 10)) && ((arg_0 != 10) || (result_value == 37)) && ((arg_0 != 2) || (result_value == 13)) && ((arg_0 != 3) || (result_value == 16)) && ((arg_0 != 4) || (result_value == 19)) && ((arg_0 != 5) || (result_value == 22)) && ((arg_0 != 6) || (result_value == 25)) && ((arg_0 != 7) || (result_value == 28)) && ((arg_0 != 8) || (result_value == 31)) && ((arg_0 != 9) || (result_value == 34)))));

procedure refinement_function_de5fb9d42825c30d92ab296594107e31165da5929712e508dba740ccf3c1776a(arg_0: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807));
  requires ((((-10) <= arg_0) && (arg_0 <= 10)));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} ((((-10) <= arg_0) && (arg_0 <= 10)));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 4)) && ((arg_0 != (-10)) || (result_value == (-23))) && ((arg_0 != (-2)) || (result_value == 1)) && ((arg_0 != (-3)) || (result_value == (-2))) && ((arg_0 != (-4)) || (result_value == (-5))) && ((arg_0 != (-5)) || (result_value == (-8))) && ((arg_0 != (-6)) || (result_value == (-11))) && ((arg_0 != (-7)) || (result_value == (-14))) && ((arg_0 != (-8)) || (result_value == (-17))) && ((arg_0 != (-9)) || (result_value == (-20))) && ((arg_0 != 0) || (result_value == 7)) && ((arg_0 != 1) || (result_value == 10)) && ((arg_0 != 10) || (result_value == 37)) && ((arg_0 != 2) || (result_value == 13)) && ((arg_0 != 3) || (result_value == 16)) && ((arg_0 != 4) || (result_value == 19)) && ((arg_0 != 5) || (result_value == 22)) && ((arg_0 != 6) || (result_value == 25)) && ((arg_0 != 7) || (result_value == 28)) && ((arg_0 != 8) || (result_value == 31)) && ((arg_0 != 9) || (result_value == 34)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && (((arg_0 != (-1)) || (result_value == 4)) && ((arg_0 != (-10)) || (result_value == (-23))) && ((arg_0 != (-2)) || (result_value == 1)) && ((arg_0 != (-3)) || (result_value == (-2))) && ((arg_0 != (-4)) || (result_value == (-5))) && ((arg_0 != (-5)) || (result_value == (-8))) && ((arg_0 != (-6)) || (result_value == (-11))) && ((arg_0 != (-7)) || (result_value == (-14))) && ((arg_0 != (-8)) || (result_value == (-17))) && ((arg_0 != (-9)) || (result_value == (-20))) && ((arg_0 != 0) || (result_value == 7)) && ((arg_0 != 1) || (result_value == 10)) && ((arg_0 != 10) || (result_value == 37)) && ((arg_0 != 2) || (result_value == 13)) && ((arg_0 != 3) || (result_value == 16)) && ((arg_0 != 4) || (result_value == 19)) && ((arg_0 != 5) || (result_value == 22)) && ((arg_0 != 6) || (result_value == 25)) && ((arg_0 != 7) || (result_value == 28)) && ((arg_0 != 8) || (result_value == 31)) && ((arg_0 != 9) || (result_value == 34)))));
}
